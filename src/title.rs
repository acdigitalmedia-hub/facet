//! The title screen: pick how to play, then only the settings that kind of run has.
//! Title → Play → a setup page, plus Create for the editors. One [`Menu`] value says which page
//! shows; Escape and the controller's B go one page up (`UiState::back`).

use bevy_egui::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2 as V2};
use facet_core::bot;
use facet_core::game::{Contest, Mutator};
use facet_core::path::full_route;
use facet_core::race;
use facet_core::save::Setup;

use crate::arcade::Section;
use crate::menus::{self, Page};
use crate::nav::{self, Group, NavExt};
use crate::ui::{
    alpha, bold, contest_key, diff_color, heading, length_tag, lerp32, medal_icon, minimap, plain_icon, record_key_with, skill_color, small, UiOut, UiState, BAD, DIM,
    GOLD, GOOD, INFO, RECIPE, TEXT,
};
use crate::{glyph, pad, Mode, Sim};

/// The title screen's pages.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Menu {
    #[default]
    Main,
    /// Pick how to play.
    Play,
    /// Map, difficulty and the rest for the open [`Mode`].
    Setup,
    Create,
}

impl Menu {
    /// The page above this one.
    pub fn up(self) -> Menu {
        match self {
            Menu::Setup => Menu::Play,
            _ => Menu::Main,
        }
    }
}

/// A title entry's id, the same on every page so the focus can be sent to it.
fn item(key: &'static str) -> Id {
    Id::new(("title_item", key))
}

/// Draws the title screen's current page and whatever is open over it. `sound` is whether the
/// music and the effects are on.
#[allow(clippy::too_many_arguments)]
pub fn show(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, sound: (bool, bool), screen: Rect, t: f32, clicked: &mut bool) -> UiOut {
    let mut out = UiOut::default();
    if st.journey.is_some() || st.arcade.open || st.seed_open || st.options_open {
        if let Some(s) = &mut st.shown {
            s.1 = true;
        }
        if st.journey.is_some() {
            crate::expedition::show(ctx, sim, st, clicked);
        } else if st.arcade.open {
            crate::arcade::show(ctx, sim, st, clicked);
        } else if st.seed_open {
            seed_dialog(ctx, sim, st, clicked);
        } else {
            options_window(ctx, sim, st, clicked);
        }
        return out;
    }
    if st.title_routes.len() != sim.maps.len() {
        st.title_routes = sim.maps.iter().map(|m| full_route(m.w, m.h, &m.waypoints, &|x, y| m.is_wall(x, y)).unwrap_or_default()).collect();
    }
    nav::group(ctx, Group::Title);
    send_focus(ctx, sim, st);
    let cx = screen.center().x;
    let bg = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "title_bg".into()));
    // Darken the scene a little so text reads.
    bg.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(if st.menu == Menu::Main { 70 } else { 110 }));

    let page = st.menu;
    egui::Area::new("title".into()).fixed_pos(screen.min).show(ctx, |ui| {
        ui.set_width(screen.width());
        ui.set_height(screen.height());
        let p = ui.painter().clone();
        // Short screens (handhelds, large interface sizes) get a tighter layout.
        let compact = screen.height() < if page == Menu::Main { 760.0 } else { 830.0 };
        match page {
            Menu::Main => main_menu(ui, &p, sim, st, screen, compact, &mut out, clicked),
            Menu::Play => play_page(ui, &p, sim, st, screen, compact, &mut out, clicked),
            Menu::Setup => setup_page(ui, &p, sim, st, screen, compact, t, &mut out, clicked),
            Menu::Create => create_page(ui, &p, sim, st, screen, compact, t, &mut out, clicked),
        }

        // Bottom line: controls, data errors, version.
        let onoff = |b: bool| if b { "on" } else { "off" };
        let hint = match (page, pad::active()) {
            (Menu::Main, true) => "{p:LS} Move     {p:A} Choose".to_string(),
            (Menu::Main, false) => format!("{{k:M}} Music: {}        {{k:N}} Sound: {}", onoff(sound.0), onoff(sound.1)),
            (Menu::Setup, true) => "{p:LS} Move / change     {p:A} Choose     {p:LB} {p:RB} Map     {p:Start} Start     {p:B} Back".to_string(),
            (Menu::Setup, false) => "Click a choice to set it     {k:←} {k:→} Map     {k:Enter} Start     {k:Esc} Back".to_string(),
            (_, true) => "{p:LS} Move     {p:A} Choose     {p:B} Back".to_string(),
            (_, false) => "{k:Esc} Back".to_string(),
        };
        {
            let h = if compact { 36.0 } else { 48.0 };
            p.rect_filled(Rect::from_min_size(Pos2::new(screen.min.x, screen.max.y - h), V2::new(screen.width(), h)), 0, Color32::from_black_alpha(175));
        }
        glyph::line(&p, Pos2::new(cx, screen.max.y - if compact { 18.0 } else { 30.0 }), Align2::CENTER_CENTER, &hint, FontId::proportional(14.0), DIM);
        if let Some(e) = &sim.data_err {
            p.text(Pos2::new(cx, screen.max.y - 48.0), Align2::CENTER_CENTER, e, FontId::proportional(14.0), BAD);
        }
        p.text(Pos2::new(screen.min.x + 14.0, screen.max.y - 14.0), Align2::LEFT_BOTTOM, concat!("v", env!("CARGO_PKG_VERSION")), FontId::proportional(13.0), DIM);
    });

    // Anything opened this frame has the keys and the focus from now on.
    if st.page.is_some() || st.seed_open || st.options_open || st.arcade.open || st.journey.is_some() || st.menu != page {
        st.start_run = false;
        return out;
    }
    nav::group(ctx, Group::Title);
    menus::update_banner(ctx, screen, clicked);
    if page == Menu::Setup {
        if std::mem::take(&mut st.start_run) {
            out.start = true;
        }
        ctx.input(|i| {
            let n = sim.maps.len();
            if i.key_pressed(egui::Key::ArrowLeft) {
                out.select_map = Some((sim.map + n - 1) % n);
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                out.select_map = Some((sim.map + 1) % n);
            }
            if i.key_pressed(egui::Key::Enter) && !pad::active() {
                out.start = true;
            }
        });
    }
    out
}

/// On arriving at a page, moves the controller focus to its main entry, or on the way back to
/// what was pressed there.
fn send_focus(ctx: &egui::Context, sim: &Sim, st: &mut UiState) {
    let now = (st.menu, false);
    let was = st.shown.replace(now);
    if st.page.is_some() || sim.resume_prompt {
        // Something modal has the focus: settle it when that closes.
        st.shown = Some((st.menu, true));
        return;
    }
    if was == Some(now) {
        return;
    }
    // A setup page entered anew is about Start, whatever was pressed there before.
    if st.menu == Menu::Setup && was.is_none_or(|w| w.0 != Menu::Setup) {
        st.picks.retain(|p| p.0 != Menu::Setup);
    }
    let picked = st.picks.iter().find(|p| p.0 == st.menu).map(|p| p.1);
    nav::focus(ctx, picked.unwrap_or_else(|| {
        item(match st.menu {
            Menu::Main if sim.saved.is_some() => "Continue Run",
            Menu::Main => "Play",
            Menu::Play if sim.save.is_new() => "first",
            Menu::Play => "solo",
            Menu::Setup => "start",
            Menu::Create => "maps",
        })
    }));
}

/// Remembers what was pressed on the current page (see [`send_focus`]).
fn picked(st: &mut UiState, key: &'static str) {
    let menu = st.menu;
    st.picks.retain(|p| p.0 != menu);
    st.picks.push((menu, item(key)));
}

/// One main-menu entry: a heading-font label with an optional line under it.
fn menu_item(ui: &mut egui::Ui, p: &egui::Painter, r: Rect, label: &str, sub: Option<&str>, tint: Color32, key: &'static str) -> egui::Response {
    let resp = ui.interact(r, item(key), Sense::click());
    let hot = resp.hovered() || nav::focused(&resp);
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgba_unmultiplied(44, 38, 30, 240) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 225) });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(if hot { 2.0 } else { 1.0 }, alpha(tint, if hot { 0.9 } else { 0.35 })), StrokeKind::Inside);
    match sub {
        Some(s) => {
            p.text(Pos2::new(r.center().x, r.min.y + 17.0), Align2::CENTER_CENTER, label, FontId::new(20.0, heading()), tint);
            p.text(Pos2::new(r.center().x, r.max.y - 13.0), Align2::CENTER_CENTER, s, FontId::proportional(13.0), DIM);
        }
        None => {
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::new(19.0, heading()), tint);
        }
    }
    resp
}

/// The title: the game's name over one column of choices.
#[allow(clippy::too_many_arguments)]
fn main_menu(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, out: &mut UiOut, clicked: &mut bool) {
    let cx = screen.center().x;
    let pick = |normal: f32, small: f32| if compact { small } else { normal };
    let ty = screen.min.y + screen.height() * pick(0.16, 0.11);
    let big = pick(96.0, 66.0);
    p.text(Pos2::new(cx + 3.0, ty + 4.0), Align2::CENTER_CENTER, "FACET", FontId::new(big, heading()), alpha(Color32::BLACK, 0.6));
    p.text(Pos2::new(cx, ty), Align2::CENTER_CENTER, "FACET", FontId::new(big, heading()), GOLD);
    // (A shadow all round: the snow maps are as pale as the letters.)
    let (at, font) = (Pos2::new(cx, ty + pick(66.0, 46.0)), FontId::new(pick(20.0, 17.0), heading()));
    for d in [(1.5, 1.5), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        p.text(at + V2::new(d.0, d.1), Align2::CENTER_CENTER, "a gem maze defense", font.clone(), alpha(Color32::BLACK, 0.55));
    }
    p.text(at, Align2::CENTER_CENTER, "a gem maze defense", font, TEXT);

    let have = facet_core::trophy::ALL.iter().filter(|a| sim.save.trophies.unlocked.contains_key(a.id)).count();
    let trophies = format!("Medals, replays and achievements · {have} of {}", facet_core::trophy::ALL.len());
    let mut items: Vec<(&'static str, Option<String>, Color32)> = Vec::new();
    if let Some(s) = &sim.saved {
        items.push(("Continue Run", Some(format!("{} · {}", s.title, s.detail)), GOLD));
    }
    items.push(("Play", Some("Solo, versus bots, expedition, daily and puzzles".into()), GOLD));
    items.push(("Trophies", Some(trophies), TEXT));
    items.push(("Create", Some("Make your own maps and puzzles".into()), TEXT));
    items.push(("Settings", None, TEXT));
    items.push(("How to Play", None, TEXT));
    items.push(("Quit", None, TEXT));

    let w = 380.0f32.min(screen.width() - 40.0);
    let (tall, short, gap) = (pick(58.0, 50.0), pick(42.0, 36.0), pick(11.0, 8.0));
    let mut y = ty + pick(112.0, 76.0);
    let need: f32 = items.iter().map(|item| if item.1.is_some() { tall + gap } else { short + gap }).sum();
    let scale = ((screen.max.y - y - 40.0) / need).min(1.0);
    let (tall, short, gap) = (tall * scale, short * scale, gap * scale);
    for (label, sub, tint) in items {
        let h = if sub.is_some() { tall } else { short };
        let r = Rect::from_min_size(Pos2::new(cx - w / 2.0, y), V2::new(w, h));
        y += h + gap;
        if !menu_item(ui, p, r, label, sub.as_deref(), tint, label).nav_clicked() {
            continue;
        }
        *clicked = true;
        picked(st, label);
        match label {
            "Continue Run" => out.resume = true,
            "Play" => st.menu = Menu::Play,
            "Trophies" => st.page = Some(Page::Trophies),
            "Create" => st.menu = Menu::Create,
            "Settings" => st.page = Some(Page::Settings),
            "How to Play" => st.page = Some(Page::Help),
            _ => out.quit = true,
        }
    }
}

/// The small picture on a card.
enum Art<'a> {
    Gem(Color32),
    Gems(Color32, Color32),
    Road,
    /// The day of the month.
    Calendar(&'a str),
    Tiles,
    Map(usize),
    /// An enemy, by its number.
    Beast(usize),
}

fn art(p: &egui::Painter, r: Rect, a: &Art, sim: &Sim, st: &UiState, t: f32) {
    let c = r.center();
    let s = r.height();
    match a {
        Art::Gem(col) => plain_icon(p, c, s * 0.5, *col, GOLD),
        Art::Gems(one, two) => {
            plain_icon(p, c + V2::new(s * 0.2, -s * 0.12), s * 0.36, *two, *two);
            plain_icon(p, c + V2::new(-s * 0.2, s * 0.12), s * 0.36, *one, *one);
        }
        Art::Beast(k) => crate::bestiary::portrait(p, c, s * 0.5, &sim.bal.waves.kinds[*k], true),
        Art::Road => {
            let at = [(-0.42, 0.3), (-0.14, -0.22), (0.14, 0.2), (0.42, -0.3)].map(|(x, y)| c + V2::new(x, y) * s);
            p.line(at.to_vec(), Stroke::new(2.5, alpha(RECIPE, 0.55)));
            for (i, q) in at.into_iter().enumerate() {
                p.circle_filled(q, s * if i == 3 { 0.14 } else { 0.09 }, if i == 3 { BAD } else { RECIPE });
            }
        }
        Art::Calendar(day) => {
            let b = Rect::from_center_size(c, V2::splat(s * 0.86));
            p.rect_filled(b, CornerRadius::same(5), Color32::from_rgb(226, 222, 212));
            p.rect_filled(Rect::from_min_size(b.min, V2::new(b.width(), s * 0.24)), CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, INFO);
            p.text(b.center() + V2::new(0.0, s * 0.12), Align2::CENTER_CENTER, day, FontId::new(s * 0.42, bold()), Color32::from_rgb(30, 28, 26));
        }
        Art::Tiles => {
            let k = s * 0.27;
            for i in 0..9 {
                let q = c + V2::new((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * k * 1.1;
                let col = match i { 1 => GOOD, 3 => GOLD, 5 => INFO, 6 => BAD, _ => Color32::from_rgb(58, 52, 46) };
                p.rect_filled(Rect::from_center_size(q, V2::splat(k)), CornerRadius::same(3), col);
            }
        }
        Art::Map(m) => minimap(p, &sim.maps[*m], &st.title_routes[*m], r, t, false),
    }
}

/// A wide card: a picture, a name, one sentence on what it is, and at the right where you stand.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, p: &egui::Painter, r: Rect, key: &'static str, name: &str, what: &str, status: &str, tint: Color32, a: Art, sim: &Sim, st: &UiState, t: f32) -> bool {
    let resp = ui.interact(r, item(key), Sense::click());
    let hot = resp.hovered() || nav::focused(&resp);
    p.rect_filled(r, CornerRadius::same(5), if hot { Color32::from_rgba_unmultiplied(44, 38, 30, 242) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 228) });
    p.rect_stroke(r, CornerRadius::same(5), Stroke::new(if hot { 2.0 } else { 1.0 }, alpha(tint, if hot { 0.9 } else { 0.35 })), StrokeKind::Inside);
    let s = (r.height() - 20.0).min(56.0);
    art(p, Rect::from_center_size(Pos2::new(r.min.x + 48.0, r.center().y), V2::splat(s)), &a, sim, st, t);
    let x = r.min.x + 96.0;
    let half = if status.is_empty() { r.max.x - x - 16.0 } else { (r.max.x - x) * 0.60 };
    let lay = |text: &str, font: FontId, col: Color32, w: f32| p.layout(text.to_string(), font, col, w);
    let (name, what) = (lay(name, FontId::new(21.0, heading()), tint, half), lay(what, FontId::proportional(14.5), TEXT, half - 8.0));
    let top = r.center().y - (name.size().y + 2.0 + what.size().y) / 2.0;
    let below = top + name.size().y + 2.0;
    p.galley(Pos2::new(x, top), name, tint);
    p.galley(Pos2::new(x, below), what, TEXT);
    if !status.is_empty() {
        let g = lay(status, FontId::proportional(13.5), DIM, r.max.x - x - half - 18.0);
        p.galley(Pos2::new(x + half, r.center().y - g.size().y / 2.0), g, DIM);
    }
    resp.nav_clicked()
}

/// How far to move a page down so that `used` points of content don't hang at the top of a tall
/// screen: a little above the middle.
fn settle(screen: Rect, used: f32) -> f32 {
    ((screen.height() - used - 60.0) * 0.4).max(0.0)
}

/// The page heading, `drop` below its usual place; returns the height below it.
fn page_heading(p: &egui::Painter, screen: Rect, text: &str, sub: &str, compact: bool, drop: f32) -> f32 {
    let cx = screen.center().x;
    let y = screen.min.y + drop + if compact { 34.0 } else { 64.0 };
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, text, FontId::new(if compact { 34.0 } else { 42.0 }, heading()), GOLD);
    let y = y + if compact { 28.0 } else { 36.0 };
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, sub, FontId::proportional(15.5), TEXT);
    y + if compact { 18.0 } else { 26.0 }
}

/// Back and up to one more button under a page's cards. Returns (back, other).
fn page_buttons(ui: &mut egui::Ui, screen: Rect, y: f32, other: Option<&str>) -> (bool, bool) {
    let x = screen.center().x;
    let h = 38.0;
    let put = |ui: &mut egui::Ui, x: f32, w: f32, text: &str| {
        ui.put(Rect::from_min_size(Pos2::new(x, y), V2::new(w, h)), egui::Button::new(RichText::new(text).family(heading()).size(17.0))).nav_clicked()
    };
    match other {
        Some(o) => (put(ui, x - 206.0, 200.0, "Back"), put(ui, x + 6.0, 200.0, o)),
        None => (put(ui, x - 100.0, 200.0, "Back"), false),
    }
}

/// How to play: a card for each mode, and for a new player a first game to start with.
#[allow(clippy::too_many_arguments)]
fn play_page(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, out: &mut UiOut, clicked: &mut bool) {
    let daily = crate::Daily::today(&sim.maps, sim.bal.difficulties.len());
    let daily_status = {
        let rec = sim.save.record(&daily.key());
        let best = if rec.runs == 0 {
            "Not played yet today".to_string()
        } else if let Some(l) = rec.best_win_lives {
            format!("Won today, {l} lives left")
        } else {
            format!("Today's best: wave {}", rec.best_cleared + 1)
        };
        let muts: Vec<&str> = daily.mutators.iter().map(|m| m.name()).collect();
        format!("{} · {} · {}\n{best}", sim.maps[daily.map].name, sim.bal.difficulties[daily.diff].name, muts.join(" + "))
    };
    let journey = sim.save.record(facet_core::game::expedition::RECORD);
    let journey_status = match (journey.runs, journey.expedition_points) {
        (0, _) => "Not played yet".to_string(),
        (_, Some(n)) => format!("Cleared {} times\nHigh score {n}", journey.wins),
        _ => format!("Cleared {} times", journey.wins),
    };
    let solved = facet_core::game::Puzzle::SET.iter().filter(|z| sim.save.puzzles.contains_key(&z.code())).count();
    let new = sim.save.is_new();
    let last = |sim: &Sim, s: &Setup| if new { String::new() } else { format!("Last setup: {}", setup_text(sim, s)).replace(" · ", "\u{a0}· ").replace(" waves", "\u{a0}waves") };

    let w = 900.0f32.min(screen.width() - 60.0);
    let n = 6.0 + if new { 1.0 } else { 0.0 };
    let gap = if compact { 7.0 } else { 11.0 };
    let foot = 38.0 + if compact { 50.0 } else { 74.0 } + if sim.saved.is_some() { 22.0 } else { 0.0 };
    let head = if compact { 80.0 } else { 126.0 };
    let h = ((screen.height() - head - foot) / n - gap).min(if compact { 82.0 } else { 90.0 });
    let drop = settle(screen, head + n * (h + gap) + 62.0);
    let top = page_heading(p, screen, "Play", "How do you want to play?", compact, drop);
    let mut y = top;
    let mut next = || {
        let r = Rect::from_min_size(Pos2::new(screen.center().x - w / 2.0, y), V2::new(w, h));
        y += h + gap;
        r
    };
    let day = daily.date.rsplit('-').next().unwrap_or("").trim_start_matches('0').to_string();
    let mut cards: Vec<(&'static str, &str, String, String, Color32, Art)> = Vec::new();
    if new {
        let what = format!("Your first game: {}, {}, {} waves. Tips guide you as you go.", sim.maps[0].name, sim.bal.difficulties[0].name, sim.bal.wave_count());
        cards.push(("first", "Start Here", what, String::new(), GOLD, Art::Gem(GOLD)));
    }
    cards.push(("solo", "Solo", "Build your maze and clear every wave on your own.".into(), last(sim, &sim.save.settings.solo), GOLD, Art::Gem(Color32::from_rgb(232, 70, 90))));
    cards.push(("versus", "Versus", "Compete against up to five bots. Everyone gets the same map and gems.".into(), last(sim, &sim.save.settings.versus), INFO, Art::Gems(INFO, BAD)));
    let (first, last_boss) = sim.bal.waves.rush.as_ref().map_or((0, 0), |r| (r.kinds[0], *r.kinds.last().unwrap()));
    let what = format!("Eight rounds to build, then seven bosses in a row, from {} to {}.", sim.bal.waves.kinds[first].name, sim.bal.waves.kinds[last_boss].name);
    cards.push(("rush", "Boss Rush", what, last(sim, &sim.save.settings.rush), BAD, Art::Beast(first)));
    cards.push(("expedition", "Expedition", "Four maps in a row. Your lives, gold and relics carry over.".into(), journey_status, RECIPE, Art::Road));
    cards.push(("daily", "Daily Challenge", "One set challenge a day, the same for everyone. Starts right away.".into(), daily_status, INFO, Art::Calendar(&day)));
    cards.push(("puzzles", "Puzzles", "Stop one wave with five gems, or build the longest maze.".into(), format!("{solved} of {} solved\nA new maze trial every day", facet_core::game::Puzzle::SET.len()), GOOD, Art::Tiles));
    for (key, name, what, status, tint, a) in cards {
        if !card(ui, p, next(), key, name, &what, &status, tint, a, sim, st, 0.0) {
            continue;
        }
        *clicked = true;
        picked(st, key);
        match key {
            "first" => out.first = true,
            "solo" | "versus" | "rush" => {
                sim.open_setup(match key { "solo" => Mode::Solo, "versus" => Mode::Versus, _ => Mode::Rush });
                st.menu = Menu::Setup;
            }
            "expedition" => crate::expedition::open(st),
            "daily" => out.daily = true,
            _ => st.arcade.show(Section::Puzzles),
        }
    }
    if let Some(s) = &sim.saved {
        let text = format!("You have a run to continue ({}). Starting another one ends it. Puzzles don't.", s.title);
        p.text(Pos2::new(screen.center().x, y + 7.0), Align2::CENTER_CENTER, text, FontId::proportional(14.0), GOLD);
        y += 22.0;
    }
    let (back, code) = page_buttons(ui, screen, y + 2.0, Some("Enter a Code"));
    if back {
        st.back();
        *clicked = true;
    }
    if code {
        open_code(st);
        *clicked = true;
    }
}

/// The editors.
#[allow(clippy::too_many_arguments)]
fn create_page(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, t: f32, out: &mut UiOut, clicked: &mut bool) {
    let mut y = page_heading(p, screen, "Create", "Make something of your own", compact, settle(screen, 390.0)) + 8.0;
    let w = 760.0f32.min(screen.width() - 60.0);
    let custom = sim.maps.iter().filter(|m| m.custom).count();
    let made = match custom { 0 => String::new(), 1 => "1 map made".into(), n => format!("{n} maps made") };
    let map = sim.map;
    for (key, name, what, status, tint, a) in [
        ("maps", "Map Editor", "Draw walls, water and checkpoints. Your maps show up in Solo and Versus.", made.as_str(), GOLD, Art::Map(map)),
        ("puzzle_editor", "Puzzle Editor", "Pick a map, a wave and five gems. Share the puzzle as a short code.", "", GOOD, Art::Tiles),
    ] {
        let r = Rect::from_min_size(Pos2::new(screen.center().x - w / 2.0, y), V2::new(w, 90.0));
        y += 102.0;
        if card(ui, p, r, key, name, what, status, tint, a, sim, st, t) {
            *clicked = true;
            picked(st, key);
            if key == "maps" { out.editor = true } else { st.arcade.show(Section::Editor) }
        }
    }
    if page_buttons(ui, screen, y + 6.0, None).0 {
        st.back();
        *clicked = true;
    }
}

fn open_code(st: &mut UiState) {
    st.seed_open = true;
    st.seed_input = st.seed.map(|v| v.to_string()).unwrap_or_default();
    st.seed_error = None;
}

/// What a setup will start: map, difficulty, length (None = endless), who you play against
/// and the optional rules.
fn run_summary(map: &str, diff: &str, length: Option<u32>, contest: &str, rivals: usize, extras: &[&str]) -> String {
    let mut parts = vec![map.to_string(), diff.to_string()];
    parts.push(match length {
        None => "Endless".to_string(),
        Some(facet_core::data::BLITZ) => "Blitz, 10 waves".to_string(),
        Some(facet_core::data::RUSH) => "Seven bosses".to_string(),
        Some(l) => format!("{l} waves"),
    });
    match rivals {
        0 => {}
        1 => parts.push(format!("{contest} vs 1 rival")),
        n => parts.push(format!("{contest} vs {n} rivals")),
    }
    if !extras.is_empty() {
        parts.push(extras.join(", "));
    }
    parts.join(" · ")
}

/// A remembered setup in one line.
fn setup_text(sim: &Sim, s: &Setup) -> String {
    let map = &sim.maps[sim.maps.iter().position(|m| m.name == s.map).unwrap_or(0)].name;
    let diff = &sim.bal.difficulties[s.diff.min(sim.bal.difficulties.len() - 1)].name;
    let rivals = race::parse_lineup(&s.rivals).len();
    let endless = rivals > 0 && s.contest == Contest::LastStanding;
    let length = if sim.bal.allows_length(s.length) { s.length } else { sim.bal.wave_count() };
    run_summary(map, diff, (!endless).then_some(length), s.contest.name(), rivals, &s.extras())
}

/// The optional rules that are on, for the closed More Options row.
fn extras_text(s: &Setup, seed: Option<u64>) -> String {
    let mut on: Vec<String> = s.extras().into_iter().map(String::from).collect();
    on.extend(seed.map(|v| format!("Seed {v}")));
    if on.is_empty() { "None on".into() } else { format!("{} on: {}", on.len(), on.join(", ")) }
}

/// Steps `i` by `step` through `n` choices, wrapping at both ends.
fn wrap_step(i: usize, step: i32, n: usize) -> usize {
    (i as i32 + step).rem_euclid(n.max(1) as i32) as usize
}

/// A setup option row: every choice shown as a pill, the chosen one filled. The whole row is
/// one controller stop (left/right steps through the pills, wrapping); clicking a pill picks
/// it. A row that `enabled` is false for is dimmed, and the controller skips it. Returns the
/// newly chosen index.
#[allow(clippy::too_many_arguments)]
fn choice_row(ui: &mut egui::Ui, p: &egui::Painter, r: Rect, label: &str, opts: &[(String, Color32)], sel: usize, desc: &str, key: &str, enabled: bool, clicked: &mut bool) -> Option<usize> {
    let resp = ui.interact(r, ui.id().with(("row", key)), Sense::hover());
    // Debug: FACET3D_FOCUS=diff|length|contest focuses that row once per run.
    if std::env::var("FACET3D_FOCUS").is_ok_and(|v| v == key) {
        let flag = egui::Id::new("dbg_focus_done");
        if ui.ctx().data(|d| d.get_temp::<bool>(flag)).is_none() {
            nav::focus(ui.ctx(), resp.id);
            ui.ctx().data_mut(|d| d.insert_temp(flag, true));
        }
    }
    let step = if enabled { nav::stepper(&resp) } else { 0 };
    let focus = enabled && nav::focused(&resp);
    let hot = enabled && (resp.hovered() || focus);
    let fade = |c: Color32| if enabled { c } else { alpha(c, 0.35) };
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgba_unmultiplied(40, 35, 28, 235) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 225) });
    if focus {
        p.rect_filled(Rect::from_min_size(r.min, V2::new(4.0, r.height())), CornerRadius::same(2), GOLD);
    }
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, label, FontId::new(17.0, heading()), if focus { GOLD } else { fade(DIM) });
    let arrow = alpha(GOLD, if focus { 1.0 } else if hot { 0.7 } else { 0.3 });
    let mut x = r.min.x + 150.0;
    p.text(Pos2::new(x - 4.0, r.center().y), Align2::CENTER_CENTER, "‹", FontId::new(26.0, heading()), if enabled { arrow } else { Color32::TRANSPARENT });
    x += 8.0;
    let mut picked = None;
    for (i, (text, tint)) in opts.iter().enumerate() {
        let cw = ui.ctx().fonts_mut(|f| f.layout_no_wrap(text.clone(), FontId::proportional(15.0), TEXT).size().x) + 26.0;
        let cr = Rect::from_min_size(Pos2::new(x, r.center().y - 15.0), V2::new(cw, 30.0));
        let pill = ui.interact(cr, ui.id().with(("pill", key, i)), Sense::click());
        let on = i == sel;
        let fill = if on { fade(*tint) } else if enabled && pill.hovered() { Color32::from_rgba_unmultiplied(60, 52, 40, 240) } else { fade(Color32::from_rgba_unmultiplied(30, 27, 24, 230)) };
        p.rect_filled(cr, CornerRadius::same(15), fill);
        p.text(cr.center(), Align2::CENTER_CENTER, text, FontId::proportional(15.0), if on { Color32::BLACK } else { fade(TEXT) });
        if enabled && pill.clicked() && !on {
            picked = Some(i);
        }
        x += cw + 6.0;
    }
    p.text(Pos2::new(x + 6.0, r.center().y), Align2::CENTER_CENTER, "›", FontId::new(26.0, heading()), if enabled { arrow } else { Color32::TRANSPARENT });
    let dx = x + 26.0;
    let galley = ui.ctx().fonts_mut(|f| f.layout(desc.to_string(), FontId::proportional(13.5), if enabled { TEXT } else { DIM }, (r.max.x - dx - 14.0).max(120.0)));
    let gh = galley.size().y;
    p.galley(Pos2::new(dx, r.center().y - gh / 2.0), galley, TEXT);
    if step != 0 {
        picked = Some(wrap_step(sel, step, opts.len()));
    }
    if picked.is_some() {
        *clicked = true;
    }
    picked
}

/// Boss Rush: who's coming, in order.
fn bosses_row(p: &egui::Painter, r: Rect, sim: &Sim) {
    p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 225));
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, "Bosses", FontId::new(17.0, heading()), DIM);
    let Some(rush) = &sim.bal.waves.rush else { return };
    let size = r.height() * 0.44;
    let mut x = r.min.x + 164.0 + size;
    for &k in &rush.kinds {
        let kind = &sim.bal.waves.kinds[k];
        crate::bestiary::portrait(p, Pos2::new(x, r.center().y), size, kind, sim.save.trophies.met.contains(&kind.name));
        x += size * 2.0 + 7.0;
    }
    let text = format!("{} rounds to build before the first, {} before each of the others. {} extra gold.", rush.prelude + 1, rush.between + 1, rush.gold);
    let g = p.layout(text, FontId::proportional(13.5), TEXT, (r.max.x - x - 4.0).max(120.0));
    p.galley(Pos2::new(x - size + 14.0, r.center().y - g.size().y / 2.0), g, TEXT);
}

/// The setup page of the open mode: the map, how to win and the rivals (Versus), difficulty,
/// length and one row for everything optional. Then Start.
#[allow(clippy::too_many_arguments)]
fn setup_page(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, t: f32, out: &mut UiOut, clicked: &mut bool) {
    let cx = screen.center().x;
    let pick = |normal: f32, small: f32| if compact { small } else { normal };
    let short = screen.height() < 680.0;
    let ty = screen.min.y + if short { 24.0 } else { pick(52.0, 30.0) };
    let versus = sim.mode == Mode::Versus;
    let rush = sim.mode == Mode::Rush;
    let title = if versus { "Versus" } else if rush { "Boss Rush" } else { "Solo" };
    // Map cards: as many as fit, scrolling to keep the selection visible. The whole strip is
    // one controller stop; left/right changes the map.
    let count = sim.maps.len();
    let fit = (((screen.width() - 120.0) / 164.0).floor() as usize).max(3);
    let shown = count.min(fit);
    let first = sim.map.saturating_sub(shown / 2).min(count - shown);
    let n = shown as f32;
    let card_w = pick(180.0, 132.0).min((screen.width() - 120.0) / n - 14.0);
    // Leave room for the lines under the rows, the buttons and the controller legend.
    // Shorten the map previews before reducing any text or button sizes.
    let rh = if short { 46.0 } else { pick(54.0, 50.0) };
    let show_summary = screen.height() >= 600.0;
    let my = ty + if short { 26.0 } else { pick(40.0, 30.0) };
    let gap = pick(6.0, 5.0);
    let group_gap = pick(10.0, 6.0);
    let rows = if versus { 5.0 } else { 3.0 };
    let row_space = pick(40.0, 30.0) + rows * rh + 2.0 * gap + if versus { 2.0 * group_gap } else { 0.0 };
    let summary_space = if show_summary { pick(24.0, 21.0) } else { 0.0 };
    // Versus has two more lines there: about the rivals, and the results against them.
    let info_space = pick(38.0, 29.0) + summary_space + if versus { pick(48.0, 39.0) } else { 9.0 };
    let bh = pick(46.0, 40.0);
    let card_limit = screen.max.y - my - row_space - info_space - bh - pick(65.0, 50.0);
    let card_h = (card_w * 0.8 + 34.0).min(card_limit.max(68.0));
    let drop = settle(screen, my - screen.min.y + card_h + row_space + info_space + bh);
    let (ty, my) = (ty + drop, my + drop);
    p.text(Pos2::new(cx + 2.0, ty + 2.0), Align2::CENTER_CENTER, title, FontId::new(pick(40.0, 32.0), heading()), Color32::from_black_alpha(190));
    p.text(Pos2::new(cx, ty), Align2::CENTER_CENTER, title, FontId::new(pick(40.0, 32.0), heading()), if versus { INFO } else if rush { lerp32(BAD, TEXT, 0.2) } else { GOLD });
    let total = n * card_w + (n - 1.0) * 14.0;
    let strip = Rect::from_min_size(Pos2::new(cx - total / 2.0, my), V2::new(total, card_h));
    let strip_resp = ui.interact(strip, ui.id().with("map_strip"), Sense::hover());
    let step = nav::stepper(&strip_resp);
    if step != 0 {
        out.select_map = Some((sim.map as i32 + step).rem_euclid(count as i32) as usize);
        *clicked = true;
    }
    let strip_hot = nav::focused(&strip_resp);
    for (side, glyph, dir) in [(-1.0, "‹", -1), (1.0, "›", 1)] {
        if count <= 1 {
            break;
        }
        let c = Pos2::new(cx + side * (total / 2.0 + 24.0), my + card_h / 2.0);
        let r = Rect::from_center_size(c, V2::new(34.0, card_h * 0.6));
        let resp = ui.interact(r, ui.id().with(("map_arrow", dir)), Sense::click());
        let a = if resp.hovered() || strip_hot { 1.0 } else { 0.5 };
        p.text(c, Align2::CENTER_CENTER, glyph, FontId::new(44.0, heading()), alpha(GOLD, a));
        if resp.clicked() {
            out.select_map = Some((sim.map as i32 + dir).rem_euclid(count as i32) as usize);
            *clicked = true;
        }
    }
    for k in first..first + shown {
        let slot = (k - first) as f32;
        let r = Rect::from_min_size(Pos2::new(cx - total / 2.0 + slot * (card_w + 14.0), my), V2::new(card_w, card_h));
        let resp = ui.interact(r, ui.id().with(("map", k)), Sense::click());
        let sel = k == sim.map;
        p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(14, 12, 10, 225));
        let mm = Rect::from_min_size(r.min + V2::new(8.0, 8.0), V2::new(r.width() - 16.0, r.height() - 44.0));
        minimap(p, &sim.maps[k], &st.title_routes[k], mm, t, !sel && !resp.hovered());
        let border = if sel { GOLD } else if resp.hovered() { alpha(GOLD, 0.6) } else { alpha(GOLD, 0.2) };
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(if sel { 2.5 } else { 1.2 }, border), StrokeKind::Inside);
        let name = &sim.maps[k].name;
        let width = p.layout_no_wrap(name.clone(), FontId::new(16.0, heading()), TEXT).size().x;
        let size = (16.0 * (card_w - 12.0) / width.max(1.0)).clamp(12.0, 16.0);
        p.with_clip_rect(r.shrink(3.0)).text(Pos2::new(r.center().x, r.max.y - 18.0), Align2::CENTER_CENTER,
            name, FontId::new(size, heading()), if sel { GOLD } else { TEXT });
        {
            let set = sim.setup();
            let len = sim.run_length();
            if !set.draft && !sim.last_standing_picked() && let Some(md) = facet_core::trophy::medal(&sim.save, &sim.bal, &sim.maps[k].name, set.diff.min(sim.bal.difficulties.len() - 1), len) {
                medal_icon(p, Pos2::new(r.max.x - 16.0, r.min.y + 16.0), 9.0, Some(md));
            }
        }
        if resp.clicked() && !sel {
            out.select_map = Some(k);
            *clicked = true;
        }
    }
    let map_name = sim.maps[sim.map].name.clone();
    // (On a dark strip: sand and snow behind it are as bright as the text.)
    let about = p.layout_no_wrap(sim.maps[sim.map].desc.clone(), FontId::proportional(15.0), TEXT);
    let at = Rect::from_center_size(Pos2::new(cx, my + card_h + pick(20.0, 15.0)), about.size());
    p.rect_filled(at.expand2(V2::new(12.0, 3.0)), CornerRadius::same(4), Color32::from_black_alpha(120));
    p.galley(at.min, about, TEXT);

    // Option rows: each is one controller stop (left/right changes it) with every choice shown.
    let w = 1000.0f32.min(screen.width() - 60.0);
    let x0 = cx - w / 2.0;
    let mut y = my + card_h + pick(40.0, 30.0);
    let row = |y: f32| Rect::from_min_size(Pos2::new(x0, y), V2::new(w, rh));
    // The line under the rows: who the rivals are, or what the hovered or focused chip does.
    let mut help = String::new();
    if versus {
        let contest = sim.setup().contest;
        let desc = match contest {
            Contest::Showdown => "Clear every wave with the most lives left. Take as long as you like to build.".to_string(),
            Contest::LastStanding => "Waves keep coming and get harder. The last board standing wins.".to_string(),
            Contest::Race => format!(
                "Be the first to clear every wave. The clock runs while you build. Each lost life adds {} seconds.",
                facet_core::game::LIFE_PENALTY
            ),
        };
        let opts: Vec<(String, Color32)> = Contest::ALL.iter().map(|c| (c.name().to_string(), INFO)).collect();
        let ci = Contest::ALL.iter().position(|&c| c == contest).unwrap_or(0);
        if let Some(i) = choice_row(ui, p, row(y), "How to Win", &opts, ci, &desc, "contest", true, clicked) {
            sim.setup_mut().contest = Contest::ALL[i];
        }
        y += rh + gap;

        // Rivals: one chip per slot (click cycles its skill), then add / remove.
        let r = row(y);
        p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 225));
        p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, "Rivals", FontId::new(17.0, heading()), DIM);
        let mut lineup = race::parse_lineup(&sim.setup().rivals);
        let mut changed = false;
        let mut x = r.min.x + 150.0;
        let chip = |ui: &mut egui::Ui, x: f32, text: &str, fill: Color32, color: Color32| {
            let cw = ui.ctx().fonts_mut(|f| f.layout_no_wrap(text.into(), FontId::proportional(14.0), TEXT).size().x) + 24.0;
            let cr = Rect::from_min_size(Pos2::new(x, r.center().y - 13.0), V2::new(cw, 26.0));
            let b = egui::Button::new(RichText::new(text).size(14.0).color(color)).fill(fill).corner_radius(CornerRadius::same(13));
            (ui.put(cr, b), cw)
        };
        for k in 0..lineup.len() {
            let sk = lineup[k];
            let (resp, cw) = chip(ui, x, sk.name(), lerp32(skill_color(sk), Color32::BLACK, 0.55), lerp32(skill_color(sk), Color32::WHITE, 0.35));
            if resp.hovered() || nav::focused(&resp) {
                help = format!("{}: {}. Press to pick another skill.", sk.name(), race::skill_blurb(sk));
            }
            if resp.nav_clicked() {
                let i = race::RIVAL_SKILLS.iter().position(|&s| s == sk).unwrap_or(0);
                lineup[k] = race::RIVAL_SKILLS[(i + 1) % race::RIVAL_SKILLS.len()];
                changed = true;
            }
            x += cw + 8.0;
        }
        let plain = Color32::from_rgba_unmultiplied(30, 27, 24, 230);
        if lineup.len() < race::MAX_RIVALS {
            let label = if lineup.len() == 1 { "+ Add a rival" } else { "+" };
            let (resp, cw) = chip(ui, x, label, plain, GOLD);
            if resp.hovered() || nav::focused(&resp) {
                help = "Add a rival: a bot that plays the same map and gems.".to_string();
            }
            if resp.nav_clicked() {
                lineup.push(lineup.last().copied().unwrap_or(bot::Skill::Proficient));
                changed = true;
            }
            x += cw + 8.0;
        }
        // The last one stays: without a rival it would be Solo.
        if lineup.len() > 1 {
            let (resp, _) = chip(ui, x, "−", plain, TEXT);
            if resp.hovered() || nav::focused(&resp) {
                help = "Remove the last rival.".to_string();
            }
            if resp.nav_clicked() {
                lineup.pop();
                changed = true;
            }
        }
        if help.is_empty() {
            let kinds: Vec<_> = race::RIVAL_SKILLS.into_iter().filter(|k| lineup.contains(k)).map(|k| format!("{}: {}", k.name(), race::skill_blurb(k))).collect();
            help = kinds.join("  ·  ");
        }
        if changed {
            sim.setup_mut().rivals = lineup.iter().map(|s| s.name().to_string()).collect();
            *clicked = true;
        }
        y += rh + group_gap;

    }

    let nd = sim.bal.difficulties.len();
    let di = sim.setup().diff.min(nd - 1);
    let d = &sim.bal.difficulties[di];
    let boss = if d.boss_lives >= d.lives { "An escaped boss ends the run".to_string() } else { format!("Escaped boss: −{} lives", d.boss_lives) };
    let desc = format!("{}\n{} lives · {boss}", d.desc, d.lives);
    let opts: Vec<(String, Color32)> = sim.bal.difficulties.iter().enumerate().map(|(i, d)| (d.name.clone(), diff_color(i))).collect();
    if let Some(i) = choice_row(ui, p, row(y), "Difficulty", &opts, di, &desc, "diff", true, clicked) {
        sim.setup_mut().diff = i;
    }
    y += rh + gap;

    let mut lengths = sim.bal.waves.lengths.clone();
    lengths.sort_unstable();
    let length = sim.run_length();
    let li = lengths.iter().position(|&l| l == length).unwrap_or(0);
    let last_kind = &sim.bal.waves.kinds[sim.bal.kind_for_wave(length - 1, length)];
    let desc = if sim.last_standing_picked() {
        // No length to pick: the run plays on until you're out. The row stays (dimmed and
        // skipped by the controller) so the rows below don't jump.
        "Endless: Last One Standing plays on until you're out.".to_string()
    } else {
        let name = if length == sim.bal.wave_count() { "Classic" } else if li + 1 == lengths.len() { "Long" } else { "Extended" };
        if length == facet_core::data::BLITZ {
            "+40 gold, better gems, half-price quality. Bosses on 5 and 10.".to_string()
        } else {
            format!("{name} ends with {}. Endless follows.", last_kind.name)
        }
    };
    let opts: Vec<(String, Color32)> = lengths.iter().map(|&l| {
        let label = if l == facet_core::data::BLITZ { "Blitz · 10".to_string() } else { format!("{l} waves") };
        (label, GOLD)
    }).collect();
    if rush {
        bosses_row(p, row(y), sim);
    } else if let Some(i) = choice_row(ui, p, row(y), "Length", &opts, li, &desc, "length", !sim.last_standing_picked(), clicked) {
        sim.setup_mut().length = lengths[i];
    }
    y += rh + gap;

    // Everything optional sits behind one row that says what is on.
    let r = row(y);
    let resp = ui.interact(r, item("more"), Sense::click());
    let hot = resp.hovered() || nav::focused(&resp);
    let on = !sim.setup().extras().is_empty() || st.seed.is_some();
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgba_unmultiplied(40, 35, 28, 235) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 225) });
    if nav::focused(&resp) {
        p.rect_filled(Rect::from_min_size(r.min, V2::new(4.0, r.height())), CornerRadius::same(2), GOLD);
    }
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, "More Options", FontId::new(17.0, heading()), if hot { GOLD } else { DIM });
    p.text(Pos2::new(r.min.x + 164.0, r.center().y), Align2::LEFT_CENTER, extras_text(sim.setup(), st.seed), FontId::proportional(15.0), if on { GOLD } else { TEXT });
    p.text(Pos2::new(r.max.x - 40.0, r.center().y), Align2::RIGHT_CENTER, "Draft, mutators and seed", FontId::proportional(13.5), DIM);
    p.text(Pos2::new(r.max.x - 20.0, r.center().y - 2.0), Align2::CENTER_CENTER, "›", FontId::new(26.0, heading()), alpha(GOLD, if hot { 1.0 } else { 0.5 }));
    if resp.nav_clicked() {
        picked(st, "more");
        st.options_open = true;
        *clicked = true;
    }

    // Keep the match record readable over bright maps and the moving title demo.
    p.rect_filled(Rect::from_min_size(Pos2::new(x0, y + rh), V2::new(w, info_space - 3.0)),
        CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 200));
    y += rh + pick(8.0, 4.0);
    if versus {
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, &help, FontId::proportional(13.5), INFO);
        y += pick(24.0, 20.0);
    }

    // What you will start, its record, then Back / Start.
    if show_summary {
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, setup_text(sim, sim.setup()), FontId::new(16.0, heading()), TEXT);
        y += summary_space;
    }

    // Record for this exact choice, then Back / Start.
    let s = sim.setup();
    let lineup = race::parse_lineup(&s.rivals);
    let d = &sim.bal.difficulties[s.diff.min(nd - 1)];
    let rec = sim.save.record(&contest_key(record_key_with(&map_name, &d.name, length_tag(&sim.bal, length), &s.mutators), sim.last_standing_picked(), s.draft));
    let best = if rec.runs == 0 {
        "No runs yet with these choices".to_string()
    } else {
        let mut b = match rec.best_win_lives {
            Some(l) => format!("Cleared {} of {} runs  ·  best {l} lives left", rec.wins, rec.runs),
            None => format!("{} run{}  ·  best: cleared {} of {length} {}", rec.runs, if rec.runs == 1 { "" } else { "s" }, rec.best_cleared.min(length), if rush { "bosses" } else { "waves" }),
        };
        if rec.best_cleared > length {
            b.push_str(&format!("  ·  endless wave {}", rec.best_cleared + 1));
        }
        b
    };
    // Racing on the clock: the fastest finish with these choices.
    let racing = s.contest == Contest::Race && versus;
    let best = match rec.best_race {
        Some(b) if racing => format!("{best}  ·  best race {} (building {})", facet_core::game::clock_text(b.time), facet_core::game::clock_text(b.build)),
        _ => best,
    };
    let medal = if !s.draft && !sim.last_standing_picked() && s.mutators.is_empty() { facet_core::trophy::medal(&sim.save, &sim.bal, &map_name, s.diff, length) } else { None };
    let best = match medal {
        Some(md) => format!("{} medal  ·  {best}", md.name()),
        None => best,
    };
    let tr = p.text(Pos2::new(cx, y), Align2::CENTER_TOP, best, FontId::proportional(14.0), if rec.wins > 0 { GOLD } else { DIM });
    if medal.is_some() {
        medal_icon(p, Pos2::new(tr.min.x - 14.0, tr.center().y), 8.0, medal);
    }
    let results = rec.contests.get(s.contest.name()).filter(|_| !lineup.is_empty());
    if let Some(scores) = results {
        let vs = race::RIVAL_SKILLS.into_iter()
            .filter(|k| lineup.contains(k))
            .filter_map(|k| scores.opponents.get(k.name()).map(|c| format!("{} {}/{}", k.name(), c.wins, c.races)))
            .collect::<Vec<_>>();
        y += pick(24.0, 19.0);
        let mut line = format!("{} wins {}/{}  ·  Podiums {}", s.contest.name(), scores.wins, scores.played, scores.podiums);
        if !vs.is_empty() {
            line.push_str(&format!("  ·  vs {}", vs.join("  ·  ")));
        }
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, line, FontId::proportional(14.0), TEXT);
        y += pick(30.0, 24.0);
    } else if !lineup.is_empty() && !rec.rivals.is_empty() {
        // Before per-board results, one overall win counted once per skill across modes.
        let legacy = race::RIVAL_SKILLS.into_iter()
            .filter_map(|k| rec.rivals.get(k.name()).map(|c| format!("{} {}/{}", k.name(), c.wins, c.races)))
            .collect::<Vec<_>>();
        y += pick(24.0, 19.0);
        let line = format!("Past match wins by lineup skill  ·  {}", legacy.join("  ·  "));
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, line, FontId::proportional(14.0), DIM);
        y += pick(30.0, 24.0);
    } else {
        // Room for the head-to-head line even without one, so Start never moves.
        y += if versus { pick(54.0, 43.0) } else { pick(39.0, 32.0) };
    }
    let slot = |offset: f32, width: f32| Rect::from_min_size(Pos2::new(cx + offset, y), V2::new(width, bh));
    if ui.put(slot(-246.0, 180.0), egui::Button::new(RichText::new("Back").family(heading()).size(18.0))).nav_clicked() {
        st.back();
        *clicked = true;
    }
    let r = slot(-54.0, 300.0);
    ui.put(r, egui::Button::new(RichText::new("Start").family(heading()).size(22.0).color(Color32::BLACK)).fill(GOLD));
    // `send_focus` targets this id when the page opens.
    if ui.interact(r, item("start"), Sense::click()).nav_clicked() {
        out.start = true;
        *clicked = true;
    }
}

/// One on/off line in the More Options window: a checkbox, a name and what it does.
fn option_line(ui: &mut egui::Ui, name: &str, desc: &str, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(V2::new(ui.available_width(), 33.0), Sense::click());
    let p = ui.painter();
    let hot = resp.hovered() || nav::focused(&resp);
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgb(48, 42, 33) } else if on { Color32::from_rgb(40, 34, 22) } else { Color32::from_rgb(25, 22, 19) });
    let b = Rect::from_center_size(Pos2::new(r.min.x + 20.0, r.center().y), V2::splat(16.0));
    if on {
        p.rect_filled(b, CornerRadius::same(3), GOLD);
        p.line(vec![b.min + V2::new(3.0, 8.0), b.min + V2::new(6.5, 12.0), b.min + V2::new(13.0, 4.0)], Stroke::new(2.4, Color32::BLACK));
    } else {
        p.rect_stroke(b, CornerRadius::same(3), Stroke::new(1.5, DIM), StrokeKind::Inside);
    }
    p.text(Pos2::new(r.min.x + 40.0, r.center().y), Align2::LEFT_CENTER, name, FontId::new(15.5, bold()), if on { GOLD } else { TEXT });
    p.text(Pos2::new(r.min.x + 172.0, r.center().y), Align2::LEFT_CENTER, desc, FontId::proportional(14.5), TEXT);
    resp.nav_clicked()
}

/// Draft, the mutators and the seed, each explained where it stands (a controller can't hover).
fn options_window(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) {
    nav::group(ctx, Group::Modal);
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "options_bg".into()))
        .rect_filled(ctx.content_rect(), CornerRadius::ZERO, Color32::from_black_alpha(135));
    let mut close = false;
    egui::Area::new("more_options".into()).anchor(Align2::CENTER_CENTER, V2::ZERO).show(ctx, |ui| {
        egui::Frame::new().inner_margin(Margin::same(22)).fill(Color32::from_rgb(17, 15, 12))
            .stroke(Stroke::new(1.5, GOLD)).corner_radius(CornerRadius::same(6)).show(ui, |ui| {
            ui.set_width(620.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new("More Options").family(heading()).size(26.0).color(GOLD));
            small(ui, "Leave these off for the standard game. Your records are kept apart for each combination.", TEXT);
            ui.add_space(4.0);
            let s = sim.setup_mut();
            if option_line(ui, "Draft", "Choose each gem you place from three.", s.draft) {
                s.draft = !s.draft;
                *clicked = true;
            }
            ui.add_space(3.0);
            small(ui, "Mutators change the rules", DIM);
            for m in Mutator::ALL {
                let on = s.mutators.contains(&m);
                if option_line(ui, m.name(), m.desc(), on) {
                    if on { s.mutators.retain(|x| *x != m) } else { s.mutators.push(m) }
                    *clicked = true;
                }
            }
            ui.add_space(3.0);
            let none = s.extras().is_empty() && st.seed.is_none();
            let what = match st.seed {
                Some(v) => format!("Seed {v}: the same gems every time."),
                None => "Seed: random gems each run.".into(),
            };
            ui.horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.label(RichText::new(what).size(14.5).color(if st.seed.is_some() { GOLD } else { TEXT }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_sized([210.0, 32.0], egui::Button::new(RichText::new("Enter a Seed or Code").size(15.0).color(INFO))).nav_clicked() {
                        open_code(st);
                        *clicked = true;
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let off = egui::Button::new(RichText::new("Turn Everything Off").size(16.0));
                if ui.add_enabled_ui(!none, |ui| ui.add_sized([210.0, 38.0], off)).inner.nav_clicked() {
                    let s = sim.setup_mut();
                    s.draft = false;
                    s.mutators.clear();
                    st.seed = None;
                    *clicked = true;
                }
                let done = egui::Button::new(RichText::new("Done").family(heading()).size(19.0).color(Color32::BLACK)).fill(GOLD);
                close = ui.add_sized([ui.available_width(), 38.0], done).nav_clicked();
            });
        });
    });
    if close {
        st.back();
        *clicked = true;
    }
}

/// A seed or challenge code, typed, pasted or entered with the controller.
fn seed_dialog(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) {
    nav::group(ctx, Group::Modal);
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "seed_bg".into()))
        .rect_filled(ctx.content_rect(), CornerRadius::ZERO, Color32::from_black_alpha(135));
    egui::Area::new("seed_entry".into()).anchor(Align2::CENTER_CENTER, V2::ZERO).show(ctx, |ui| {
        egui::Frame::new().inner_margin(Margin::same(24)).fill(Color32::from_rgb(17, 15, 12))
            .stroke(Stroke::new(1.5, GOLD)).corner_radius(CornerRadius::same(6)).show(ui, |ui| {
            ui.set_width(488.0);
            ui.label(RichText::new("Seed or challenge").family(heading()).size(26.0).color(GOLD));
            small(ui, "A number fixes the gems you roll. A challenge code (F1) also sets the map, rules and rivals.", TEXT);
            ui.add_space(10.0);
            let edit = ui.add(egui::TextEdit::singleline(&mut st.seed_input).hint_text("Type or paste a seed or F1 code").char_limit(65).desired_width(488.0));
            if !pad::active() && !edit.has_focus() {
                edit.request_focus();
            }
            if edit.changed() { st.seed_error = None; }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            for row in [["1","2","3","F1-"],["4","5","6","-"],["7","8","9","Erase"],["Clear","0","Random","Back"]] {
                ui.horizontal(|ui| {
                    for key in row {
                        if ui.add_sized([115.0, 34.0], egui::Button::new(key)).nav_clicked() {
                            *clicked = true;
                            st.seed_error = None;
                            match key {
                                "Clear" => st.seed_input.clear(),
                                "Random" => { st.seed = None; st.seed_open = false; }
                                "Back" => st.seed_open = false,
                                "Erase" => { st.seed_input.pop(); }
                                _ if st.seed_input.len() + key.len() <= 64 => st.seed_input.push_str(key),
                                _ => {}
                            }
                        }
                    }
                });
            }
            ui.add_space(8.0);
            if let Some(error) = st.seed_error { small(ui, error, BAD); }
            let apply = egui::Button::new(RichText::new("Use this code").color(Color32::BLACK).size(17.0)).fill(GOLD);
            if ui.add_sized([488.0, 40.0], apply).nav_clicked() || enter {
                *clicked = true;
                match crate::challenge::parse(&st.seed_input, &sim.bal, &sim.maps) {
                    Err(error) => st.seed_error = Some(error),
                    Ok((seed, rules)) => {
                        if let Some(rules) = rules {
                            sim.apply_rules(rules);
                        } else if st.menu != Menu::Setup {
                            sim.open_setup(Mode::Solo);
                        }
                        // Show what the code set up.
                        st.menu = Menu::Setup;
                        st.options_open = false;
                        st.seed = Some(seed);
                        st.seed_open = false;
                    }
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_has_independent_records() {
        assert_eq!(contest_key("Classic".into(), false, false), "Classic");
        assert_eq!(contest_key("Classic".into(), false, true), "Classic · Draft");
        assert_eq!(contest_key("Classic".into(), true, true), "Classic · Draft · Last One Standing");
    }

    /// Left/right on an option row wraps at both ends, and a one-choice row stays put.
    #[test]
    fn choices_wrap() {
        assert_eq!(wrap_step(0, -1, 3), 2);
        assert_eq!(wrap_step(2, 1, 3), 0);
        assert_eq!(wrap_step(1, 1, 3), 2);
        assert_eq!(wrap_step(0, 1, 1), 0);
        assert_eq!(wrap_step(0, 1, 0), 0);
    }

    /// The summary names what will start: alone or against rivals, endless or a length.
    #[test]
    fn summary_text() {
        assert_eq!(run_summary("Maze", "Normal", Some(20), "Showdown", 0, &[]), "Maze · Normal · 20 waves");
        assert_eq!(
            run_summary("Maze", "Hard", None, "Last One Standing", 2, &["Horde", "Haste"]),
            "Maze · Hard · Endless · Last One Standing vs 2 rivals · Horde, Haste"
        );
        assert!(run_summary("Maze", "Hard", Some(30), "Race", 1, &[]).ends_with("Race vs 1 rival"));
    }

    /// The closed More Options row never hides that something is on.
    #[test]
    fn extras_are_listed() {
        let mut s = Setup::default();
        assert_eq!(extras_text(&s, None), "None on");
        s.draft = true;
        assert_eq!(extras_text(&s, None), "1 on: Draft");
        s.mutators.push(Mutator::Horde);
        assert_eq!(extras_text(&s, Some(42)), "3 on: Draft, Horde, Seed 42");
    }

    #[test]
    fn back_goes_up_one_page() {
        let mut st = UiState::default();
        (st.menu, st.options_open, st.seed_open, st.seed) = (Menu::Setup, true, true, Some(7));
        st.back();
        assert!(!st.seed_open && st.options_open, "the top window closes first");
        st.back();
        assert_eq!((st.options_open, st.menu, st.seed), (false, Menu::Setup, Some(7)));
        st.back();
        assert_eq!((st.menu, st.seed), (Menu::Play, None), "a seed doesn't follow you into another mode");
        st.back();
        st.back();
        assert_eq!(st.menu, Menu::Main);
        assert_eq!(Menu::Create.up(), Menu::Main);
    }

    /// One frame of the title screen without a window, driven by the controller.
    fn frame(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, input: nav::NavInput) -> UiOut {
        let screen = Rect::from_min_size(Pos2::ZERO, V2::new(985.0, 615.0));
        let mut out = UiOut::default();
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let ctx = ui.ctx().clone();
            nav::begin(&ctx, input, true);
            out = show(&ctx, sim, st, (true, true), screen, 0.0, &mut false);
        });
        out
    }

    fn press() -> nav::NavInput {
        nav::NavInput { press: true, ..Default::default() }
    }

    fn headless() -> egui::Context {
        let ctx = egui::Context::default();
        crate::ui::install_fonts(&ctx);
        ctx
    }

    /// Starting at a page's first focus, the stick reaches every button on it (at the Deck's
    /// largest menu size), and nothing sticks out of the screen.
    #[test]
    fn a_controller_reaches_everything() {
        use nav::Dir::*;
        for (name, menu, mode) in [
            ("main", Menu::Main, Mode::Solo), ("play", Menu::Play, Mode::Solo), ("create", Menu::Create, Mode::Solo), ("solo", Menu::Setup, Mode::Solo),
            ("versus", Menu::Setup, Mode::Versus), ("rush", Menu::Setup, Mode::Rush), ("options", Menu::Setup, Mode::Solo), ("code", Menu::Play, Mode::Solo),
        ] {
            let ctx = headless();
            let mut sim = crate::arcade::tests::fixture();
            let mut st = UiState::default();
            sim.open_setup(mode);
            if mode == Mode::Versus {
                sim.setup_mut().rivals = vec!["Proficient".into(); 5];
            }
            (st.menu, st.options_open, st.seed_open) = (menu, name == "options", name == "code");
            for _ in 0..4 {
                frame(&ctx, &mut sim, &mut st, Default::default());
            }
            let mut seen = vec![nav::current(&ctx).expect(name)];
            let mut k = 0;
            while k < seen.len() {
                for dir in [Up, Down, Left, Right] {
                    nav::focus(&ctx, seen[k]);
                    frame(&ctx, &mut sim, &mut st, Default::default());
                    frame(&ctx, &mut sim, &mut st, nav::NavInput { dir: Some(dir), ..Default::default() });
                    let at = nav::current(&ctx).unwrap();
                    if !seen.contains(&at) {
                        seen.push(at);
                    }
                }
                k += 1;
            }
            let all = nav::places(&ctx);
            assert!(all.len() > 1, "{name}");
            for (id, r) in all {
                assert!(seen.contains(&id), "{name}: can't reach the button at {r:?}");
                assert!(r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= 985.0 && r.max.y <= 615.0, "{name}: off the screen at {r:?}");
            }
        }
    }

    /// A new player starts with two presses. Later, the last setup takes three.
    #[test]
    fn few_presses_to_a_game() {
        let ctx = headless();
        let mut sim = crate::arcade::tests::fixture();
        sim.saved = None;
        let mut st = UiState::default();
        let tap = |sim: &mut Sim, st: &mut UiState| {
            for _ in 0..3 {
                frame(&ctx, sim, st, Default::default());
            }
            frame(&ctx, sim, st, press())
        };
        tap(&mut sim, &mut st);
        assert_eq!(st.menu, Menu::Play);
        assert!(tap(&mut sim, &mut st).first);
        sim.save.record_end("Crossroads / Normal", 3, false);
        let mut st = UiState::default();
        tap(&mut sim, &mut st);
        tap(&mut sim, &mut st);
        assert_eq!((st.menu, sim.mode), (Menu::Setup, Mode::Solo));
        assert!(tap(&mut sim, &mut st).start);
        // Back on the way out lands on what was pressed, never on Quit.
        st.back();
        st.back();
        tap(&mut sim, &mut st);
        assert_eq!(st.menu, Menu::Play);
    }

    /// The puzzle page opens on its Play button, and leaving the puzzle leads back up to Play.
    #[test]
    fn into_a_puzzle_and_back() {
        let ctx = headless();
        let mut sim = crate::arcade::tests::fixture();
        let mut st = UiState::default();
        st.menu = Menu::Play;
        frame(&ctx, &mut sim, &mut st, Default::default());
        nav::focus(&ctx, item("puzzles"));
        for input in [Default::default(), press(), Default::default(), Default::default(), press()] {
            frame(&ctx, &mut sim, &mut st, input);
        }
        assert!(sim.game.puzzle.is_some());
        crate::ui::handle_request(&mut sim, &mut st, menus::Request::Quit);
        assert!(st.arcade.open);
        st.back();
        assert_eq!((st.arcade.open, st.menu), (false, Menu::Play));
    }

    /// Puzzles belong to Play, the puzzle editor to Create and replays to Trophies.
    #[test]
    fn sections_return_where_they_belong() {
        for (section, menu, page) in [(Section::Puzzles, Menu::Play, None), (Section::Editor, Menu::Create, None), (Section::Replays, Menu::Main, Some(Page::Trophies))] {
            let mut st = UiState::default();
            st.arcade.show(section);
            st.back();
            assert_eq!((st.arcade.open, st.menu, st.page), (false, menu, page));
        }
    }
}
