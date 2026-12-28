//! Maze Trials: the screen while playing one, and their part of the Puzzles page.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use bevy_egui::egui::{self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2 as V2};
use facet_core::game::trial::{self, Best, SET, Trial};
use facet_core::game::{Game, Occ};
use facet_core::path::Cell;
use facet_core::trophy::Medal;

use crate::nav::{self, Group, NavExt};
use crate::ui::{self, DIM, GOLD, GOOD, INFO, TEXT, UiState, alpha, bold, heading, small};
use crate::{Screen, Sim, glyph, pad};

pub fn day() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

pub fn name(seed: u64) -> String {
    match SET.iter().find(|s| s.0 == seed) {
        Some(s) => s.1.into(),
        None if seed == Trial::daily(day()).seed => "Today's Trial".into(),
        None => "Daily Trial".into(),
    }
}

/// A length in tenths of a cell, for reading.
fn cells(tenths: u32) -> String {
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// What the trial on screen needs besides its board.
#[derive(Default)]
pub struct State {
    seed: Option<u64>,
    bare: u32,
    /// The builder's maze, once the search is done.
    goal: Option<(u32, Vec<usize>)>,
    job: Option<Mutex<Receiver<(u32, Vec<usize>)>>>,
    /// Dragging: putting down (true) or taking back, and the last cell.
    brush: Option<(bool, Cell)>,
    /// The rocks "Clear" took away.
    undo: Vec<usize>,
    /// Your own maze while the builder's is on the board.
    mine: Option<Vec<usize>>,
    dirty: bool,
}

impl State {
    pub fn press(&mut self, g: &mut Game, c: Cell) {
        if self.mine.is_some() || !g.in_bounds(c) {
            return;
        }
        let i = g.idx(c);
        let on = !g.is_rock(i);
        self.brush = Some((on, c));
        if g.trial_set(i, on) {
            self.undo.clear();
        }
    }

    pub fn drag(&mut self, g: &mut Game, c: Cell) {
        let Some((on, from)) = self.brush else { return };
        if c == from {
            return;
        }
        for c in crate::plan::between(from, c) {
            if g.in_bounds(c) && g.is_rock(g.idx(c)) != on && matches!(g.grid[g.idx(c)], Occ::Rock | Occ::Empty) && !g.is_waypoint(c) {
                g.trial_set(g.idx(c), on);
            }
        }
        self.brush = Some((on, c));
    }

    pub fn release(&mut self) {
        self.brush = None;
    }

    pub fn clear_or_undo(&mut self, g: &mut Game) {
        if self.mine.is_some() {
            return;
        }
        let now = g.trial_rocks();
        if now.is_empty() {
            g.trial_fill(&std::mem::take(&mut self.undo));
        } else {
            self.undo = now;
            g.trial_fill(&[]);
        }
    }

    /// Follows the board: starts the search and keeps the best maze. Returns a medal just earned.
    pub fn update(&mut self, sim: &mut Sim, toasts: &mut Vec<(&'static facet_core::trophy::Achievement, Option<f32>)>) -> Option<Medal> {
        let t = sim.game.trial.as_ref()?;
        if self.seed != Some(t.seed) {
            *self = State { seed: Some(t.seed), bare: t.length(&[]).unwrap_or(0), ..Default::default() };
            let (tx, rx) = channel();
            let t = t.clone();
            std::thread::spawn(move || { let _ = tx.send(t.solve()); });
            self.job = Some(Mutex::new(rx));
        }
        if let Some(job) = &mut self.job && let Ok(found) = job.get_mut().unwrap().try_recv() {
            self.goal = Some(found);
            self.job = None;
        }
        if self.mine.is_some() {
            return None;
        }
        let (seed, length) = (self.seed.unwrap(), sim.game.trial_length());
        let best = sim.save.trials.entry(seed).or_default();
        let before = best.medal();
        best.bare = self.bare;
        if let Some((goal, _)) = &self.goal && best.goal != *goal {
            best.goal = *goal;
            self.dirty = true;
        }
        if length > best.length.max(self.bare) {
            best.length = length;
            best.rocks = sim.game.trial_rocks();
            self.dirty = true;
        }
        let after = best.medal();
        let outbuilt = best.goal > 0 && best.length >= best.goal;
        let won = after.filter(|_| after > before && length == best.length);
        if let Some(m) = won {
            sim.game.trial_cheer(m);
            sim.game.flash(format!("{} medal!", m.name()));
        }
        if best.length == 0 {
            sim.save.trials.remove(&seed);
        }
        // (Written when the stroke is done, not on every rock of it.)
        if self.dirty && self.brush.is_none() {
            self.dirty = false;
            if !sim.debug {
                let mut ids = Vec::new();
                if after == Some(Medal::Gold) { ids.push("trial_gold"); }
                if facet_core::trophy::trial_golds(&sim.save) as usize == SET.len() { ids.push("trial_set"); }
                if outbuilt { ids.push("trial_beat"); }
                let new = facet_core::trophy::grant(&mut sim.save, &ids, &crate::today());
                toasts.extend(new.into_iter().map(|a| (a, None)));
                sim.save.store();
            }
        }
        won
    }

    /// The builder's maze on the board, or back to your own.
    fn swap(&mut self, g: &mut Game) {
        match self.mine.take() {
            Some(mine) => g.trial_fill(&mine),
            None => if let Some((_, rocks)) = &self.goal {
                self.mine = Some(g.trial_rocks());
                g.trial_fill(rocks);
            }
        }
    }
}

impl Sim {
    pub fn trial(&mut self, t: Trial) {
        let game = t.build(&self.bal);
        self.exhibit(game, 0);
    }
}

/// The next or previous standing trial (the daily one leads to the first).
pub fn step(sim: &mut Sim, dir: i32) {
    let Some(seed) = sim.game.trial.as_ref().map(|t| t.seed) else { return };
    let n = SET.len() as i32;
    let at = SET.iter().position(|s| s.0 == seed).map_or(if dir > 0 { 0 } else { n - 1 }, |k| (k as i32 + dir).rem_euclid(n));
    sim.trial(Trial::new(SET[at as usize].0));
}

/// The screen over a trial's board: the panel at the right and the menu pages.
pub fn show(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, screen: Rect, clicked: &mut bool) {
    nav::group(ctx, Group::None);
    let Some(t) = sim.game.trial.clone() else { return };
    let hh = ui::handheld(&sim.save.settings);
    let pw = ui::panel_w(&sim.save.settings);
    let best = sim.save.trials.get(&t.seed).cloned().unwrap_or_default();
    let length = sim.game.trial_length();
    let left = t.rocks - sim.game.trial_rocks().len().min(t.rocks);
    let theirs = st.trial.mine.is_some();
    let keys = std::mem::take(&mut st.trial_keys);
    let padded = pad::active();
    egui::Area::new("trial_panel".into()).fixed_pos(Pos2::new(screen.max.x - pw, screen.min.y)).show(ctx, |ui| {
        egui::Frame::new().fill(ui::PANEL_BG).inner_margin(Margin::symmetric(18, 14)).stroke(Stroke::new(1.0, alpha(GOLD, 0.35))).show(ui, |ui| {
            let inner = pw - 36.0;
            ui.set_width(inner);
            ui.set_min_height(screen.height() - 28.0);
            ui.label(RichText::new(name(t.seed)).family(heading()).size(23.0).color(GOLD));
            small(ui, "Build the longest path you can with the rocks you have.", TEXT);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(cells(length)).family(bold()).size(34.0).color(if theirs { INFO } else { TEXT }));
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    small(ui, if theirs { "the builder's path" } else { "path length" }, DIM);
                    if length > st.trial.bare && st.trial.bare > 0 {
                        small(ui, format!("{:.1}× as long as without rocks", length as f32 / st.trial.bare as f32), DIM);
                    }
                });
            });
            ui.add_space(4.0);
            // The rocks, one by one.
            let per = 11usize;
            let (r, _) = ui.allocate_exact_size(V2::new(inner, 18.0 * t.rocks.div_ceil(per) as f32), Sense::hover());
            for k in 0..t.rocks {
                let c = r.min + V2::new(9.0 + (k % per) as f32 * 19.0, 9.0 + (k / per) as f32 * 18.0);
                let at = Rect::from_center_size(c, V2::splat(13.0));
                if k < left {
                    ui.painter().rect_filled(at, CornerRadius::same(4), Color32::from_rgb(176, 166, 152));
                } else {
                    ui.painter().rect_stroke(at, CornerRadius::same(4), Stroke::new(1.0, alpha(DIM, 0.5)), egui::StrokeKind::Inside);
                }
            }
            small(ui, if left == 0 { "All rocks placed. Move some to find a longer path.".into() } else { format!("{left} of {} rocks left", t.rocks) }, DIM);
            ui::section(ui, "Medals");
            match &st.trial.goal {
                None => small(ui, "The builder is still thinking…", DIM),
                Some((goal, _)) => {
                    let need = trial::targets(st.trial.bare, *goal);
                    for (k, m) in [Medal::Bronze, Medal::Silver, Medal::Gold].into_iter().enumerate() {
                        let has = best.length >= need[k];
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(V2::splat(24.0), Sense::hover());
                            ui::medal_icon(ui.painter(), r.center(), 9.0, has.then_some(m));
                            ui.label(RichText::new(m.name()).size(15.0).color(if has { ui::medal_color(m) } else { TEXT }));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(cells(need[k])).family(bold()).size(15.0).color(if has { GOOD } else { TEXT }));
                            });
                        });
                    }
                    let done = best.length >= *goal;
                    small(ui, format!("The builder's path: {}{}", cells(*goal), if done { ". You matched it!" } else { "" }), if done { GOOD } else { DIM });
                }
            }
            if best.length > 0 {
                small(ui, format!("Your best: {}", cells(best.length)), GOLD);
            }
            ui.add_space(8.0);
            let has = !sim.game.trial_rocks().is_empty();
            let undo = !has && !st.trial.undo.is_empty();
            if ui::button_tip(ui, if undo { "Undo Clear  {C|X}" } else { "Clear  {C|X}" }, (has || undo) && !theirs, DIM, clicked, "") {
                st.trial.clear_or_undo(&mut sim.game);
            }
            let other = !theirs && best.length > length && !best.rocks.is_empty();
            if ui::button_tip(ui, "My Best Maze  {B|Y}", other, GOLD, clicked, "Put your best maze back on the board.") || (keys.0 && other) {
                sim.game.trial_fill(&best.rocks);
            }
            // Only as a reward, or everyone would copy it.
            if best.medal() == Some(Medal::Gold) && st.trial.goal.is_some() {
                let label = if theirs { "Back to My Maze  {H|L3}" } else { "See the Builder's  {H|L3}" };
                if ui::button_tip(ui, label, true, INFO, clicked, "") || keys.1 {
                    st.trial.swap(&mut sim.game);
                }
            }
            ui.add_space(6.0);
            let how = if padded { "Hold {p:A} and move to build a line. On a rock, it takes rocks back." } else { "Click or drag to build. Start on a rock to take rocks back." };
            glyph::rich(ui, how, 13.5, DIM);
        });
    });
    let below = if hh { 60.0 } else { 86.0 };
    egui::Area::new("trial_bottom".into()).order(egui::Order::Foreground).fixed_pos(Pos2::new(screen.max.x - pw + 18.0, screen.max.y - below)).show(ctx, |ui| {
        let inner = pw - 36.0;
        ui.set_width(inner);
        ui.horizontal(|ui| {
            for (label, dir) in [("Previous  {k:[}{p:LB}", -1), ("Next  {k:]}{p:RB}", 1)] {
                let label = if padded { label.replace("{k:[}", "").replace("{k:]}", "") } else { label.replace("{p:LB}", "").replace("{p:RB}", "") };
                if glyph::button(ui, &label, 14.0, V2::new((inner - 8.0) / 2.0, 28.0), true, None, None, None).nav_clicked() {
                    step(sim, dir);
                    *clicked = true;
                }
            }
        });
        let line = if padded { "{p:RS} Turn / zoom   {p:R3} View   {p:Start} Menu" } else { "{k:WASD} Pan   {k:V} Top-down   {k:Esc} Menu" };
        let (r, _) = ui.allocate_exact_size(V2::new(inner, 20.0), Sense::hover());
        glyph::line(ui.painter(), r.left_center(), Align2::LEFT_CENTER, line, egui::FontId::proportional(13.0), DIM);
    });
}

/// The trials on the Puzzles page: today's, and the ones that are always there.
pub fn page(ui: &mut egui::Ui, sim: &mut Sim, fresh: &mut bool, clicked: &mut bool) {
    small(ui, "A small board and a handful of rocks. Build the longest path you can: medals for 45%, 70% and 88% of what the builder gained.", TEXT);
    ui.add_space(4.0);
    let mut play = None;
    let today = drawn(ui.ctx(), Trial::daily(day()).seed);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(V2::new(170.0, 118.0), Sense::hover());
        picture(ui, sim, &today, r);
        ui.vertical(|ui| {
            ui.set_width(320.0);
            ui.label(RichText::new("Today's Trial").family(heading()).size(21.0).color(GOLD));
            small(ui, format!("{} rocks  ·  a new board every day at 00:00 UTC", today.rocks), DIM);
            standing(ui, sim.save.trials.get(&today.seed));
            let b = egui::Button::new(RichText::new("Play today's trial").size(16.0).color(Color32::BLACK)).min_size(V2::new(30.0, 29.0)).fill(GOLD);
            let r = ui.add(b);
            if std::mem::take(fresh) {
                nav::focus(ui.ctx(), r.id);
            }
            if r.nav_clicked() {
                play = Some((*today).clone());
            }
        });
    });
    ui.add_space(6.0);
    let gold = facet_core::trophy::trial_golds(&sim.save);
    ui.label(RichText::new(format!("Always There  ·  {gold} of {} gold", SET.len())).family(heading()).size(17.0).color(TEXT));
    ui.spacing_mut().item_spacing = V2::new(6.0, 6.0);
    for row in SET.chunks(4) {
        ui.horizontal(|ui| {
            for &(seed, title) in row {
                let t = drawn(ui.ctx(), seed);
                let (r, resp) = ui.allocate_exact_size(V2::new(126.0, 122.0), Sense::click());
                let on = resp.hovered() || nav::focused(&resp);
                ui.painter().rect_filled(r, CornerRadius::same(5), if on { Color32::from_rgb(46, 39, 26) } else { Color32::from_rgb(24, 21, 17) });
                picture(ui, sim, &t, Rect::from_min_size(r.min + V2::new(5.0, 5.0), V2::new(116.0, 82.0)));
                let p = ui.painter();
                p.text(Pos2::new(r.min.x + 6.0, r.min.y + 99.0), Align2::LEFT_CENTER, title, egui::FontId::proportional(12.5), TEXT);
                let best = sim.save.trials.get(&seed);
                p.text(Pos2::new(r.min.x + 6.0, r.min.y + 113.0), Align2::LEFT_CENTER, best.map_or(format!("{} rocks", t.rocks), |b| format!("Path {}", cells(b.length))), egui::FontId::proportional(11.5), DIM);
                ui::medal_icon(p, Pos2::new(r.max.x - 13.0, r.min.y + 106.0), 8.0, best.and_then(|b| b.medal()));
                if resp.nav_clicked() {
                    play = Some((*t).clone());
                }
            }
        });
    }
    if let Some(t) = play {
        *clicked = true;
        sim.trial(t);
    }
}

fn standing(ui: &mut egui::Ui, best: Option<&Best>) {
    match best {
        None => small(ui, "Not played yet", DIM),
        Some(b) => {
            let m = b.medal().map_or("No medal yet", |m| m.name());
            small(ui, format!("{m}  ·  your path: {}", cells(b.length)), b.medal().map_or(DIM, ui::medal_color));
        }
    }
}

/// The board with your best maze on it.
fn picture(ui: &egui::Ui, sim: &Sim, t: &Trial, r: Rect) {
    let id = egui::Id::new(("trial_scene", t.seed));
    let rocks = sim.save.trials.get(&t.seed).map(|b| b.rocks.clone()).unwrap_or_default();
    let ctx = ui.ctx();
    let scene = ctx.data(|d| d.get_temp::<(Vec<usize>, std::sync::Arc<facet_core::game::album::Scene>)>(id)).filter(|s| s.0 == rocks).map(|s| s.1).unwrap_or_else(|| {
        use facet_core::game::album::{Scene, Thing};
        let mut g = t.build(&sim.bal);
        g.trial_fill(&rocks);
        let board = g.grid.iter().map(|o| if matches!(o, Occ::Rock) { Thing::Rock } else { Thing::Nothing }).collect();
        let s = std::sync::Arc::new(Scene { wave: 0, board, route: g.route.clone() });
        ctx.data_mut(|d| d.insert_temp(id, (rocks, s.clone())));
        s
    });
    let wide = t.map.w as f32 * (r.width() / t.map.w as f32).min(r.height() / t.map.h as f32);
    ui::maze_picture(ui.painter(), &sim.bal, &t.map, &scene, None, Rect::from_center_size(r.center(), V2::new(wide, r.height())), sim.time);
}

/// A trial's board, made once.
fn drawn(ctx: &egui::Context, seed: u64) -> std::sync::Arc<Trial> {
    let id = egui::Id::new(("trial", seed));
    ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| {
        let t = std::sync::Arc::new(Trial::new(seed));
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    })
}

/// Whether the game shows a trial.
pub fn on(sim: &Sim) -> bool {
    sim.screen == Screen::Playing && sim.game.trial.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the screen's bookkeeping until the search has answered.
    fn settle(sim: &mut Sim, st: &mut State) -> Option<Medal> {
        let mut won = None;
        for _ in 0..3000 {
            won = st.update(sim, &mut Vec::new()).or(won);
            if st.goal.is_some() { return won; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the search never finished");
    }

    #[test]
    fn strokes_build_and_medals_are_kept() {
        let mut sim = crate::arcade::tests::fixture();
        sim.debug = false;
        let seed = SET[0].0;
        sim.trial(Trial::new(seed));
        let mut st = State::default();
        assert_eq!(settle(&mut sim, &mut st), None);
        assert!(!sim.save.trials.contains_key(&seed), "an empty board is no result");
        // A stroke stops at the last rock, and starting on a rock takes them back.
        let (w, h) = (sim.game.map.w, sim.game.map.h);
        for y in [h / 2, h / 2 + 2] {
            st.press(&mut sim.game, (0, y));
            st.drag(&mut sim.game, (w - 1, y));
            st.release();
        }
        let rocks = sim.game.trial_rocks();
        assert_eq!(rocks.len(), sim.game.trial.as_ref().unwrap().rocks);
        let first = sim.game.cell_of(rocks[0]);
        st.press(&mut sim.game, first);
        st.release();
        assert_eq!(sim.game.trial_rocks().len(), rocks.len() - 1);
        st.clear_or_undo(&mut sim.game);
        assert!(sim.game.trial_rocks().is_empty());
        st.clear_or_undo(&mut sim.game);
        assert_eq!(sim.game.trial_rocks().len(), rocks.len() - 1);
        // The builder's own maze is worth gold, once, and stays the best.
        let (goal, best) = st.goal.clone().unwrap();
        sim.game.trial_fill(&best);
        let mut toasts = Vec::new();
        assert_eq!(st.update(&mut sim, &mut toasts), Some(Medal::Gold));
        assert_eq!(st.update(&mut sim, &mut toasts), None);
        assert_eq!(toasts.iter().map(|t| t.0.id).collect::<Vec<_>>(), ["trial_gold", "trial_beat"]);
        sim.game.trial_fill(&[]);
        st.update(&mut sim, &mut toasts);
        assert_eq!((sim.save.trials[&seed].length, sim.save.trials[&seed].medal()), (goal, Some(Medal::Gold)));
        // Looking at the builder's maze changes nothing of yours.
        st.swap(&mut sim.game);
        assert_eq!(sim.game.trial_length(), goal);
        st.press(&mut sim.game, (1, 1));
        st.clear_or_undo(&mut sim.game);
        assert_eq!(sim.game.trial_length(), goal);
        st.swap(&mut sim.game);
        assert!(sim.game.trial_rocks().is_empty());
    }

    /// Restarting or leaving while the builder's maze is shown gives your own board back.
    #[test]
    fn a_trial_starts_afresh_and_leads_back_to_its_page() {
        let mut sim = crate::arcade::tests::fixture();
        let mut st = UiState::default();
        st.arcade.show(crate::arcade::Section::Puzzles);
        st.arcade.tab = crate::arcade::TRIALS;
        sim.trial(Trial::new(SET[1].0));
        st.reset_run();
        settle(&mut sim, &mut st.trial);
        st.trial.swap(&mut sim.game);
        crate::ui::handle_request(&mut sim, &mut st, crate::menus::Request::Restart);
        assert!(on(&sim) && st.trial.mine.is_none() && sim.game.trial_rocks().is_empty());
        step(&mut sim, 1);
        assert_eq!(sim.game.trial.as_ref().unwrap().seed, SET[2].0);
        step(&mut sim, -1);
        step(&mut sim, -1);
        step(&mut sim, -1);
        assert_eq!(sim.game.trial.as_ref().unwrap().seed, SET[SET.len() - 1].0);
        crate::ui::handle_request(&mut sim, &mut st, crate::menus::Request::Quit);
        assert!(!on(&sim) && st.arcade.open && st.arcade.tab == crate::arcade::TRIALS);
        assert_eq!(sim.saved.as_ref().unwrap().title, "Suspended");
    }

    /// On a Deck every trial can be reached from the page's first button.
    #[test]
    fn a_controller_reaches_every_trial() {
        use crate::nav::{Dir::*, NavInput};
        let screen = Rect::from_min_size(Pos2::ZERO, V2::new(1280.0 / 1.3, 800.0 / 1.3));
        let ctx = egui::Context::default();
        ui::install_fonts(&ctx);
        let mut sim = crate::arcade::tests::fixture();
        let mut st = UiState::default();
        st.arcade.show(crate::arcade::Section::Puzzles);
        st.arcade.tab = crate::arcade::TRIALS;
        let mut frame = |input: NavInput| {
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let ctx = ui.ctx().clone();
                nav::begin(&ctx, input, true);
                crate::arcade::show(&ctx, &mut sim, &mut st, &mut false);
            });
        };
        for _ in 0..5 { frame(Default::default()); }
        let mut seen = vec![nav::current(&ctx).unwrap()];
        let mut k = 0;
        while k < seen.len() {
            for dir in [Up, Down, Left, Right] {
                nav::focus(&ctx, seen[k]);
                for _ in 0..3 { frame(Default::default()); }
                frame(NavInput { dir: Some(dir), ..Default::default() });
                let at = nav::current(&ctx).unwrap();
                if !seen.contains(&at) { seen.push(at); }
            }
            k += 1;
        }
        // Back, three tabs, today's trial and the twelve.
        assert_eq!(seen.len(), 1 + 3 + 1 + SET.len());
    }
}
