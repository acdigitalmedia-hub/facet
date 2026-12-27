//! Route selection, relic rewards and the traveling shop. All purchases and
//! transitions go through the simulation so the saved board is authoritative.
use bevy_egui::egui::{self, Align2, Color32, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use facet_core::game::{Game, expedition::{BATTLES, RECORD, Camp, Encounter, Expedition, Goods, Relic}};
use facet_core::game::journey::Journal;
use crate::{Screen, Sim, menus::Request, nav::{self, Group, NavExt}};
use crate::ui::{self, UiState, BAD, DIM, GOLD, GOOD, INFO, RECIPE, TEXT, alpha, bold, heading, small};

pub fn open(st: &mut UiState) {
    st.menu = crate::title::Menu::Play;
    st.journey = Some(Expedition::new(facet_core::rng::gen_range(10_000_000u64, 100_000_000)));
}

impl Sim {
    fn enter_battle(&mut self, e: &Expedition, kind: Encounter) -> Result<(), &'static str> {
        let initial = e.path.is_empty();
        let lives = if initial { self.bal.difficulties[0].lives } else { self.game.lives };
        let board = e.battle(&self.bal, &self.maps, kind, lives, self.game.gold)?;
        if initial { self.discard_saved_run(); }
        self.map = e.map_index(e.path.len(), kind);
        self.game = board;
        self.watch = None;
        self.rivals.clear();
        self.test_map = None;
        self.daily = None;
        self.pending = true;
        self.acc = 0.0;
        self.screen = Screen::Playing;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Action { Fight(Encounter), Stop, Take(Relic), Buy(Goods), Leave }

fn node_color(kind: Encounter) -> Color32 {
    match kind { Encounter::Normal => INFO, Encounter::Elite => RECIPE, Encounter::Boss => BAD }
}

// Both paths lead to the next fork. The solid line is the journey already taken.
fn route(ui: &mut egui::Ui, sim: &Sim, e: &Expedition) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 122.0), Sense::hover());
    let p = ui.painter();
    let step = rect.width() / BATTLES as f32;
    let pos = |stage: usize, k| Pos2::new(rect.left() + (stage as f32 + 0.5)*step,
        rect.center().y + match k { Encounter::Normal => -29.0, Encounter::Elite => 29.0, Encounter::Boss => 0.0 });
    let paths = |stage| if stage == BATTLES-1 { &[Encounter::Boss][..] } else { &[Encounter::Normal, Encounter::Elite][..] };
    for i in 1..BATTLES {
        for &a in paths(i-1) {
            for &b in paths(i) {
                let taken = e.path.get(i-1) == Some(&a) && e.path.get(i) == Some(&b);
                p.line_segment([pos(i-1,a), pos(i,b)], if taken { Stroke::new(3.0, GOOD) } else { Stroke::new(1.5, alpha(GOLD, 0.32)) });
            }
        }
    }
    for i in 0..BATTLES {
        for &kind in paths(i) {
            let clear = e.path.get(i) == Some(&kind);
            let skipped = i < e.path.len() && !clear;
            let next = i == e.path.len() && e.camp != Camp::Reward && !(e.camp == Camp::Shop && kind == Encounter::Elite);
            let center = pos(i,kind);
            let r = Rect::from_center_size(center, Vec2::new(step-37.0, 45.0));
            let tint = if clear { GOOD } else if skipped { DIM } else { node_color(kind) };
            let col = if next || clear { tint } else { alpha(tint,0.65) };
            p.rect_filled(r, 5, Color32::from_rgb(24,22,20));
            p.rect_filled(r, 5, alpha(tint, if next || clear { 0.12 } else { 0.035 }));
            p.rect_stroke(r, 5, Stroke::new(if next { 2.0 } else { 1.0 }, col), StrokeKind::Inside);
            let label = if clear { "Cleared" } else if kind == Encounter::Normal && i > 0 { "Shop + Normal" }
                else if kind == Encounter::Boss { "Shop + Hydra" } else { kind.name() };
            p.text(center - Vec2::new(0.0,9.5), Align2::CENTER_CENTER, format!("{}  ·  {label}",i+1), FontId::new(13.0,bold()), col);
            let name = &sim.maps[e.map_index(i,kind)].name;
            p.text(center + Vec2::new(0.0,9.0), Align2::CENTER_CENTER, name, FontId::proportional(14.0), if skipped { DIM } else { TEXT });
        }
    }
}

fn choice(ui: &mut egui::Ui, width: f32, tint: Color32, name: &str, detail: &str, enabled: bool) -> bool {
    let text = RichText::new(format!("{name}\n{detail}")).size(16.0).color(tint);
    let b = egui::Button::new(text).min_size(Vec2::new(width, 103.0))
        .fill(alpha(tint, 0.09)).stroke(Stroke::new(1.0,alpha(tint,0.65))).wrap();
    ui.scope(|ui| { ui.set_max_width(width); ui.add_enabled(enabled, b).nav_clicked() }).inner
}

fn choices(ui: &mut egui::Ui, sim: &Sim, e: &Expedition) -> Option<Action> {
    let mut action = None;
    let stage = e.path.len();
    let gap = 19.0;
    let n = if e.camp == Camp::Route { 2.0 } else { 3.0 };
    let w = (ui.available_width() - gap*(n-1.0))/n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        match e.camp {
            Camp::Route => {
                for kind in [Encounter::Normal, Encounter::Elite] {
                    let name = &sim.maps[e.map_index(stage, kind)].name;
                    let shop = stage > 0 && kind == Encounter::Normal;
                    let title = if shop { format!("Shop → {name}") } else { format!("{} · {name}",kind.name()) };
                    let info = if shop { "Visit the shop, then fight a normal battle." }
                        else if kind == Encounter::Elite { "45% more enemy HP. No shop on this path." }
                        else { "Start with Blitz gold and gem quality." };
                    let detail = format!("{info}\n+{} gold on clear",kind.payout());
                    let detail = if let Some(pack) = e.pack(stage,kind) {
                        let points = if kind == Encounter::Elite { " · +150 pts" } else { "" };
                        format!("{detail}{points}\nW3 · {}",pack.label())
                    } else { detail };
                    if choice(ui,w,node_color(kind),&title,&detail,true) {
                        action = Some(if shop { Action::Stop } else { Action::Fight(kind) });
                    }
                }
            }
            Camp::Reward => {
                for (r,col) in e.offers().into_iter().zip([INFO, GOLD, RECIPE]) {
                    if choice(ui,w,col,r.name(),r.description(),true) { action = Some(Action::Take(r)); }
                }
            }
            Camp::Shop => {
                for item in Goods::ALL {
                    let (name,detail,col) = match item {
                        Goods::Heal => ("Restore", "Recover up to 4 lives.", GOOD),
                        Goods::Training => ("Training", "+1 starting quality for all future battles. Once per shop.", GOLD),
                        Goods::Sharpen => ("Sharpen", "+15% tower damage for the next battle only.", INFO),
                    };
                    let blocked = sim.game.shop_blocked(item);
                    let detail = format!("{detail}\n{}",blocked.unwrap_or("Buy"));
                    if choice(ui,w,col,&format!("{name} · {} gold",item.cost()),&detail,blocked.is_none()) {
                        action = Some(Action::Buy(item));
                    }
                }
            }
            Camp::Battle => {}
        }
    });
    action
}

pub fn show(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) {
    let Some(e) = st.journey.as_ref().or(sim.game.expedition.as_ref()).cloned() else { return };
    let initial = e.path.is_empty();
    let stage = e.path.len();
    let mut action = None;
    nav::group(ctx,Group::Modal);
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background,"journey_dark".into()))
        .rect_filled(ctx.content_rect(),0,Color32::from_black_alpha(162));
    egui::Area::new("journey".into()).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
        egui::Frame::new().inner_margin(Margin::same(23)).fill(Color32::from_rgb(17,15,12))
            .stroke(Stroke::new(1.5,GOLD)).corner_radius(7).show(ui, |ui| {
            ui.set_width(774.0f32.min(ctx.content_rect().width()-66.0));
            let header = match e.camp {
                Camp::Reward => "Choose a relic",
                Camp::Shop => "Traveling shop",
                _ => if initial { "Expedition" } else { "Choose your route" },
            };
            let lives = if initial { e.max_lives(&sim.bal) } else { sim.game.lives };
            let gold = if initial { sim.bal.start_gold + 40 } else { sim.game.gold };
            ui.horizontal(|ui| {
                ui.label(RichText::new(header).family(heading()).size(29.0).color(GOLD));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                    let points = e.journal.as_ref().filter(|_| !initial).map(|j| format!("    ·    {} pts",j.points().total())).unwrap_or_default();
                    ui.label(RichText::new(format!("{lives}/{} lives    ·    {gold} gold{points}",e.max_lives(&sim.bal))).family(bold()).size(17.0).color(TEXT));
                });
            });
            if sim.maps.len() < 8 || sim.maps[..8].iter().any(|m| m.custom) || sim.bal.blitz_kinds.len() != 10 {
                small(ui,"Expedition requires the eight original maps and the Blitz lineup.",BAD);
                if ui.button("Back").nav_clicked() { action = Some(Action::Leave); }
                return;
            }
            let description = match e.camp {
                Camp::Reward => format!("{} cleared  ·  +{} gold  ·  Pick one relic for all remaining battles.",sim.game.map.name,e.current().payout()),
                Camp::Shop if stage == 3 => "Final stop. Defeat the Hydra on wave 5. If it escapes, your expedition ends.".into(),
                Camp::Shop => "Spend here or save for the next board. You can leave without buying anything.".into(),
                _ if initial => "Four battles of five waves. Keep lives, gold and relics between maps. Rebuild your towers each time.".into(),
                _ => "Take the shop route or risk an elite battle for more gold. Each map starts with a fresh board.".into(),
            };
            small(ui,description,TEXT);
            ui.add_space(4.0);
            route(ui,sim,&e);
            if e.camp == Camp::Shop {
                let kind = if stage == 3 { Encounter::Boss } else { Encounter::Normal };
                if let Some(pack) = e.pack(stage,kind) {
                    small(ui,format!("W3 · {}   /   W5 · {}",pack.label(),if stage==3 { "Hydra summons broods at 67% and 33% HP" } else { "Juggernaut charges at half HP" }),INFO);
                }
            } else if e.camp == Camp::Reward && let Some(b) = e.journal.as_ref().and_then(|j| j.battles.last()) {
                small(ui,format!("+{} points   ·   {} clean waves   ·   {} powers   ·   {} kills",b.points().total(),b.clean(),sim.game.stats.powers,b.kills),GOOD);
            }
            if initial {
                if sim.saved.is_some() { small(ui,"Starting either route replaces your suspended run.",BAD); }
                else {
                    let record = sim.save.record(RECORD);
                    let best = record.best_win_lives.map_or_else(|| format!("Best · {} waves",record.best_cleared), |n| format!("Best clear · {n} lives"));
                    let target = record.expedition_points.map(|p| format!("    ·    High score {p}")).unwrap_or_default();
                    small(ui,format!("Solo  ·  Normal difficulty  ·  Clears {}  ·  {best}{target}",record.wins),DIM);
                }
            } else {
                let names = e.relics.iter().map(|r| r.name()).collect::<Vec<_>>().join("  ·  ");
                let buff = if e.sharpened { "  ·  Sharpened" } else { "" };
                small(ui,format!("Starting quality {}{buff}    {}",e.starting_quality()+1,names),GOLD);
            }
            ui.add_space(12.0);
            action = choices(ui,sim,&e);
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if e.camp == Camp::Shop {
                    let kind = if stage == 3 { Encounter::Boss } else { Encounter::Normal };
                    let name = &sim.maps[e.map_index(stage,kind)].name;
                    let go = egui::Button::new(RichText::new(format!("Enter {name}")).size(17.0).color(Color32::BLACK)).fill(GOLD);
                    if ui.add_sized([236.0,34.0],go).nav_clicked() { action = Some(Action::Fight(kind)); }
                    ui.add_space(12.0);
                }
                if ui.add_sized([158.0,34.0],egui::Button::new(if initial { "Back" } else { "Save & quit to title" })).nav_clicked() {
                    action = Some(Action::Leave);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                    small(ui,format!("Seed {}",e.seed),DIM);
                });
            });
        });
    });
    let Some(action) = action else { return };
    *clicked = true;
    match action {
        Action::Leave if initial => { st.back(); return; }
        Action::Leave => { ui::handle_request(sim,st,Request::Quit); return; }
        Action::Fight(kind) => {
            if let Err(msg) = sim.enter_battle(&e,kind) { sim.data_err = Some(msg.into()); return; }
            st.reset_run();
        }
        Action::Take(r) => { sim.game.take_relic(r); }
        Action::Stop => { sim.game.enter_shop(); }
        Action::Buy(item) => { sim.game.buy_goods(item); }
    }
    sim.save_run(false);
    st.autosaved = Some(sim.game.wave);
}

pub fn inventory(ui: &mut egui::Ui, g: &Game) {
    let Some(e) = &g.expedition else { return };
    ui::section(ui, &format!("Expedition  ·  {}/4",e.path.len()));
    if e.current() == Encounter::Boss {
        small(ui,"Stop the Hydra or lose the expedition.",BAD);
        if g.journal().is_some() { small(ui,"Clear bonus  ·  1100 pts + 10 per life left",GOLD); }
    } else {
        small(ui,format!("{}  ·  {} lives max  ·  +{} gold on clear",e.current().name(),e.max_lives(&g.bal),e.current().payout()),TEXT);
    }
    if e.sharpened { small(ui,"Sharpened  ·  +15% tower damage",INFO); }
    for r in &e.relics {
        let text = match r {
            Relic::Stonebreaker if e.free_rock_used => "Free removal used this wave.",
            Relic::Prism if g.twin_ready() => "Active now. Keep your best unused gem too.",
            _ => r.description(),
        };
        small(ui,format!("{}  ·  {text}",r.name()),GOLD);
    }
}

/// Isolated Deck previews use real fights and purchases to reach the requested stop.
pub fn preview(sim: &mut Sim, stop: &str) {
    use facet_core::{bot, game::Phase};
    let mut e = Expedition::new(9427);
    for stage in 1..=4 {
        let kind = if stage == 4 { Encounter::Boss } else { Encounter::Normal };
        if sim.enter_battle(&e, kind).is_err() { return; }
        let g = &mut sim.game;
        if stop == "battle" && stage == 1 { return; }
        while !matches!(g.phase,Phase::Victory|Phase::GameOver) {
            if stop == "boss" && stage == 4 && g.wave == 4 && g.phase == Phase::Build { return; }
            if stop == "hydra" && stage == 4 && g.journal().is_some_and(|j| j.boss_stage > 0) { return; }
            if stop == "charge" && stage == 1 && g.journal().is_some_and(|j| j.boss_stage > 0) { return; }
            if !bot::act_as(g,bot::Skill::Expert,9427) { g.step(); }
            g.events.clear();
        }
        if !g.in_camp() || (stage == 1 && stop == "reward") { return; }
        let offers = g.expedition.as_ref().unwrap().offers();
        g.take_relic(offers[0]);
        if stage == 1 && stop == "route" { return; }
        g.enter_shop();
        if stage == 1 && stop == "shop" { return; }
        g.buy_goods(Goods::Training);
        g.buy_goods(Goods::Heal);
        if stage == 3 && stop == "finalshop" { return; }
        e = g.expedition.clone().unwrap();
    }
}

const SCORE_TAB: usize = BATTLES + 1;

fn next_tab(tab: usize, maps: usize, step: i32) -> usize {
    let index = match tab { 0 => 0, SCORE_TAB => 1, map => map + 1 };
    match (index as i32 + step).rem_euclid(maps as i32 + 2) {
        0 => 0,
        1 => SCORE_TAB,
        i => i as usize - 1,
    }
}

#[test]
fn report_navigation_wraps_at_the_last_map_played() {
    for maps in 1..=BATTLES {
        let mut tab = 0;
        for expected in [SCORE_TAB].into_iter().chain(1..=maps).chain([0]) {
            let next = next_tab(tab, maps, 1);
            assert_eq!(next, expected);
            assert_eq!(next_tab(next, maps, -1), tab);
            tab = next;
        }
    }
}

pub fn report_tabs(ui: &mut egui::Ui, j: &Journal, selected: &mut usize, clicked: &mut bool) {
    if *selected > j.battles.len() && *selected != SCORE_TAB { *selected = 0; }
    let step = nav::tab_step(ui.ctx());
    if step != 0 {
        *selected = next_tab(*selected, j.battles.len(), step);
        *clicked = true;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for tab in [0,SCORE_TAB].into_iter().chain(1..=j.battles.len()) {
            let (name,width) = match tab {
                0 => ("Journey".into(), 94.0),
                SCORE_TAB => ("Score".into(), 80.0),
                n => (format!("Map {n}"), 54.0),
            };
            let button = egui::Button::new(RichText::new(name).size(14.0).color(if tab == *selected { Color32::BLACK } else { TEXT }));
            let button = if tab == *selected { button.fill(GOLD) } else { button };
            let response = ui.add_sized([width,28.0],button);
            if step != 0 && tab == *selected { nav::focus(ui.ctx(), response.id); }
            if response.nav_clicked() { *selected = tab; *clicked = true; }
        }
    });
    if crate::pad::active() {
        ui.add_space(4.0);
        crate::glyph::rich(ui, "{p:LB} {p:RB} Switch tabs     {p:RS} Scroll", 14.0, DIM);
    }
}

pub fn report(ui: &mut egui::Ui, g: &Game, j: &Journal, tab: usize) {
    let e = g.expedition.as_ref().unwrap();
    let points = j.points();
    if tab == SCORE_TAB {
        ui::section(ui,"Score breakdown");
        let rows = [
            ("Waves cleared", points.waves,100), ("Waves without leaks",points.clean,25),
            ("Elite victories",points.elite,150), ("Battles won without powers",points.unassisted,75),
            ("Expedition victory",points.victory,1100), ("Lives left on victory",points.lives,10),
        ];
        egui::Grid::new("expedition_score").num_columns(3).spacing(Vec2::new(16.0,7.0)).show(ui, |ui| {
            for (name,amount,rate) in rows {
                ui.label(RichText::new(name).size(15.0).color(TEXT));
                ui.label(RichText::new(format!("{} × {rate}",amount / rate)).size(15.0).color(DIM));
                ui.label(RichText::new(format!("+{amount}")).family(bold()).size(16.0).color(if amount > 0 { GOLD } else { DIM }));
                ui.end_row();
            }
        });
        ui.add_space(9.0);
        small(ui,"Only cleared waves earn points. Build time and fast-forward speed have no effect.",INFO);
        return;
    }
    if tab == 0 {
        let mut kills = 0;
        let mut damage = 0;
        let mut gold = 0;
        let mut combat = 0;
        for (i,b) in j.battles.iter().enumerate() {
            let last = b.waves.last().unwrap();
            kills += b.kills;
            damage += last.damage;
            gold += last.spent.unwrap_or(0) + b.shop.cost();
            combat += last.combat;
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}. {}  ·  {}",i+1,b.map,b.kind.name())).family(bold()).size(16.0).color(node_color(b.kind)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("+{} pts",b.points().total())).family(bold()).size(16.0).color(GOLD));
                });
            });
            let award = b.relic.map(|r| format!("  ·  {}",r.name())).unwrap_or_default();
            small(ui,format!("{}/5 waves  ·  {} clean  ·  {} → {} lives{award}", b.cleared(),b.clean(),b.initial_lives,b.lives),TEXT);
            ui.separator();
        }
        small(ui,format!("{kills} kills  ·  {damage} damage  ·  {gold} gold spent"),GOLD);
        small(ui,format!("{} combat  ·  {} gold left  ·  Seed {}",facet_core::game::clock_text(combat as f32/60.0),g.gold,e.seed),DIM);
        return;
    }
    let b = &j.battles[tab-1];
    let last = b.waves.last().unwrap();
    ui.label(RichText::new(format!("{}  ·  {}  ·  +{} pts",b.map,b.kind.name(),b.points().total())).family(bold()).size(17.0).color(node_color(b.kind)));
    small(ui,format!("{} → {} lives  ·  {} → {} gold  ·  {} clean waves",b.initial_lives,b.lives,b.initial_gold,b.gold,b.clean()),TEXT);
    small(ui,format!("{} kills  ·  {} damage  ·  {} forged  ·  {} powers",b.kills,last.damage,b.forged,last.powers),TEXT);
    if let Some((name,damage)) = &b.leader { small(ui,format!("Top tower  ·  {name}  ·  {damage} damage"),INFO); }
    if let Some(r) = b.relic { small(ui,format!("Relic  ·  {}",r.name()),RECIPE); }
    if b.shop.cost() > 0 {
        let mut items = Vec::new();
        if b.shop.healing > 0 { items.push(format!("Restore ×{}",b.shop.healing)); }
        if b.shop.training { items.push("Training".into()); }
        if b.shop.sharpen { items.push("Sharpen".into()); }
        small(ui,format!("Shop  ·  {} gold  ·  {}",b.shop.cost(),items.join(" + ")),GOLD);
    }
    if b.lives == 0 && let Some(enemy) = g.escapes.iter().max_by_key(|a| a.lives) {
        small(ui,ui::escape_text(g,enemy),BAD);
    }
    crate::menus::wave_chart(ui,&b.waves,false);
}
