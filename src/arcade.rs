//! One-wave challenges and local bests. Only decisions and split times cross the clipboard.
use std::collections::BTreeMap;
use bevy_egui::egui::{self, Align2, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use facet_core::game::{Contest, Game, Puzzle, Replay, Split, TICKS_PER_SECOND};
use crate::{challenge, Screen, Sim, ui::{self, UiState, DIM, GOLD, GOOD, INFO, TEXT, heading, small}};
use crate::nav::{self, Group, NavExt};
use crate::title::Menu;

/// The tab with the Maze Trials.
pub const TRIALS: usize = 4;

pub type Library = BTreeMap<String, Replay>;
const LIMIT: usize = 512 * 1024;

pub fn library() -> Library {
    facet_core::save::user_dir().and_then(|p| std::fs::read(p.join("replays-r1.json")).ok())
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_library(best: &Library) -> std::io::Result<()> {
    let dir = facet_core::save::user_dir().ok_or_else(|| std::io::Error::other("Missing save directory"))?;
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join("replays-r1.tmp");
    std::fs::write(&tmp, serde_json::to_vec(best)?)?;
    std::fs::rename(tmp, dir.join("replays-r1.json"))
}

pub fn recording(g: &Game, code: &str) -> Option<Replay> {
    let tape = g.tape.as_ref()?;
    if g.exhibition() || g.history.is_empty() { return None; }
    Some(Replay { challenge: code.into(), tape: tape.clone(), splits: g.history.clone() })
}

pub fn encode(replay: &Replay) -> String {
    format!("R1-{}", serde_json::to_string(replay).expect("integer replay fields"))
}

fn decode(text: &str) -> Result<Replay, &'static str> {
    if text.len() > LIMIT { return Err("Replay is too large."); }
    let body = text.trim().strip_prefix("R1-").ok_or("Expected a P1 puzzle or R1 replay.")?;
    serde_json::from_str(body).map_err(|_| "Incomplete or incompatible replay.")
}

pub fn score(s: &Split, race: bool) -> String {
    let sec = TICKS_PER_SECOND as f64;
    if s.lives == 0 { format!("Out on W{} · {} dmg", s.wave, s.damage) }
    else if race { format!("W{} · {:.2}s incl. penalties", s.wave, s.race as f64 / sec) }
    else { format!("W{} · {} lives · {} powers · {:.2}s combat", s.wave, s.lives, s.powers, s.combat as f64 / sec) }
}

pub fn comparison(g: &Game) -> Option<String> {
    if g.ghost.is_empty() { return None; }
    let Some(a) = g.history.last() else {
        let first = &g.ghost[0];
        return Some(if g.contest == Contest::Race {
            format!("Ghost W1 · {:.2}s with penalties", first.race as f64 / TICKS_PER_SECOND as f64)
        } else { format!("Ghost W1 · {} lives · {} powers", first.lives, first.powers) });
    };
    let Some(b) = g.ghost.get(a.wave as usize - 1) else { return Some("Past the ghost’s final wave".into()) };
    let delta = |a: u64, b: u64| (a as f64 - b as f64) / TICKS_PER_SECOND as f64;
    Some(if g.contest == Contest::Race {
        format!("W{} vs ghost  ·  {:+.2}s with penalties", a.wave, delta(a.race, b.race))
    } else {
        format!("W{} vs ghost  ·  {:+} lives  ·  {:+} powers  ·  {:+.2}s", a.wave, a.lives - b.lives,
            a.powers as i64 - b.powers as i64, delta(a.combat, b.combat))
    })
}

impl Sim {
    pub fn best_key(&self) -> String {
        let mode = if self.rivals.is_empty() { "Solo" } else { self.game.contest.name() };
        if self.game.contest == Contest::LastStanding { self.run_key() } else { format!("{} · {mode}", self.run_key()) }
    }

    pub fn capture(&mut self) {
        let g = &self.game;
        let Some(challenge) = challenge::code(g, &self.rivals) else { return };
        let Some(replay) = recording(g, &challenge) else { return };
        let (_, _, fresh) = match self.replay_setup(&replay) {
            Ok(setup) => setup,
            Err(_) => return,
        };
        let key = self.best_key();
        if self.best.get(&key).is_none_or(|old| replay.better_than(old, fresh.contest)) {
            self.best.insert(key, replay);
            if let Err(e) = save_library(&self.best) { eprintln!("Saving best replay: {e}"); }
        }
    }

    pub(crate) fn exhibit(&mut self, game: Game, map: usize) {
        self.game = game;
        self.map = map;
        self.watch = None;
        self.rivals.clear();
        self.daily = None;
        self.test_map = None;
        self.screen = Screen::Playing;
        self.acc = 0.0;
        self.pending = true;
    }

    pub fn puzzle(&mut self, puzzle: Puzzle) -> Result<(), &'static str> {
        self.exhibit(puzzle.build(&self.bal, &self.maps)?, puzzle.map);
        Ok(())
    }

    fn replay_setup(&self, replay: &Replay) -> Result<(u64, challenge::Rules, Game), &'static str> {
        let (seed, rules) = challenge::parse(&replay.challenge, &self.bal, &self.maps)?;
        let r = rules.ok_or("Replay is missing the rules.")?;
        let mut g = Game::with_options(self.bal.clone(), self.maps[r.map].clone(), r.diff, r.length, r.mutators.clone(), Some(seed));
        g.draft = r.draft;
        g.set_contest(r.contest);
        replay.validate(&g)?;
        Ok((seed, r, g))
    }

    pub fn replay(&mut self, replay: Replay, race: bool) -> Result<(), &'static str> {
        let (seed, r, mut g) = self.replay_setup(&replay)?;
        if race {
            if self.saved.is_some() { return Err("Finish your saved run first. Watching is always safe."); }
            self.start(r, Some(seed));
            self.game.ghost = replay.splits;
        } else {
            g.watch_replay(replay)?;
            self.exhibit(g, r.map);
        }
        Ok(())
    }
}

/// What the window shows. Each belongs to its own page of the title screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Puzzles,
    Editor,
    Replays,
}

impl Section {
    /// The title page underneath (replays are opened from Trophies, over the main one).
    pub fn menu(self) -> Menu {
        match self {
            Section::Puzzles => Menu::Play,
            Section::Editor => Menu::Create,
            Section::Replays => Menu::Main,
        }
    }
}

impl Arcade {
    pub fn show(&mut self, s: Section) {
        self.open = true;
        self.fresh = true;
        self.message.clear();
        // Keep the tab when there is a choice of them.
        if self.section() != s {
            self.tab = match s { Section::Puzzles => 0, Section::Editor => 2, Section::Replays => 3 };
        }
    }

    pub fn section(&self) -> Section {
        match self.tab { 0 | 1 | TRIALS => Section::Puzzles, 2 => Section::Editor, _ => Section::Replays }
    }
}

#[derive(Default)]
pub struct Arcade {
    pub open: bool,
    /// Just opened: the controller starts on the main button.
    fresh: bool,
    /// Weekly puzzle, all puzzles, puzzle editor, replays, Maze Trials.
    pub tab: usize,
    index: usize,
    best: usize,
    pub custom: Option<Puzzle>,
    pub preview: Option<Game>,
    imported: Option<Replay>,
    text: String,
    message: String,
}

fn button(ui: &mut egui::Ui, name: &str, active: bool) -> bool {
    let b = egui::Button::new(RichText::new(name).size(16.0).color(if active { Color32::BLACK } else { TEXT }))
        .min_size(Vec2::new(30.0, 29.0));
    ui.add(if active { b.fill(GOLD) } else { b }).nav_clicked()
}

/// The main button of a section, which takes the controller focus when that opens.
fn main_button(ui: &mut egui::Ui, name: &str, fresh: &mut bool) -> bool {
    let b = egui::Button::new(RichText::new(name).size(16.0).color(Color32::BLACK)).min_size(Vec2::new(30.0, 29.0)).fill(GOLD);
    let r = ui.add(b);
    if std::mem::take(fresh) {
        nav::focus(ui.ctx(), r.id);
    }
    r.nav_clicked()
}

fn cycle(ui: &mut egui::Ui, label: &str, value: &str, count: usize, i: &mut usize) {
    ui.horizontal(|ui| {
        ui.add_sized([82.0, 28.0], egui::Label::new(RichText::new(label).color(DIM)));
        if button(ui, "‹", false) { *i = (*i + count - 1) % count; }
        ui.add_sized([169.0, 28.0], egui::Label::new(RichText::new(value).size(16.0).color(TEXT)));
        if button(ui, "›", false) { *i = (*i + 1) % count; }
    });
}

fn weekly() -> Puzzle {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400);
    Puzzle::weekly(days)
}

fn puzzles(ui: &mut egui::Ui, sim: &mut Sim, state: &mut Arcade) {
    let mut p = match state.tab {
        0 => weekly(),
        1 => {
            cycle(ui, "Puzzle", &format!("{} of 8", state.index+1), Puzzle::SET.len(), &mut state.index);
            Puzzle::SET[state.index]
        }
        _ => state.custom.unwrap_or_else(weekly),
    };
    let bal = &sim.bal;
    // Route finding and the balance clone belong on selection changes, never the render loop.
    if state.preview.as_ref().and_then(|g| g.puzzle) != Some(p) {
        state.preview = p.build(bal, &sim.maps).ok();
    }
    let Some(preview) = &state.preview else {
        small(ui, "This scenario needs the original map and balance data.", GOLD);
        return;
    };
    let wave = preview.wave_info(p.wave - 1);
    if state.tab == 2 {
        cycle(ui, "Maze", &preview.map.name, 8, &mut p.map);
        let mut w = p.wave as usize - 1;
        cycle(ui, "Wave", &format!("{} · {}", p.wave, wave.name), 20, &mut w);
        p.wave = w as u32 + 1;
        ui.horizontal(|ui| {
            ui.add_sized([82.0, 28.0], egui::Label::new(RichText::new("Budget").color(DIM)));
            if button(ui, "−10", false) { p.gold = p.gold.saturating_sub(10); }
            ui.add_sized([132.0, 28.0], egui::Label::new(format!("{} gold", p.gold)));
            if button(ui, "+10", false) { p.gold = (p.gold + 10).min(1000); }
        });
        cycle(ui, "Quality", &bal.tier_names[p.tier], bal.max_tier()+1, &mut p.tier);
        small(ui, "Select a gem below to change it. The hand plays left to right.", DIM);
    } else {
        if state.tab == 0 { small(ui, "Weekly puzzle   ·   Changes Monday at 00:00 UTC", INFO); }
        ui.label(RichText::new(format!("{}   ·   Wave {}   ·   {}", preview.map.name, p.wave, wave.name)).family(heading()).size(22.0).color(TEXT));
        small(ui, format!("{} enemies   ·   {:.0} HP   ·   {} gold   ·   {} gems", wave.count, wave.hp, p.gold, bal.tier_names[p.tier]), GOLD);
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 116.0), egui::Sense::hover());
        ui::minimap(ui.painter(), &preview.map, &preview.route, r, sim.time, false);
    }
    ui.horizontal(|ui| {
        for gem in &mut p.gems {
            let def = &bal.gems[*gem];
            let label = RichText::new(&def.name).size(15.0).color(ui::lerp32(ui::c32(preview.color(facet_core::game::Kind::Gem(*gem))), Color32::WHITE, 0.35));
            if state.tab == 2 {
                if ui.add(egui::Button::new(label).min_size(Vec2::new(91.0, 30.0))).nav_clicked() { *gem = (*gem + 1) % bal.gems.len(); }
            } else { ui.add_sized([91.0, 26.0], egui::Label::new(label)); }
        }
    });
    if state.tab == 2 {
        if state.custom.is_some_and(|old| old != p) { state.message.clear(); }
        state.custom = Some(p);
    }
    small(ui, "Stop every enemy. Keep one gem or forge. Kills give no gold.", TEXT);
    if let Some(best) = sim.save.puzzles.get(&p.code()) {
        small(ui, format!("Solved  ·  Best finish with {best} gold left"), GOOD);
    } else if state.tab == 2 { small(ui, "Playtest before sharing. A valid layout can still be impossible.", GOLD); }
    ui.horizontal(|ui| {
        if main_button(ui, if state.tab == 2 { "Playtest" } else { "Play puzzle" }, &mut state.fresh) {
            if let Err(msg) = sim.puzzle(p) { state.message = msg.into(); }
        }
        if state.tab != 2 && button(ui, "Edit copy", false) { state.custom = Some(p); state.tab = 2; }
        if button(ui, "Copy puzzle", false) {
            match p.build(&sim.bal, &sim.maps) {
                Ok(_) => { ui.ctx().copy_text(p.code()); state.message = format!("Copied {}", p.code()); }
                Err(msg) => state.message = msg.into(),
            }
        }
    });
}

fn replays(ui: &mut egui::Ui, sim: &mut Sim, state: &mut Arcade) {
    let count = sim.best.len() + usize::from(state.imported.is_some());
    if count == 0 {
        small(ui, "Finish a built-in run to record your first ghost, or import a friend’s replay below.", TEXT);
        return;
    }
    state.best = state.best.min(count-1);
    cycle(ui, "Replay", &format!("{} of {count}", state.best+1), count, &mut state.best);
    let (label, replay) = if let Some((key, r)) = sim.best.iter().nth(state.best) {
        (key.as_str(), r)
    } else { ("Shared replay", state.imported.as_ref().unwrap()) };
    ui.label(RichText::new(label).size(19.0).color(GOLD));
    let Ok((seed, Some(rules))) = challenge::parse(&replay.challenge, &sim.bal, &sim.maps) else {
        small(ui, "Incompatible replay.", GOLD);
        return;
    };
    let Some(last) = replay.splits.last() else { small(ui, "Incomplete replay.", GOLD); return };
    let mode = if rules.lineup.is_empty() { "Solo" } else { rules.contest.name() };
    small(ui, format!("{} · {} · {mode} · Seed {seed}", sim.maps[rules.map].name, sim.bal.difficulties[rules.diff].name), TEXT);
    small(ui, score(last, rules.contest == Contest::Race), GOOD);
    small(ui, format!("{} recorded decisions   ·   {}", replay.tape.0.len(), replay.challenge), DIM);
    ui.add_space(12.0);
    let mut play = None;
    ui.horizontal(|ui| {
        if main_button(ui, "Watch", &mut state.fresh) { play = Some(false); }
        if button(ui, "Challenge ghost", false) { play = Some(true); }
        if button(ui, "Copy replay", false) {
            ui.ctx().copy_text(encode(replay));
            state.message = "Replay copied. Share the entire R1 text.".into();
        }
    });
    small(ui, "Watch the recorded board, or play the same seed and compare after each wave.", TEXT);
    if let Some(race) = play && let Err(msg) = sim.replay(replay.clone(), race) { state.message = msg.into(); }
}

pub fn show(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) {
    nav::group(ctx, Group::Modal);
    let state = &mut st.arcade;
    let mut back = false;
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "arcade_bg".into()))
        .rect_filled(ctx.content_rect(), CornerRadius::ZERO, Color32::from_black_alpha(155));
    egui::Area::new("arcade".into()).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
        egui::Frame::new().inner_margin(Margin::same(19)).fill(Color32::from_rgb(17, 15, 12))
            .stroke(Stroke::new(1.5, GOLD)).corner_radius(CornerRadius::same(6)).show(ui, |ui| {
            ui.set_width(540.0);
            ui.horizontal(|ui| {
                let title = match state.section() { Section::Puzzles => "Puzzles", Section::Editor => "Puzzle Editor", Section::Replays => "Replays" };
                ui.label(RichText::new(title).family(heading()).size(25.0).color(GOLD));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Back", false) { back = true; *clicked = true; }
                });
            });
            if state.section() == Section::Puzzles {
                ui.horizontal(|ui| {
                    for (i, label) in [(0, "This Week's"), (1, "All Puzzles"), (TRIALS, "Maze Trials")] {
                        if button(ui, label, state.tab == i) { state.tab = i; state.fresh = false; state.message.clear(); *clicked = true; }
                    }
                });
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 211.0).max(125.0)).show(ui, |ui| {
                nav::scroll(ui);
                if state.tab == 3 { replays(ui, sim, state); } else if state.tab == TRIALS { crate::trials::page(ui, sim, &mut state.fresh, clicked); } else { puzzles(ui, sim, state); }
            });
            ui.separator();
            if state.tab != TRIALS { ui.horizontal(|ui| {
                let hint = if state.section() == Section::Replays { "Paste a friend's replay (starts with R1)" } else { "Paste a puzzle code (starts with P1)" };
                ui.add(egui::TextEdit::singleline(&mut state.text).hint_text(hint).char_limit(LIMIT+1).desired_width(393.0));
                if button(ui, "Import", false) {
                    let result = if state.text.trim().starts_with("P1-") {
                        Puzzle::parse(&state.text, &sim.bal, &sim.maps).map(|p| { state.custom = Some(p); state.tab = 2; })
                    } else {
                        decode(&state.text).and_then(|r| {
                            sim.replay_setup(&r)?;
                            state.imported = Some(r);
                            state.best = sim.best.len();
                            state.tab = 3;
                            Ok(())
                        })
                    };
                    state.message = match result {
                        Ok(()) => { state.text.clear(); "Loaded. Choose an action above.".into() }
                        Err(e) => e.into(),
                    };
                }
            }); }
            if !state.message.is_empty() { small(ui, &state.message, INFO); }
        });
    });
    if back { st.back(); }
    if sim.screen == Screen::Playing { st.reset_run(); *clicked = true; }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use facet_core::{data::{Balance, MapDef}, game::{Phase, Tape}, save::Save};

    /// A title screen with the built-in maps and an empty save.
    pub fn fixture() -> Sim {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        let game = Game::with_options(bal.clone(), maps[0].clone(), 0, 10, vec![], Some(9427));
        Sim {
            game, bal, maps, scene: Default::default(), best: Library::new(), screen: Screen::Title,
            save: Save::default(), data_err: None, map: 0, mode: crate::Mode::Solo, pending: false, acc: 0.0,
            think: 0.0, ended: 0.0, time: 0.0, debug: true, daily: None, editor: None,
            test_map: None, rivals: Vec::new(), watch: None, quit: false, resume_prompt: false,
            saved: Some(crate::run::Summary { title: "Suspended".into(), detail: String::new() }),
        }
    }

    #[test]
    fn share_watch_and_retry_leave_the_suspended_run_alone() {
        let mut sim = fixture();
        sim.game.tape = Some(Tape::default());
        while !matches!(sim.game.phase, Phase::Victory | Phase::GameOver) {
            if !facet_core::bot::act(&mut sim.game) { sim.game.step(); }
            sim.game.events.clear();
        }
        let code = challenge::code(&sim.game, &[]).unwrap();
        let original = recording(&sim.game, &code).unwrap();
        let text = encode(&original);
        assert!(decode(&text.replace("R1-", "R2-")).is_err());
        assert!(decode(&text[..text.len()-1]).is_err());
        assert!(decode(&"x".repeat(LIMIT+1)).is_err());
        let imported = decode(&text).unwrap();
        assert!(sim.replay(imported.clone(), true).is_err());
        sim.replay(imported, false).unwrap();
        while !matches!(sim.game.phase, Phase::Victory | Phase::GameOver) {
            crate::advance_play(&mut sim.game, &mut [], &mut sim.acc, 1.0/30.0, 8, false);
            sim.game.events.clear();
        }
        assert_eq!(sim.game.history, original.splits);
        assert!(!sim.game.playback.as_ref().unwrap().failed);
        sim.restart(false);
        assert!(sim.game.playback.is_some() && sim.game.history.is_empty());
        assert!(!crate::run::resumable(&sim.game));
        sim.puzzle(Puzzle::SET[5]).unwrap();
        let route = sim.game.route.clone();
        let cell = (0..sim.game.grid.len()).map(|i| sim.game.cell_of(i)).find(|&c| sim.game.can_place(c).is_ok()).unwrap();
        sim.game.place(cell);
        assert!(!crate::run::resumable(&sim.game));
        sim.restart(false);
        assert_eq!(sim.game.route, route);
        assert!(sim.game.placed.is_empty());
        assert_eq!(sim.saved.unwrap().title, "Suspended");
        assert!(sim.save.records.is_empty());
    }

    #[test]
    fn race_and_showdown_pick_different_bests() {
        let s = Split { wave: 10, lives: 20, powers: 0, tick: 6000, race: 6000, combat: 5000,
            damage: 2200, spent: Some(40) };
        let mut a = Replay { challenge: String::new(), tape: Tape::default(), splits: vec![s] };
        let mut b = a.clone();
        b.splits[0].lives = 19;
        b.splits[0].race = 5900;
        assert!(a.better_than(&b, Contest::Showdown));
        assert!(b.better_than(&a, Contest::Race));
        a.splits[0].lives = 0;
        assert!(!a.better_than(&b, Contest::Showdown));
        b.splits[0].lives = 0;
        a.splits[0].combat += 1;
        assert!(a.better_than(&b, Contest::LastStanding));
    }
}
