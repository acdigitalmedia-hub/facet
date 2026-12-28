//! Facet in 3D. The game rules live in `facet-core`; this crate draws them with Bevy and
//! puts an egui interface on top.

// No console window behind the game on Windows (debug builds keep it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ailments;
mod arcade;
mod expedition;
mod atmosphere;
mod bestiary;
mod challenge;
mod audio;
mod creatures;
mod desk;
mod editor;
mod env;
mod menus;
mod dressing;
mod effects;
mod gems;
mod mesh;
mod moments;
mod paint;
mod shots;
mod solid;
mod surroundings;
mod towers;
mod trials;
mod water;
mod nav;
mod forecast;
mod rivals;
mod glyph;
mod pad;
mod plan;
mod portraits;
mod run;
mod terrain;
mod title;
mod theme;
mod ui;
mod update;
mod view;

use bevy::camera::Viewport;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::anti_alias::smaa::Smaa;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::window::PresentMode;
use bevy::post_process::bloom::Bloom;
use bevy::audio::AddAudioSource as _;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::CameraOutputMode;
use bevy::render::render_resource::BlendState;
use bevy_egui::{EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Event, Game, Mutator, Occ, Phase, STEP};
use facet_core::game::Contest;
use facet_core::race::{self, Rival};
use facet_core::save::{Save, Setup};
use facet_core::{bot, rng, trophy};

use audio::Audio;
use ui::UiState;
use view::{Board, Gfx, SceneState};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The title's pages (`title.rs`), with the bot playing the selected map behind them.
    Title,
    Playing,
    /// The map editor (drawn entirely by the interface).
    Editor,
}

/// The kinds of run with a setup page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Solo,
    /// Against bots on the same map and gems.
    Versus,
    /// The seven bosses, one after another.
    Rush,
}

/// The running game plus its scene bookkeeping.
#[derive(Resource)]
pub struct Sim {
    pub game: Game,
    pub best: arcade::Library,
    pub scene: SceneState,
    pub screen: Screen,
    pub bal: Balance,
    pub maps: Vec<MapDef>,
    pub save: Save,
    pub data_err: Option<String>,
    /// Selected map (title) or the map being played.
    pub map: usize,
    /// Which setup page is open (or was last).
    pub mode: Mode,
    /// Set to rebuild the scene for the current game.
    pending: bool,
    /// Fractional simulation ticks carried to the next frame.
    acc: f64,
    think: f32,
    ended: f32,
    pub time: f32,
    /// Set while playing the daily challenge.
    pub daily: Option<Daily>,
    /// Map editor state (kept while playtesting).
    pub editor: Option<editor::Editor>,
    /// Set while playtesting an editor map: quitting returns to the editor and no records are kept.
    pub test_map: Option<MapDef>,
    /// Started with debug environment variables: never write records.
    pub debug: bool,
    /// A saved run waiting on the title screen.
    pub saved: Option<run::Summary>,
    /// Ask about the saved run (once, at startup).
    pub resume_prompt: bool,
    /// Race mode: computer rivals on their own boards (empty when not racing).
    pub rivals: Vec<Rival>,
    /// Race: the rival whose board the 3D view shows instead of the player's (index into
    /// `rivals`). The HUD and side panel stay the player's.
    pub watch: Option<usize>,
    /// Quit the game at the end of this frame.
    pub quit: bool,
}

impl Sim {
    fn seed() {
        rng::srand(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    }

    /// A bot game on the selected map, shown behind the title screen.
    fn demo(&mut self) {
        Self::seed();
        self.game = Game::new(self.bal.clone(), self.maps[self.map].clone(), 0);
        self.acc = 0.0;
        self.think = 0.6;
        self.ended = 0.0;
        self.pending = true;
    }

    /// The game on screen: the watched rival's, else the player's. `None` for the moment a
    /// watched rival is thinking (its board is unchanged meanwhile).
    pub fn shown(&self) -> Option<&Game> {
        match self.watch {
            Some(k) => self.rivals.get(k).and_then(|r| r.game()),
            None => Some(&self.game),
        }
    }

    /// The watched rival, if any.
    pub fn watched(&self) -> Option<&Rival> {
        self.watch.and_then(|k| self.rivals.get(k))
    }

    /// Race: steps the view through the rivals' boards and back to the player's
    /// (`dir` 1 = next, -1 = previous).
    pub fn cycle_watch(&mut self, dir: i32) {
        let n = self.rivals.len() as i32;
        if n == 0 {
            self.watch = None;
            return;
        }
        // Positions 0..n are rivals, n is the player's own board.
        let at = self.watch.map_or(n, |k| k as i32);
        let next = (at + dir).rem_euclid(n + 1);
        self.watch = (next < n).then_some(next as usize);
    }

    /// Picks a map on the setup page, which remembers it.
    pub fn select_map(&mut self, m: usize) {
        self.setup_mut().map = self.maps[m].name.clone();
        if m != self.map {
            self.map = m;
            self.demo();
        }
    }

    /// Opens the map editor on the selected map.
    pub fn open_editor(&mut self) {
        if self.editor.is_none() {
            self.editor = Some(editor::Editor::from_map(&self.maps[self.map], true));
        }
        self.screen = Screen::Editor;
    }

    /// Plays an editor map without saving it.
    pub fn start_test(&mut self, m: MapDef) {
        Self::seed();
        self.game = Game::new(self.bal.clone(), m.clone(), 0);
        self.test_map = Some(m);
        self.rivals.clear();
        self.daily = None;
        self.screen = Screen::Playing;
        self.acc = 0.0;
        self.pending = true;
    }

    pub fn to_title(&mut self) {
        if self.test_map.take().is_some() {
            self.screen = Screen::Editor;
            return;
        }
        // Reload data so edits to the JSON files apply to the next game.
        let (bal, e1) = Balance::load();
        let (maps, e2) = MapDef::load_all();
        self.data_err = e1.or(e2);
        self.bal = bal;
        self.maps = maps;
        self.map = self.map.min(self.maps.len() - 1);
        self.screen = Screen::Title;
        self.rivals.clear();
        self.demo();
    }

    /// The remembered choices of the open mode.
    pub fn setup(&self) -> &Setup {
        match self.mode {
            Mode::Solo => &self.save.settings.solo,
            Mode::Versus => &self.save.settings.versus,
            Mode::Rush => &self.save.settings.rush,
        }
    }

    pub fn setup_mut(&mut self) -> &mut Setup {
        match self.mode {
            Mode::Solo => &mut self.save.settings.solo,
            Mode::Versus => &mut self.save.settings.versus,
            Mode::Rush => &mut self.save.settings.rush,
        }
    }

    /// Opens a mode with what was chosen there last time.
    pub fn open_setup(&mut self, mode: Mode) {
        self.mode = mode;
        let s = self.setup_mut();
        match mode {
            Mode::Solo => s.rivals.clear(),
            Mode::Rush => (s.length, s.rivals) = (facet_core::data::RUSH, Vec::new()),
            Mode::Versus if race::parse_lineup(&s.rivals).is_empty() => s.rivals = Setup::versus().rivals,
            Mode::Versus => {}
        }
        // A custom map may be gone by now.
        let at = self.maps.iter().position(|m| m.name == self.setup().map).unwrap_or(0);
        // Debug: FACET3D_MAP picks the map here too.
        self.select_map(if std::env::var_os("FACET3D_MAP").is_some() { self.map } else { at });
    }

    /// Fills in the mode a challenge code is for, and opens it.
    pub fn apply_rules(&mut self, r: challenge::Rules) {
        self.mode = if self.bal.rush(r.length).is_some() { Mode::Rush } else if r.lineup.is_empty() { Mode::Solo } else { Mode::Versus };
        *self.setup_mut() = Setup {
            map: String::new(),
            diff: r.diff,
            length: r.length,
            draft: r.draft,
            mutators: r.mutators,
            rivals: r.lineup.iter().map(|k| k.name().into()).collect(),
            contest: r.contest,
        };
        self.select_map(r.map);
    }

    /// The open setup's run length (falls back to the default if the balance no longer offers it).
    pub fn run_length(&self) -> u32 {
        // Last One Standing is endless: no length to pick, so the default (20, where the
        // enemy curve eases).
        if self.last_standing_picked() {
            return self.bal.wave_count();
        }
        if self.mode == Mode::Rush && self.bal.allows_length(facet_core::data::RUSH) {
            return facet_core::data::RUSH;
        }
        let l = self.setup().length;
        if self.bal.waves.lengths.contains(&l) { l } else { self.bal.wave_count() }
    }

    /// The open setup is for Last One Standing.
    pub fn last_standing_picked(&self) -> bool {
        self.mode == Mode::Versus && self.setup().contest == Contest::LastStanding
    }

    /// A new run on the selected map with the open setup.
    pub fn start_new(&mut self, seed: Option<u64>) {
        let s = self.setup();
        let rules = challenge::Rules {
            map: self.map,
            diff: s.diff.min(self.bal.difficulties.len() - 1),
            length: self.run_length(),
            draft: s.draft,
            mutators: s.mutators.clone(),
            lineup: race::parse_lineup(&s.rivals),
            contest: s.contest,
        };
        self.start(rules, seed);
    }

    /// A new player's first game: the first map with nothing extra.
    pub fn first_run(&mut self) {
        let length = self.bal.wave_count();
        self.start(challenge::Rules { map: 0, diff: 0, length, draft: false, mutators: Vec::new(), lineup: Vec::new(), contest: Contest::Showdown }, None);
    }

    /// The race rivals' skills in the run in progress.
    pub fn lineup(&self) -> Vec<bot::Skill> {
        self.rivals.iter().map(|r| r.skill).collect()
    }

    pub fn start(&mut self, rules: challenge::Rules, seed: Option<u64>) {
        let challenge::Rules { map, diff, length, draft, mutators, lineup, contest } = rules;
        self.discard_saved_run();
        Self::seed();
        self.test_map = None;
        self.map = map;
        // A race shares one gem seed between everyone.
        let seed = seed.unwrap_or_else(|| rng::gen_range(10_000_000u64, 100_000_000));
        self.game = Game::with_options(self.bal.clone(), self.maps[map].clone(), diff, length, mutators, Some(seed));
        self.game.draft = draft;
        self.game.set_contest(if lineup.is_empty() { Contest::Showdown } else { contest });
        self.rivals = race::field(&self.game, &lineup, seed);
        if !self.game.map.custom { self.game.tape = Some(facet_core::game::Tape::default()); }
        self.daily = None;
        self.screen = Screen::Playing;
        self.acc = 0.0;
        self.pending = true;
    }

    /// Today's daily challenge.
    pub fn start_daily(&mut self) {
        self.discard_saved_run();
        Self::seed();
        self.test_map = None;
        let d = Daily::today(&self.maps, self.bal.difficulties.len());
        self.map = d.map;
        let length = self.bal.wave_count();
        self.game = Game::with_options(self.bal.clone(), self.maps[d.map].clone(), d.diff, length, d.mutators.clone(), Some(d.seed));
        self.daily = Some(d);
        self.rivals.clear();
        self.screen = Screen::Playing;
        self.acc = 0.0;
        self.pending = true;
    }

    /// Restart whatever kind of run is in progress.
    pub fn restart(&mut self, replay: bool) {
        if let Some(t) = self.game.trial.clone() {
            self.trial(t);
        } else if let Some(p) = self.game.puzzle {
            let _ = self.puzzle(p);
        } else if let Some(player) = &self.game.playback {
            let _ = self.replay(player.replay.clone(), false);
        } else if let Some(m) = self.test_map.clone() {
            self.start_test(m);
        } else if self.daily.is_some() {
            self.start_daily();
        } else {
            let (lineup, g) = (self.lineup(), &self.game);
            let rules = challenge::Rules { map: self.map, diff: g.diff, length: g.length, draft: g.draft,
                mutators: g.mutators.clone(), lineup, contest: g.contest };
            let ghost = if replay { g.ghost.clone() } else { Vec::new() };
            self.start(rules, if replay { g.run_seed } else { None });
            self.game.ghost = ghost;
        }
    }

    /// Saves the run in progress (see `run`). Not for editor playtests or finished games.
    pub fn save_run(&mut self, won: bool) {
        if !run::enabled(self.debug) || self.screen != Screen::Playing || self.test_map.is_some() || !run::resumable(&self.game) {
            return;
        }
        let rivals: Vec<_> = self.rivals.iter().map(Rival::save).collect();
        match run::store(env!("CARGO_PKG_VERSION"), &self.run_key(), won, &self.daily, &self.game, &rivals) {
            Ok(summary) => self.saved = Some(summary),
            Err(e) => eprintln!("saving run: {e}"),
        }
    }

    /// Drops the saved run, counting it in the records as an unfinished run.
    pub fn discard_saved_run(&mut self) {
        if !run::enabled(self.debug) {
            return;
        }
        if let Some(s) = run::load()
            && !self.debug
            && (s.game.waves_cleared() > 0 || s.game.phase == Phase::Wave)
        {
            self.save.record_end(&s.key, s.game.waves_cleared(), s.won);
        }
        run::delete();
        self.saved = None;
    }

    /// Removes the saved run without recording anything (the run ended normally).
    pub fn forget_saved_run(&mut self) {
        if run::enabled(self.debug) && self.saved.is_some() {
            run::delete();
            self.saved = None;
        }
    }

    /// Continues the saved run.
    pub fn resume_saved(&mut self, st: &mut UiState) -> Result<(), String> {
        let s = run::load().ok_or("the saved run couldn't be read")?;
        // A run saved by a newer build may hold things this one doesn't know.
        if let (Some(saved), Some(mine)) = (update::parse_version(&s.version), update::parse_version(env!("CARGO_PKG_VERSION")))
            && saved > mine
        {
            return Err(format!("the saved run is from a newer version ({})", s.version));
        }
        let mut game = s.game;
        game.rebind(self.bal.clone())?;
        if game.expedition.is_some() && (!s.rivals.is_empty() || s.daily.is_some() || self.maps.len() < 8
            || self.maps[..8].iter().any(|m| m.custom)) {
            return Err("Expedition requires the original maps and a solo board".into());
        }
        let rivals = s.rivals.into_iter().map(|r| Rival::load(r, self.bal.clone())).collect::<Result<Vec<_>, _>>()?;
        self.rivals = rivals;
        self.test_map = None;
        if let Some(i) = self.maps.iter().position(|m| m.name == game.map.name) {
            self.map = i;
        }
        self.game = game;
        self.daily = s.daily;
        self.screen = Screen::Playing;
        self.acc = 0.0;
        self.pending = true;
        self.resume_prompt = false;
        st.reset_run();
        // A saved run that already meets settle was settled before it was saved, so it must not count again.
        st.race_checked = race::settle(&self.game, &self.rivals).is_some();
        st.run_won = s.won;
        st.autosaved = Some(self.game.wave);
        Ok(())
    }

    /// The records key for the run in progress.
    pub fn run_key(&self) -> String {
        if self.game.expedition.is_some() { return facet_core::game::expedition::RECORD.into(); }
        match &self.daily {
            Some(d) => d.key(),
            None => {
                let g = &self.game;
                ui::contest_key(ui::record_key_with(&g.map.name, &g.bal.difficulties[g.diff].name, ui::length_tag(&g.bal, g.length), &g.mutators), g.contest == Contest::LastStanding, g.draft)
            }
        }
    }
}

/// The daily challenge: the same map, difficulty, mutators and gem rolls for everyone on a date.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Daily {
    pub date: String,
    pub seed: u64,
    pub map: usize,
    pub diff: usize,
    pub mutators: Vec<Mutator>,
}

impl Daily {
    pub fn today(all_maps: &[MapDef], diffs: usize) -> Daily {
        // Only the built-in maps, so the daily is the same for everyone.
        let pool: Vec<usize> = (0..all_maps.len()).filter(|&i| !all_maps[i].custom).collect();
        let pool = if pool.is_empty() { (0..all_maps.len()).collect() } else { pool };
        let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
        // The desert and the cave join with the new year, so that no day's challenge changes under way.
        const TEN_MAPS: u64 = 20_819;
        let pool = if days < TEN_MAPS && pool.len() > 8 { pool[..8].to_vec() } else { pool };
        let mix = |k: u64| {
            let mut x = days.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            x ^= x >> 31;
            x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x ^ (x >> 29)
        };
        let map = pool[(mix(1) % pool.len() as u64) as usize];
        let diff = 1.min(diffs - 1);
        // (Only the first six, so that a new mutator doesn't change any day's challenge.)
        let all = &Mutator::ALL[..6];
        let a = (mix(2) % all.len() as u64) as usize;
        let mut b = (mix(3) % (all.len() as u64 - 1)) as usize;
        if b >= a {
            b += 1;
        }
        Daily { date: civil_date(days as i64), seed: days, map, diff, mutators: vec![all[a.min(b)], all[a.max(b)]] }
    }

    pub fn key(&self) -> String {
        format!("Daily {}", self.date)
    }
}

/// Days since 1970-01-01 to "YYYY-MM-DD" (UTC).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today's date, YYYY-MM-DD (UTC).
pub fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
    civil_date(days as i64)
}

/// Finds the `assets` folder: `FACET_ASSETS` if set, beside the executable (Windows zip),
/// in `../share/facet` (AppImage / Linux install), or in the project when run from the build
/// directory.
fn asset_dir() -> String {
    let mut candidates = Vec::new();
    if let Some(p) = std::env::var_os("FACET_ASSETS") {
        candidates.push(std::path::PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("assets"));
        candidates.push(dir.join("../share/facet/assets"));
        candidates.push(dir.join("../../assets"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets"));
    }
    candidates
        .into_iter()
        .find(|p| p.join("music").is_dir())
        .and_then(|p| p.canonicalize().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "assets".into())
}

/// Debug: hide the interface (`FACET3D_NOUI=1`).
pub fn no_ui() -> bool {
    static NO_UI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NO_UI.get_or_init(|| std::env::var("FACET3D_NOUI").is_ok())
}

/// The starting window size: `FACET3D_SIZE=1280x800` (debug), else 1600x920.
/// Running under gamescope (Steam Deck gaming mode, or a Steam Big Picture session)?
fn gamescope() -> bool {
    std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.eq_ignore_ascii_case("gamescope"))
}

/// Debug: `FACET3D_DECK=1` imitates the Steam Deck in a desktop window: 1280x800 at one pixel
/// per point (as under gamescope), windowed, with the handheld layout.
pub fn deck_sim() -> bool {
    static DECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DECK.get_or_init(|| std::env::var_os("FACET3D_DECK").is_some())
}

/// On a Steam Deck (or another gamescope session, or `FACET3D_DECK`): the handheld layout's
/// "Auto" choice.
pub fn on_handheld() -> bool {
    gamescope() || deck_sim() || std::env::var("SteamDeck").is_ok_and(|v| v == "1")
}

fn window_size() -> (u32, u32) {
    if deck_sim() && std::env::var_os("FACET3D_SIZE").is_none() {
        return (1280, 800);
    }
    std::env::var("FACET3D_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1600, 920))
}

/// Prints the window's size and scale factor whenever they change (for diagnosing scaling).
fn log_window(windows: Query<&Window, With<PrimaryWindow>>, mut last: Local<Option<(u32, u32, f32)>>) {
    let Ok(w) = windows.single() else { return };
    let now = (w.physical_width(), w.physical_height(), w.scale_factor());
    if *last != Some(now) {
        *last = Some(now);
        eprintln!("window: {}x{} pixels, scale factor {} (override {:?})", now.0, now.1, now.2, w.resolution.scale_factor_override());
    }
}

/// Debug: `FACET3D_SHOT=out.png` saves a screenshot of the game window after a few seconds
/// (`FACET3D_SHOT_AT` seconds, default 6), then quits.
fn debug_shot(mut commands: Commands, time: Res<Time>, mut state: Local<u8>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Ok(path) = std::env::var("FACET3D_SHOT") else { return };
    let at = std::env::var("FACET3D_SHOT_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let t = time.elapsed_secs();
    if *state == 0 && t > at {
        *state = 1;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    } else if *state == 1 && t > at + 2.0 {
        exit.write(AppExit::Success);
    }
}

/// Debug: `FACET3D_FRAMES=1` times frames without vsync for six seconds, prints the typical
/// one and the slowest 1%, and quits.
fn frame_times(time: Res<Time<Real>>, mut all: Local<Vec<f32>>, mut win: Query<&mut Window, With<PrimaryWindow>>, mut exit: MessageWriter<AppExit>) {
    if std::env::var_os("FACET3D_FRAMES").is_none() {
        return;
    }
    if let Ok(mut w) = win.single_mut() && w.present_mode != PresentMode::Immediate {
        w.present_mode = PresentMode::Immediate;
    }
    let t = time.elapsed_secs();
    if t > 4.0 {
        all.push(time.delta_secs() * 1000.0);
    }
    if t > 10.0 {
        all.sort_by(f32::total_cmp);
        let at = |p: f32| all[((all.len() - 1) as f32 * p) as usize];
        println!("frames {}: typical {:.2} ms, slowest 1% {:.2} ms", all.len(), at(0.5), at(0.99));
        exit.write(AppExit::Success);
    }
}

/// Debug: `FACET3D_BOT=s` lets the bot play on in front of you (with `FACET3D_PLAY`), one decision
/// every s seconds, for recording how a run looks and sounds.
fn autoplay(mut sim: ResMut<Sim>, mut next: Local<f32>) {
    let Some(every) = std::env::var("FACET3D_BOT").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let now = sim.time;
    if sim.screen == Screen::Playing && now > next.max(2.0) && matches!(sim.game.phase, Phase::Build | Phase::Choose) {
        *next = now + every;
        bot::act_as(&mut sim.game, bot::Skill::Proficient, 0);
    }
}

/// Debug: `FACET3D_LINEUP=1` builds every special tower on the board (with `FACET3D_PLAY`), at
/// levels 1 to 5 in turn; `FACET3D_LINEUP=2` builds two of each, the second with 300 kills.
fn lineup(mut sim: ResMut<Sim>, mut done: Local<bool>) {
    use facet_core::game::{Kind, Occ, Tower};
    let Some(mut sets) = std::env::var("FACET3D_LINEUP").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    if sets == 26 && *done {
        // Enemies tough enough for a fight to listen to.
        for c in sim.game.creeps.iter_mut().filter(|c| c.max_hp < 500.0) {
            (c.hp, c.max_hp) = (c.hp * 10.0, c.max_hp * 10.0);
        }
    }
    if sim.screen == Screen::Playing && (sets == 31 || *done && sets >= 40) {
        // Enemies that last, to see a strong tower's shots; for timing they also stand
        // still among the towers, so that all of those go on firing at any speed.
        let g = &mut sim.game;
        for k in 0..g.creeps.len() {
            if g.creeps[k].max_hp > 1e6 {
                continue;
            }
            (g.creeps[k].hp, g.creeps[k].max_hp) = (1e9, 1e9);
            if sets == 31 {
                let n = g.creeps[k].id as i32 * 7;
                let cell = (g.map.w / 2 - 9 + n % 19, g.map.h / 2 - 7 + n / 19 * 3 % 13);
                g.creeps[k].pos = g.center(g.idx(cell));
                g.creeps[k].speed = 0.001;
            }
        }
    }
    if *done || sim.screen != Screen::Playing || sim.time < 1.0 {
        return;
    }
    *done = true;
    let g = &mut sim.game;
    if sets == 9 {
        // Every gem at every quality, in a block.
        for (q, n) in (0..5).flat_map(|q| (0..6).map(move |n| (q, n))) {
            let i = g.idx((g.map.w / 2 - 6 + n as i32 * 2, g.map.h / 2 - 5 + q as i32 * 2));
            g.grid[i] = Occ::Tower(Tower::new(Kind::Gem(n), q, false));
        }
        let bal = g.bal.clone();
        let _ = g.rebind(bal);
        g.rev += 1;
        return;
    }
    if sets >= 10 {
        // One gem at its five qualities, side by side; from 20, beside the first
        // stretch of road (26: Rubies and Sapphires); from 30, thirty of them along the whole road,
        // with two sets of the special towers; from 40, five of one special tower by the first
        // stretch.
        let row = g.map.h / 2 + 2;
        let mut cells: Vec<(i32, i32)> = (0..5).map(|q| (g.map.w / 2 - 4 + q * 2, row)).collect();
        if sets >= 20 {
            let near = |c: &(i32, i32)| g.route.iter().take(if (30..40).contains(&sets) { 999 } else if sets == 26 { 48 } else { 16 }).skip(3).map(|r| (r.0 - c.0).abs().max((r.1 - c.1).abs())).min();
            cells = (1..g.map.h - 1).flat_map(|y| (1..g.map.w - 1).map(move |x| (x, y))).filter(|c| near(c) == Some(1) && !g.route.contains(c) && !g.map.is_wall(c.0, c.1) && (c.0 + c.1 * 2) % 5 == 0).take(if (30..40).contains(&sets) { 30 } else if sets == 26 { 10 } else { 5 }).collect();
        }
        for (q, c) in cells.into_iter().enumerate() {
            eprintln!("lineup: quality {q} at {c:?}");
            let i = g.idx(c);
            g.grid[i] = Occ::Tower(Tower::new(if sets >= 40 { Kind::Special((sets - 40) % g.bal.specials.len()) } else { Kind::Gem(if sets >= 30 { q % 6 } else if sets == 26 { q % 2 } else { sets % 10 }) }, if sets == 26 { q / 2 } else { q % 5 }, false));
        }
        if !(30..40).contains(&sets) {
            let bal = g.bal.clone();
            let _ = g.rebind(bal);
            g.rev += 1;
            return;
        }
        sets = 2;
    }
    let n = g.bal.specials.len();
    let (w, h) = (g.map.w, g.map.h);
    // Every other cell of every other row, clear of the road, from the middle outwards.
    let mut free: Vec<(i32, i32)> = (1..h / 2).flat_map(|y| (1..w / 2).map(move |x| (x * 2, y * 2))).filter(|c| !g.route.contains(c) && !g.map.is_wall(c.0, c.1) && matches!(g.grid[g.idx(*c)], Occ::Empty)).collect();
    free.sort_by_key(|c| ((c.1 - h / 2).abs() / 2, (c.0 - w / 2).abs(), c.1, c.0));
    for (k, c) in free.into_iter().take(n * sets).enumerate() {
        let i = g.idx(c);
        let mut tower = Tower::new(Kind::Special(k % n), k % 5, false);
        tower.kills = if k >= n { 300 } else { 0 };
        g.grid[i] = Occ::Tower(tower);
        eprintln!("lineup: {} at {c:?}", g.bal.specials[k % n].name);
    }
    // A wave under way has listed its towers already: have it list them again.
    let bal = g.bal.clone();
    if let Err(e) = g.rebind(bal) {
        eprintln!("lineup: {e}");
    }
    g.rev += 1;
}

/// Debug: `FACET3D_GALLERY=1` lines every enemy model up facing the camera (with
/// `FACET3D_PLAY`), for checking their size and orientation. `FACET3D_GALLERY=n` starts at
/// kind n.
fn gallery(mut commands: Commands, sim: Res<Sim>, models: Res<creatures::Models>, mut done: Local<bool>, mut rig: ResMut<CamRig>) {
    let Some(from) = std::env::var("FACET3D_GALLERY").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    if *done || sim.screen != Screen::Playing || sim.time < 1.0 {
        return;
    }
    *done = true;
    let kinds = &sim.bal.waves.kinds;
    let (cx, cz) = (sim.game.map.w as f32 / 2.0, sim.game.map.h as f32 / 2.0);
    let per_row = 8;
    for (n, k) in kinds.iter().enumerate().skip(from).take(per_row * 2) {
        let j = n - from;
        let (col, row) = ((j % per_row) as f32, (j / per_row) as f32);
        let x = cx + (col - (per_row as f32 - 1.0) / 2.0) * 2.2;
        let z = cz + row * 3.0;
        let y = sim.scene.ground(x, z) + if k.air { 1.5 } else { 0.0 };
        let turn = Quat::from_rotation_y(if std::env::var("FACET3D_FACING").is_ok() { std::f32::consts::PI } else { 0.0 });
        let root = commands.spawn((Transform::from_xyz(x, y, z).with_rotation(turn), Visibility::default(), view::Board)).id();
        creatures::spawn(&mut commands, &models, root, (&k.look, k.elite), k.size * 3.3, k.air, 1.0, creatures::State { own: n as u32, ..default() });
        eprintln!("gallery {n}: {} at ({x:.1}, {z:.1})", k.name);
    }
    rig.focus = Vec3::new(cx, 0.0, cz + 1.5);
    rig.yaw = 0.0;
    rig.pitch = 25f32.to_radians();
    rig.dist = 17.0;
    rig.target = None;
}

/// Debug: `FACET3D_STATES=n` shows enemy n (with `FACET3D_PLAY`, `FACET3D_WAVE` and
/// `FACET3D_INTO`) in every state side by side: plain, slowed, poisoned, shredded, all three,
/// struck / shielded, shield failing, hidden, revealed, warded, sprinting / healing, rallying.
/// `FACET3D_FACING=1` turns them away.
fn states(mut sim: ResMut<Sim>, mut rig: ResMut<CamRig>, time: Res<Time>, mut done: Local<bool>) {
    let Some(kind) = std::env::var("FACET3D_STATES").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    let back = std::env::var("FACET3D_FACING").is_ok();
    let g = &mut sim.game;
    let Some(first) = g.creeps.first().cloned() else { return };
    let (cx, cz) = (g.map.w as f32 / 2.0, g.map.h as f32 / 2.0);
    let air = g.bal.waves.kinds[kind].air;
    g.creeps = (0..14)
        .map(|n| {
            let mut c = first.clone();
            (c.id, c.kind, c.air, c.hp, c.max_hp) = (900 + n as u64, kind, air, 1e9, 1e9);
            (c.pos.x, c.pos.y) = (cx + ((n % 6) as f32 - 2.5) * 2.4, cz + (n / 6) as f32 * 3.2 - 3.0);
            (c.dir.x, c.dir.y) = (0.0, if back { -1.0 } else { 1.0 });
            (c.speed, c.sprint, c.heal, c.rally, c.shield, c.max_shield) = (1e-4, 0.0, 0.0, 0.0, 0.0, 0.0);
            (c.slow, c.slow_t, c.poison_t, c.poison_dps, c.shred, c.shred_t, c.flash) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            (c.invisible, c.immune, c.revealed) = (false, false, 0.0);
            let all = n == 4;
            if n == 1 || all { (c.slow, c.slow_t) = (0.4, 9.0) }
            if n == 2 || all { (c.poison_dps, c.poison_t) = (1.0, 9.0) }
            if n == 3 || all { (c.shred, c.shred_t) = (2.0, 9.0) }
            match n {
                5 => c.flash = 0.08,
                6 => (c.shield, c.max_shield) = (10.0, 10.0),
                7 => (c.shield, c.max_shield) = (2.5, 10.0),
                8 => c.invisible = true,
                9 => (c.invisible, c.revealed) = (true, 9.0),
                10 => c.immune = true,
                11 => (c.sprint, c.age) = (2.0, 3.9),
                12 => c.heal = 0.03,
                13 => c.rally = 0.2,
                _ => {}
            }
            c
        })
        .collect();
    if !*done && time.elapsed_secs() > 1.0 && std::env::var("FACET3D_CAM").is_err() {
        *done = true;
        (rig.focus, rig.yaw, rig.pitch, rig.dist, rig.target) = (Vec3::new(cx, 0.0, cz), 0.0, 38f32.to_radians(), 15.0, None);
    }
}

/// Debug: `FACET3D_SHOTS=1` holds every tower's shot in place on the board (with
/// `FACET3D_PLAY`), and beside it its hit at three moments, then its lightning or burning ground.
fn shot_gallery(sim: Res<Sim>, time: Res<Time>, mut fx: ResMut<effects::Effects>, mut last: Local<f32>) {
    if sim.screen != Screen::Playing || !std::env::var("FACET3D_SHOTS").is_ok_and(|v| v != "0") {
        return;
    }
    let (g, t) = (&sim.game, time.elapsed_secs());
    let lighter = sim.save.settings.reduced_fx || sim.save.settings.quality == facet_core::save::Quality::Low;
    for (n, d) in g.bal.gems.iter().chain(&g.bal.specials).enumerate() {
        let color = facet_core::color::Color::from_rgba(d.color[0], d.color[1], d.color[2], 255);
        let style = shots::Style::of(Some(d), color);
        let (col, row) = ((n / 8) as f32, (n % 8) as f32);
        let spot = |x: f32| {
            let (x, z) = (g.map.w as f32 / 2.0 - 11.0 + col * 8.0 + x, g.map.h as f32 / 2.0 - 7.0 + row * 1.9);
            Vec3::new(x, sim.scene.ground(x, z), z)
        };
        fx.shot(&style, spot(0.0) + Vec3::Y * 0.6, Vec3::X, 0.15, 9.0, t, lighter);
        for k in 0..3 {
            // Each a third of the way behind the one before.
            let turn = |t: f32| (t / 0.45 + k as f32 / 3.0).floor();
            if turn(t) != turn(*last) {
                let at = spot(1.6 + k as f32 * 1.3);
                fx.hit(&style, at + Vec3::Y * 0.5, at, Vec3::X, 0.3, lighter);
                if d.splash > 0.0 {
                    fx.splash(&style, at, d.splash * 0.45, lighter);
                }
            }
        }
        let (a, b) = (spot(5.0), spot(6.6));
        if d.chain > 0.0 {
            fx.bolt(a + Vec3::Y * 0.5, b + Vec3::Y * 0.5, color, (t / 0.15).fract(), n as i32, lighter);
        }
        if d.burn > 0.0 {
            fx.burning(b, facet_core::game::BURN_RADIUS, 1.0, facet_core::game::BURN_DURATION, color, t, lighter);
        }
    }
    *last = t;
}

/// Debug: `FACET3D_MOMENTS=1` (with `FACET3D_PLAY`) plays the big moments every two seconds: on
/// each tower in turn being kept, combined or forged, and in the middle of the board a kill, a
/// boss kill, Starfall, a puff of magic and dust. Enemies get the Frost, Light and Skyhook
/// looks; `2` plays only those.
fn moment_gallery(mut sim: ResMut<Sim>, time: Res<Time>, mut last: Local<f32>) {
    let t = time.elapsed_secs();
    let due = (t / 2.0).floor() != (*last / 2.0).floor();
    *last = t;
    if !due || sim.screen != Screen::Playing || !std::env::var("FACET3D_MOMENTS").is_ok_and(|v| v != "0") {
        return;
    }
    use facet_core::game::{Kind, Power};
    let g = &mut sim.game;
    let mut events = vec![];
    // A third of the towers each time: this many at once is more than any game has.
    let round = (t / 2.0) as usize;
    let powers = std::env::var("FACET3D_MOMENTS").is_ok_and(|v| v == "2");
    for (n, i) in (0..g.grid.len()).filter(|&i| g.tower(i).is_some()).enumerate() {
        let Some(t) = g.tower(i).filter(|_| !powers && n % 3 == round % 3) else { continue };
        let (pos, color) = (g.center(i), g.color(t.kind));
        events.push(match t.kind {
            Kind::Special(_) => Event::Forge { pos, color },
            Kind::Gem(_) if n % 2 == 0 => Event::Keep { pos, color },
            Kind::Gem(_) => Event::Combine { pos, color },
        });
    }
    let color = facet_core::color::Color::new(0.35, 0.75, 0.4, 1.0);
    let spot = |x: f32| facet_core::game::GVec2::new(g.map.w as f32 / 2.0 + x, g.map.h as f32 / 2.0 + 1.5);
    if std::env::var("FACET3D_LINEUP").is_err() {
        events.extend([
            Event::Death { pos: spot(-7.5), color, boss: false, kind: 0 },
            Event::Death { pos: spot(-4.0), color, boss: true, kind: 6 },
            Event::Power { power: Power::Starfall, pos: Some(spot(1.5)) },
            Event::Puff { pos: spot(6.0), color: Power::Light.color() },
            Event::RockRemoved { pos: spot(8.5) },
        ]);
    }
    for c in &mut g.creeps {
        match c.id % 3 {
            0 => c.power_slow_t = 1.0,
            1 => c.hooked = 1.0,
            _ => c.invisible = true,
        }
    }
    events.extend([Power::Frost, Power::Light, Power::Skyhook].map(|power| Event::Power { power, pos: None }));
    g.events.extend(events);
}

/// Orbit camera state.
#[derive(Resource, Default)]
pub struct CamRig {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// How far the right mouse button has dragged since it was pressed.
    right_drag: f32,
    /// A preset view being eased towards: (focus, yaw, pitch, dist).
    pub target: Option<(Vec3, f32, f32, f32)>,
    /// Which preset was chosen last (false: angled, true: top-down).
    pub top: bool,
    /// Width over height of the board view while playing (left of the side panel), for
    /// framing the presets. 0 until the first frame.
    pub aspect: f32,
    /// The player has moved the camera since the last preset view: a change of window or
    /// panel size then leaves it alone instead of reframing the board.
    pub manual: bool,
}

impl CamRig {
    pub fn set(&mut self, v: (Vec3, f32, f32, f32)) {
        (self.focus, self.yaw, self.pitch, self.dist) = v;
    }
}

/// The preset camera views: an angled overview, or straight down. Both frame the board as
/// tightly as the view allows (`aspect`: the board view's width over height), centred on screen.
pub fn view_preset(w: f32, h: f32, top: bool, aspect: f32) -> (Vec3, f32, f32, f32) {
    let aspect = if aspect > 0.1 { aspect } else { 16.0 / 9.0 };
    let pitch = if top { 1.53 } else { 58f32.to_radians() };
    let (focus, dist) = fit_board(w, h, pitch, aspect);
    (focus, 0.0, pitch, dist)
}

/// Finds a focus and distance at which the board's corners (and a little height for towers)
/// fill the view with a small margin. Bevy's default 45° vertical field of view.
fn fit_board(w: f32, h: f32, pitch: f32, aspect: f32) -> (Vec3, f32) {
    let tan = (std::f32::consts::FRAC_PI_4 / 2.0).tan();
    let dir = Vec3::new(0.0, pitch.sin(), pitch.cos());
    let pts: Vec<Vec3> = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
        .iter()
        .flat_map(|&(x, z)| [Vec3::new(x, 0.0, z), Vec3::new(x, 1.2, z)])
        .collect();
    // Screen extents (normalized device coordinates) of the board from a camera setup.
    let extents = |focus: Vec3, dist: f32| {
        let eye = focus + dir * dist;
        let f = (focus - eye).normalize();
        let r = f.cross(Vec3::Y).normalize();
        let u = r.cross(f);
        let (mut x, mut lo, mut hi) = (0f32, f32::MAX, f32::MIN);
        for p in &pts {
            let d = *p - eye;
            let z = d.dot(f).max(0.01);
            x = x.max((d.dot(r) / (z * tan * aspect)).abs());
            let y = d.dot(u) / (z * tan);
            lo = lo.min(y);
            hi = hi.max(y);
        }
        (x, lo, hi)
    };
    const MARGIN: f32 = 0.9;
    let mut focus = Vec3::new(w / 2.0, 0.0, h / 2.0);
    let mut dist = w.max(h) * 1.2;
    for _ in 0..60 {
        let (x, lo, hi) = extents(focus, dist);
        let need = x.max((hi - lo) / 2.0);
        dist *= (need / MARGIN).powf(0.8);
        // Positive mid: the board sits high on screen; move the focus away from the camera.
        let mid = (hi + lo) / 2.0;
        focus.z -= mid * dist * tan * 0.8 / pitch.sin().max(0.2);
    }
    (focus, dist)
}

fn main() {
    pad::add_mappings();
    let (bal, e1) = Balance::load();
    let (maps, e2) = MapDef::load_all();
    let data_err = e1.or(e2);
    if let Some(e) = &data_err {
        eprintln!("data: {e}");
    }
    let mut save = Save::load();
    if save.settings.ui_auto.is_none() {
        save.settings.ui_auto = Some((save.settings.ui_scale - 1.0).abs() < 0.01);
    }
    let map = std::env::var("FACET3D_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0usize).min(maps.len() - 1);
    let game = Game::new(bal.clone(), maps[map].clone(), 0);
    let mut sim = Sim {
        game,
        scene: SceneState::default(),
        best: arcade::library(),
        screen: Screen::Title,
        bal,
        maps,
        save,
        data_err,
        map,
        mode: Mode::Solo,
        pending: true,
        acc: 0.0,
        think: 0.6,
        ended: 0.0,
        time: 0.0,
        debug: std::env::vars().any(|(k, _)| k.starts_with("FACET3D_")),
        daily: None,
        editor: None,
        test_map: None,
        rivals: Vec::new(),
        watch: None,
        saved: None,
        resume_prompt: false,
        quit: false,
    };
    // Achievements the records already prove (wins from before achievements existed).
    trophy::meet_from_records(&mut sim.save, &sim.bal);
    {
        let names: Vec<&str> = sim.maps.iter().filter(|m| !m.custom).map(|m| m.name.as_str()).collect();
        if !trophy::check_records(&mut sim.save, &sim.bal, &names, &today()).is_empty() && !sim.debug {
            sim.save.store();
        }
    }
    // A run left unfinished last time: offer to continue it.
    if run::enabled(sim.debug)
        && let Some(s) = run::load()
    {
        sim.saved = Some(run::summary(&s.game, &s.daily, &s.rivals));
        sim.resume_prompt = true;
    }
    // Debug runs leave the player's file alone, whatever they change.
    if sim.debug && !run::enabled(sim.debug) {
        sim.save.live = false;
    }
    sim.demo();
    // Steam sets SteamDeck=1 on the Deck: start fullscreen there.
    if std::env::var("SteamDeck").is_ok_and(|v| v == "1") && !deck_sim() {
        sim.save.settings.fullscreen = true;
    }
    update::clean_up();
    // Look for a new release (not on screenshot runs unless testing it, or with FACET3D_NOUPDATE).
    let shot = std::env::var_os("FACET3D_SHOT").is_some() && std::env::var_os("FACET3D_FAKE_VERSION").is_none();
    if sim.save.settings.check_updates && !shot && std::env::var_os("FACET3D_NOUPDATE").is_none() {
        update::start_check();
    }
    if let Some(k) = std::env::var("FACET3D_UISCALE").ok().and_then(|v| v.parse().ok()) {
        sim.save.settings.ui_scale = k;
        sim.save.settings.ui_auto = Some(false);
    }
    match std::env::var("FACET3D_QUALITY").as_deref() {
        Ok("low") => sim.save.settings.quality = facet_core::save::Quality::Low,
        Ok("medium") => sim.save.settings.quality = facet_core::save::Quality::Medium,
        Ok("high") => sim.save.settings.quality = facet_core::save::Quality::High,
        _ => {}
    }
    let (map_w, map_h) = (sim.maps[map].w, sim.maps[map].h);
    if std::env::var("FACET3D_EDITOR").is_ok() {
        sim.open_editor();
    }
    // Debug: FACET3D_TRIAL=n plays that Maze Trial (0: today's), FACET3D_TRIAL_FILL=1 with a maze.
    if let Some(n) = std::env::var("FACET3D_TRIAL").ok().and_then(|v| v.parse::<usize>().ok()) {
        use facet_core::game::trial::{SET, Trial};
        let t = n.checked_sub(1).and_then(|k| SET.get(k)).map_or_else(|| Trial::daily(trials::day()), |s| Trial::new(s.0));
        let rocks = std::env::var_os("FACET3D_TRIAL_FILL").map(|_| t.solve().1);
        sim.trial(t);
        if let Some(r) = rocks { sim.game.trial_fill(&r); }
    }
    // Debug: FACET3D_MAZES=n opens the page of longest mazes, with a bot's maze on the first n maps.
    if let Some(n) = std::env::var("FACET3D_MAZES").ok().and_then(|v| v.parse::<usize>().ok()) {
        for m in sim.maps.iter().take(n) {
            sim.save.note_maze(&plan::bot_board(&sim.bal, m, 9), &today());
        }
    }
    // Debug: FACET3D_PLAY=difficulty skips the title; FACET3D_WAVE=n fast-forwards there with the bot.
    if let Some(d) = std::env::var("FACET3D_PLAY").ok().and_then(|v| v.parse().ok()) {
        let length = std::env::var("FACET3D_LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(sim.bal.wave_count());
        // FACET3D_RACE=expert,mazer races those rivals; FACET3D_MODE=last (Last One Standing)
        // or race (on the clock), else a Showdown.
        let lineup = std::env::var("FACET3D_RACE").map(|v| race::parse_lineup(&v.split(',').map(String::from).collect::<Vec<_>>())).unwrap_or_default();
        let contest = match std::env::var("FACET3D_MODE").as_deref() {
            Ok("last") => Contest::LastStanding,
            Ok("race") => Contest::Race,
            _ => Contest::Showdown,
        };
        let draft = std::env::var_os("FACET3D_DRAFT").is_some();
        let seed = std::env::var("FACET3D_SEED").ok().and_then(|s| s.parse().ok());
        // FACET3D_MUT=highstakes,horde turns those mutators on.
        let named = std::env::var("FACET3D_MUT").unwrap_or_default().to_lowercase();
        let mutators = Mutator::ALL.into_iter().filter(|m| named.split(',').any(|n| n == m.name().replace(' ', "").to_lowercase())).collect();
        sim.start(challenge::Rules { map, diff: d, length, draft, mutators, lineup, contest }, seed);
        if let Some(p) = std::env::var("FACET3D_PUZZLE").ok().and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| facet_core::game::Puzzle::SET.get(i).copied()) {
            let _ = sim.puzzle(p);
        }
        sim.game.pinned = std::env::var("FACET3D_PIN").ok().and_then(|s| s.parse::<usize>().ok()).filter(|&r| r < sim.bal.recipes.len());
        if let Some(n) = std::env::var("FACET3D_WAVE").ok().and_then(|v| v.parse::<u32>().ok()) {
            let Sim { game: g, rivals, .. } = &mut sim;
            // FACET3D_SKILL=expert: which bot plays the fast-forward (proficient by default).
            let skill = std::env::var("FACET3D_SKILL").ok().and_then(|v| bot::Skill::parse(&v)).unwrap_or(bot::Skill::Proficient);
            let mut into = 0;
            while !matches!(g.phase, Phase::GameOver | Phase::Victory) && !(g.wave + 1 >= n && g.phase == Phase::Wave && into > 300) {
                if g.wave + 1 >= n && g.phase == Phase::Wave {
                    into += 1;
                }
                if g.wave + 1 >= n && g.phase == Phase::Build && std::env::var("FACET3D_INTO").is_err() {
                    break;
                }
                if !bot::act_as(g, skill, 0) {
                    g.step();
                    for r in rivals.iter_mut() {
                        r.tick(g.wave, g.phase == Phase::Wave, false, false);
                        r.game_now();
                    }
                }
                g.events.clear();
            }
            let g = &mut sim.game;
            // FACET3D_PLACE=n: the bot also places n of this round's gems (5 = choosing).
            // FACET3D_PLAN=1: this map's plan is a maze a bot built.
            if std::env::var_os("FACET3D_PLAN").is_some() {
                sim.save.plans.insert(g.map.name.clone(), plan::maze(&plan::bot_board(&g.bal, &g.map, 14)));
            }
            if let Some(n) = std::env::var("FACET3D_PLACE").ok().and_then(|v| v.parse::<usize>().ok()) {
                for _ in 0..n {
                    if g.phase == Phase::Build {
                        bot::act(g);
                    }
                }
                g.events.clear();
                g.selected = g.placed.get(1).copied();
            }
            // FACET3D_SELECT=special|gem: select the strongest built tower of that kind instead.
            if let Ok(kind) = std::env::var("FACET3D_SELECT") {
                let special = kind == "special";
                let best = (0..(g.map.w * g.map.h) as usize)
                    .filter_map(|i| g.tower(i).map(|t| (i, t)))
                    .filter(|(_, t)| !t.fresh && matches!(t.kind, facet_core::game::Kind::Special(_)) == special)
                    .max_by(|a, b| a.1.damage_dealt.total_cmp(&b.1.damage_dealt));
                if let Some((i, _)) = best {
                    g.selected = Some(i);
                }
            }
        }
    }

    if let Ok(stop) = std::env::var("FACET3D_EXPEDITION") && stop != "intro" {
        expedition::preview(&mut sim, &stop);
    }
    // Preview the first local replay using the same launch paths as the library.
    let ghost = std::env::var_os("FACET3D_GHOST").is_some();
    if (ghost || std::env::var_os("FACET3D_WATCH").is_some()) && !run::enabled(sim.debug)
        && let Some(replay) = sim.best.values().next().cloned()
    {
        if let Err(e) = sim.replay(replay, ghost) { eprintln!("Replay preview: {e}"); }
    }

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Facet".into(),
                        // Wayland app id / X11 class: matches facet.desktop so the launcher icon shows.
                        name: Some("facet".into()),
                        resolution: {
                            let r: bevy::window::WindowResolution = window_size().into();
                            // Gamescope (Steam Deck gaming mode) reports the Deck's small, dense
                            // screen, which would scale everything up about 2.25×. The game has its
                            // own UI scale setting, so draw at one pixel per point there.
                            if gamescope() || deck_sim() { r.with_scale_factor_override(1.0) } else { r }
                        },
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { file_path: asset_dir(), ..default() }),
        )
        .add_plugins((EguiPlugin::default(), gems::GemPlugin, creatures::CreaturePlugin))
        .init_resource::<effects::Effects>()
        .add_audio_source::<audio::Music>()
        .add_audio_source::<desk::Desk>()
        .insert_resource(sim)
        // Animated creature bones must follow their moving roots every frame.
        .insert_resource(bevy::transform::StaticTransformOptimizations::Disabled)
        .insert_resource(ClearColor(Color::BLACK))
        .init_resource::<CamRig>()
        .insert_resource({
            let mut p = pad::Pad::default();
            if std::env::var("FACET3D_PAD").is_ok() {
                pad::force_active();
                p.cursor = Some((map_w / 2, map_h / 2));
            }
            p
        })
        .init_resource::<atmosphere::WeatherBounds>()
        .init_resource::<water::Lake>()
        .insert_resource({
            let mut st = UiState::default();
            st.book = std::env::var("FACET3D_BOOK").is_ok();
            // (FACET3D_PLAN=2 also opens the planner.)
            st.plan.open = std::env::var("FACET3D_PLAN").is_ok_and(|v| v == "2");
            st.page = match std::env::var("FACET3D_PAGE").as_deref() {
                Ok("pause") => Some(menus::Page::Pause),
                Ok("settings") => Some(menus::Page::Settings),
                Ok("help") => Some(menus::Page::Help),
                _ => None,
            };
            st.report_tab = std::env::var("FACET3D_REPORT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            if std::env::var("FACET3D_TOP").is_ok() {
                st.cam_request = Some(true);
            }
            st
        })
        .add_systems(Startup, (setup, effects::setup))
        .add_systems(
            Update,
            (keys, pad::gamepad, apply_settings, rebuild, drive, events, (moment_gallery, gems::reskin, sync_scene).chain(), (view::animate, moments::rise, towers::animate).chain(), view::glints, (creatures::corpses, creatures::edges, creatures::dress).chain(), atmosphere::update, atmosphere::light_shift, water::ripple, (camera, view::clear_view, shot_gallery, effects::draw).chain(), viewport, hover, view::path_dots, draw_overlays, surroundings::listen, audio::flush).chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui::interface)
        .add_systems(Update, (gallery, lineup, states, portraits::take).after(rebuild).before(sync_scene))
        .add_systems(Update, autoplay.after(drive).before(events))
        .add_systems(PostUpdate, portraits::hold.before(bevy::transform::TransformSystems::Propagate).before(bevy::camera::CameraUpdateSystems))
        .add_systems(Last, (debug_shot, frame_times, pad::pad_log, log_window, quit_request, save_on_exit).chain())
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut gizmo_store: ResMut<GizmoConfigStore>,
    mut egui_settings: ResMut<EguiGlobalSettings>,
    mut stones: ResMut<Assets<gems::GemMaterial>>,
    mut hides: ResMut<Assets<creatures::HideMaterial>>,
    sim: Res<Sim>,
) {
    // The interface gets its own full-window camera; the 3D camera's viewport shrinks to
    // leave room for the side panel.
    egui_settings.auto_create_primary_context = false;
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
    commands.insert_resource(Gfx::new(&sim.bal, &mut meshes, &mut mats, &mut images, &mut stones));
    let looks = sim.bal.waves.kinds.iter().map(|k| (k.look.as_str(), k.elite, k.boss));
    commands.insert_resource(creatures::Models::load(&asset_dir(), looks, &server, &mut graphs, &mut meshes, &mut hides));
    commands.insert_resource(Audio::load(&asset_dir(), sim.save.music, sim.save.sfx));
    let (def, _) = gizmo_store.config_mut::<DefaultGizmoConfigGroup>();
    def.line.width = 2.5;

    commands.spawn((
        Camera3d::default(),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        DistanceFog { color: Color::BLACK, falloff: FogFalloff::Linear { start: 40.0, end: 110.0 }, ..default() },
        Transform::from_xyz(15.0, 30.0, 40.0).looking_at(Vec3::new(15.0, 0.0, 15.0), Vec3::Y),
    ));
}

/// Keyboard shortcuts (the egui panel handles its own buttons).
fn keys(input: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>, mut st: ResMut<UiState>) {
    if st.journey.is_some() || sim.game.in_camp() {
        if input.just_pressed(KeyCode::Escape) {
            if st.journey.is_some() { st.back(); }
            else { ui::handle_request(&mut sim, &mut st, menus::Request::Quit); }
        }
        return;
    }
    if st.arcade.open || st.seed_open || st.options_open {
        if input.just_pressed(KeyCode::Escape) {
            st.back();
        }
        return;
    }
    if sim.screen == Screen::Editor || st.typing {
        return;
    }
    if input.just_pressed(KeyCode::KeyM) && st.page != Some(menus::Page::Settings) {
        sim.save.music = !sim.save.music;
        sim.save.store();
    }
    if input.just_pressed(KeyCode::KeyN) && st.page != Some(menus::Page::Settings) {
        sim.save.sfx = !sim.save.sfx;
        sim.save.store();
    }
    if input.just_pressed(KeyCode::F11) {
        sim.save.settings.fullscreen = !sim.save.settings.fullscreen;
        sim.save.store();
    }
    let esc = input.just_pressed(KeyCode::Escape);
    if sim.screen != Screen::Playing {
        // (The question about a saved run answers Escape itself.)
        if esc && !sim.resume_prompt {
            st.back();
        }
        return;
    }
    if trials::on(&sim) && !esc {
        if st.page.is_some() {
            return;
        }
        if input.just_pressed(KeyCode::KeyC) {
            st.trial.clear_or_undo(&mut sim.game);
        }
        st.trial_keys = (input.just_pressed(KeyCode::KeyB), input.just_pressed(KeyCode::KeyH));
        let dir = input.just_pressed(KeyCode::BracketRight) as i32 - input.just_pressed(KeyCode::BracketLeft) as i32;
        if dir != 0 {
            trials::step(&mut sim, dir);
        }
        return;
    }
    // Escape backs out of whatever is open, innermost first; otherwise opens the menu.
    if esc && st.plan.open && st.page.is_none() && !st.book {
        st.plan.open = false;
        return;
    }
    if esc {
        if st.confirm_rock.is_some() {
            st.confirm_rock = None;
        } else if st.forge_menu.is_some() {
            st.forge_menu = None;
        } else if st.powers_menu {
            st.powers_menu = false;
        } else if st.page.is_none() && !st.book && sim.watch.is_some() {
            // Watching a rival: back to your own board.
            sim.watch = None;
        } else if st.book {
            st.book = false;
        } else if let Some(p) = st.page {
            st.page = if p == menus::Page::Pause { None } else { Some(menus::Page::Pause) };
        } else if sim.game.selected.is_some() {
            sim.game.selected = None;
        } else {
            st.page = Some(menus::Page::Pause);
        }
        return;
    }
    if st.forge_menu.is_some() || st.powers_menu {
        return;
    }
    if let Some(rock) = st.confirm_rock {
        if input.just_pressed(KeyCode::Enter) || input.just_pressed(KeyCode::NumpadEnter) || input.just_pressed(KeyCode::KeyX) {
            sim.game.remove_rock(rock);
            st.confirm_rock = None;
        }
        return;
    }
    if st.page.is_some() {
        return;
    }
    for (key, (sp, _)) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit9, KeyCode::Digit0].into_iter().zip(SPEEDS) {
        if input.just_pressed(key) {
            st.speed = sp;
        }
    }
    if input.just_pressed(KeyCode::Space) || input.just_pressed(KeyCode::KeyP) {
        st.paused = !st.paused;
    }
    if input.just_pressed(KeyCode::KeyB) {
        st.book = !st.book;
    }
    if input.just_pressed(KeyCode::KeyO) && !sim.rivals.is_empty() {
        let back = input.pressed(KeyCode::ShiftLeft) || input.pressed(KeyCode::ShiftRight);
        sim.cycle_watch(if back { -1 } else { 1 });
    }
    // While watching a rival, your own board's controls rest (you can't see it).
    if sim.watch.is_some() {
        return;
    }
    if input.just_pressed(KeyCode::KeyJ) && plan::allowed(&sim) {
        st.plan.open = !st.plan.open;
    }
    if st.plan.open {
        return;
    }
    let g = &mut sim.game;
    if input.just_pressed(KeyCode::KeyU) {
        g.buy_luck();
    }
    // 5–8: emergency powers (during a wave).
    for (key, p) in [KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8].into_iter().zip(facet_core::game::Power::ALL) {
        if input.just_pressed(key) {
            g.use_power(p);
        }
    }
    // F: forge the selected tower's ready recipe; otherwise select a gem that has one, so a
    // second press forges it there.
    // With more than one recipe ready for the selected tower, F asks which.
    if input.just_pressed(KeyCode::KeyF)
        && let Some((r, at)) = g.ready_forge()
    {
        if g.selected == Some(at) {
            let forges = crate::ui::forge_options(g, at).iter().filter(|o| matches!(o, crate::ui::ForgeOpt::Forge(_))).count();
            if forges > 1 {
                st.forge_menu = Some((at, ui::ForgeMenu::Forges));
            } else {
                g.forge(r, at);
            }
        } else {
            g.selected = Some(at);
        }
    }
    // Tab / Shift+Tab: next / previous tower (this round's new gems while choosing).
    if input.just_pressed(KeyCode::Tab) {
        let back = input.pressed(KeyCode::ShiftLeft) || input.pressed(KeyCode::ShiftRight);
        let dir = if back { -1 } else { 1 };
        if !st.book && !g.cycle_draft(dir) {
            g.cycle_selection(dir);
        }
    }
    if let Some(sel) = g.selected {
        if input.just_pressed(KeyCode::KeyT)
            && let Some(t) = g.tower(sel)
        {
            let next = t.target.next();
            g.set_target(sel, next);
        }
        if input.just_pressed(KeyCode::KeyX) && g.is_rock(sel) {
            st.confirm_rock = Some(sel);
        }
        if input.just_pressed(KeyCode::KeyL) {
            // Shift+L recuts a gem one quality down; L refines it or levels up a special.
            if input.pressed(KeyCode::ShiftLeft) || input.pressed(KeyCode::ShiftRight) {
                g.recut(sel);
            } else {
                g.upgrade(sel);
            }
        }
    }
    if g.phase == Phase::Choose {
        if input.just_pressed(KeyCode::KeyK) {
            g.keep(false);
        }
        if input.just_pressed(KeyCode::KeyC) {
            g.keep(true);
        }
        if input.just_pressed(KeyCode::KeyG) && let Some(i) = g.selected {
            g.gamble(i);
        }
    }
    if g.phase == Phase::Victory && input.just_pressed(KeyCode::KeyE) {
        ui::handle_request(&mut sim, &mut st, menus::Request::Endless);
    } else if matches!(g.phase, Phase::GameOver | Phase::Victory) && input.just_pressed(KeyCode::KeyR) {
        ui::handle_request(&mut sim, &mut st, menus::Request::Quit);
    }
}

/// Applies saved settings: volumes, fullscreen and graphics quality.
fn apply_settings(
    mut commands: Commands,
    sim: Res<Sim>,
    mut audio: ResMut<Audio>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    cams: Query<Entity, With<Camera3d>>,
    mut lights: Query<&mut DirectionalLight>,
    mut plants: Query<&mut Visibility, With<dressing::Plants>>,
    mut applied: Local<Option<(facet_core::save::Quality, bool)>>,
) {
    use bevy::window::{MonitorSelection, WindowMode};
    use facet_core::save::Quality;
    let s = &sim.save.settings;
    audio.music_on = sim.save.music;
    audio.sfx_on = sim.save.sfx;
    audio.music_gain = s.music_volume;
    audio.classic = s.classic_music;
    audio.sfx_gain = s.sfx_volume;
    audio.world_gain = s.surroundings_volume;
    if let Ok(mut w) = windows.single_mut() {
        // Under gamescope the window always fills the screen, so take its real size.
        let want = if (s.fullscreen || gamescope()) && !deck_sim() { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
        if w.mode != want {
            w.mode = want;
        }
    }
    let shadows = s.quality != Quality::Low;
    for mut l in &mut lights {
        if l.shadow_maps_enabled != shadows {
            l.shadow_maps_enabled = shadows;
        }
    }
    let look = (s.quality, ui::handheld(s));
    if *applied != Some(look) {
        *applied = Some(look);
        let (msaa, smaa) = smoothing(look.0, look.1);
        for cam in &cams {
            let mut e = commands.entity(cam);
            if s.quality == Quality::Low { e.remove::<Bloom>() } else { e.insert(Bloom::NATURAL) };
            e.insert(msaa);
            if smaa { e.insert(Smaa::default()) } else { e.remove::<Smaa>() };
        }
        for mut v in &mut plants {
            *v = if s.quality == Quality::Low { Visibility::Hidden } else { Visibility::Inherited };
        }
    }
}

/// How edges are smoothed: multisampling, and whether a pass over the finished picture does it
/// instead. On High the pass is cheaper on a big screen; a handheld keeps what it had.
fn smoothing(q: facet_core::save::Quality, handheld: bool) -> (Msaa, bool) {
    match (q, handheld) {
        (facet_core::save::Quality::High, false) => (Msaa::Off, true),
        (facet_core::save::Quality::High, true) => (Msaa::Sample4, false),
        _ => (Msaa::Off, false),
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mut sim: ResMut<Sim>,
    mut gfx: ResMut<Gfx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut rig: ResMut<CamRig>,
    mut images: ResMut<Assets<Image>>,
    board: Query<Entity, (With<Board>, Without<ChildOf>)>,
    mut fog: Query<(Entity, &mut DistanceFog)>,
    mut fx: ResMut<effects::Effects>,
) {
    if !sim.pending {
        return;
    }
    sim.pending = false;
    fx.clear();
    // A new board starts on the player's own (debug: FACET3D_PEEK=k watches rival k).
    sim.watch = std::env::var("FACET3D_PEEK").ok().and_then(|v| v.parse().ok()).filter(|&k: &usize| k < sim.rivals.len());
    for e in &board {
        commands.entity(e).despawn();
    }
    view::build_map(&mut commands, &mut sim, &mut gfx, &mut meshes, &mut mats, &mut images, &mut ambient, &mut clear, &mut rig);
    if sim.screen == Screen::Title {
        rig.dist *= 1.15;
        rig.pitch = 40f32.to_radians();
    }
    let th = theme::theme(&sim.game.map.theme);
    let (mw, mh) = (sim.game.map.w as f32, sim.game.map.h as f32);
    commands.insert_resource(atmosphere::SunBase::new(&th, Vec3::new(mw / 2.0, 0.0, mh / 2.0)));
    commands.insert_resource(atmosphere::WeatherBounds(Vec4::new(-4.0, -4.0, mw + 4.0, mh + 4.0)));
    atmosphere::spawn(&mut commands, &sim.game.map.theme, mw, mh, sim.save.settings.quality, &mut gfx, &mut mats);
    let sky = images.add(env::sky_cubemap(&th));
    for (cam, mut f) in &mut fog {
        f.color = clear.0;
        commands.entity(cam).insert(GeneratedEnvironmentMapLight { environment_map: sky.clone(), intensity: 900.0, ..default() });
    }
}

// Keys 5–8 are reserved for emergency powers.
const SPEEDS: [(u32, char); 6] = [(1, '1'), (2, '2'), (4, '3'), (8, '4'), (16, '9'), (32, '0')];
const MAX_SPEED: u32 = SPEEDS[SPEEDS.len() - 1].0;

/// Fast-forward schedules more fixed steps, never larger steps or a separate race clock.
/// Bound long stalls (including suspend) to a quarter second of real time.
fn advance_play(g: &mut Game, rivals: &mut [Rival], acc: &mut f64, delta: f64, requested: u32, slow: bool) {
    let speed = if race_building(g, !rivals.is_empty()) || slow { 1 } else { requested };
    *acc += delta.min(0.25) * facet_core::game::TICKS_PER_SECOND as f64 * speed as f64;
    while *acc >= 1.0 {
        *acc -= 1.0;
        let fighting = g.phase == Phase::Wave;
        g.step();
        let endless = g.endless || g.contest == Contest::LastStanding;
        let free = g.phase == Phase::GameOver || (g.phase == Phase::Victory && !endless);
        for r in &mut *rivals {
            r.tick(g.wave, g.phase == Phase::Wave, free, endless);
        }
        // Stop everyone on the clearing tick. The next build starts when it is displayed.
        if fighting && g.phase != Phase::Wave {
            *acc = 0.0;
            break;
        }
    }
}

fn drive(time: Res<Time>, mut sim: ResMut<Sim>, mut st: ResMut<UiState>) {
    let real = time.delta_secs().min(0.1);
    sim.time = time.elapsed_secs();
    st.tick(real);
    if sim.watch.is_some_and(|k| k >= sim.rivals.len()) || sim.screen != Screen::Playing {
        sim.watch = None;
    }
    let watch = sim.watch;
    for (k, r) in sim.rivals.iter_mut().enumerate() {
        r.watched = watch == Some(k);
    }
    match sim.screen {
        Screen::Playing => {
            // The player's run is over: play the rest of the race out at full speed (a few
            // milliseconds a frame) so the standings fill in.
            let g = &sim.game;
            // Last One Standing goes on past the last wave for everyone.
            let last = g.contest == Contest::LastStanding;
            if !sim.rivals.is_empty() && (g.phase == Phase::GameOver || (g.phase == Phase::Victory && !g.endless && !last)) {
                let t0 = std::time::Instant::now();
                // A watched rival plays on at the normal speed below, to be followed.
                while t0.elapsed().as_secs_f32() < 0.006 && sim.rivals.iter().any(|r| !r.finished() && !r.watched) {
                    for r in sim.rivals.iter_mut().filter(|r| !r.watched) {
                        r.tick(0, false, true, last);
                    }
                }
            }
            // A paused Race stops the clock for everyone, so no building while it's stopped.
            sim.game.hold = sim.game.contest == Contest::Race && !sim.rivals.is_empty() && st.blocking();
            if st.blocking() {
                return;
            }
            let slow = st.powers_menu && sim.save.settings.slow_power_menu;
            let Sim { game, rivals, acc, .. } = &mut *sim;
            advance_play(game, rivals, acc, time.delta_secs_f64(), st.speed, slow);
        }
        Screen::Editor => {}
        Screen::Title => {
            // The bot plays behind the menu.
            sim.acc += real as f64 * facet_core::game::TICKS_PER_SECOND as f64;
            let mut thought = false;
            while sim.acc >= 1.0 {
                sim.acc -= 1.0;
                let g = &mut sim.game;
                match g.phase {
                    Phase::Build | Phase::Choose => {
                        sim.think -= STEP;
                        if sim.think <= 0.0 {
                            if thought {
                                sim.acc = 0.0;
                                break;
                            }
                            thought = true;
                            let g = &mut sim.game;
                            bot::act(g);
                            sim.think = if g.phase == Phase::Choose { 0.8 } else { 0.35 };
                        }
                    }
                    Phase::Wave => g.step(),
                    Phase::Victory | Phase::GameOver => {
                        sim.ended += STEP;
                        if sim.ended > 6.0 {
                            sim.demo();
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Routes simulation events to sound and the interface, and saves records.
fn events(mut sim: ResMut<Sim>, mut st: ResMut<UiState>, mut audio: ResMut<Audio>) {
    audio.speed = st.speed;
    if sim.screen != Screen::Playing {
        return;
    }
    let journey = sim.game.expedition.is_some();
    let debug = sim.debug || sim.test_map.is_some() || sim.game.exhibition() || journey;
    if !sim.debug && !st.run_won && !st.run_ended && matches!(sim.game.phase, Phase::Victory | Phase::GameOver) {
        if let Some(puzzle) = sim.game.puzzle && sim.game.phase == Phase::Victory {
            st.run_won = true;
            let left = sim.game.gold;
            let best = sim.save.puzzles.entry(puzzle.code()).or_insert(0);
            *best = (*best).max(left);
            sim.save.store();
        } else if !debug && sim.daily.is_none() {
            sim.capture();
        }
    }
    if sim.watch.is_none() {
        for e in &sim.game.events {
            // Rival clears can be decided several frames after the final wave.
            if sim.rivals.is_empty() || !matches!(e, Event::Victory) {
                audio.event(e, &sim.game);
            }
            st.effect(e);
        }
    } else {
        // Watching a rival: your own run still speaks up when it matters (waves starting and
        // ending, lives lost); everything else you hear and feel is the board on screen.
        let headline = |e: &Event| matches!(e, Event::GateWarning | Event::Leak { .. } | Event::WaveStart { .. } | Event::WaveClear | Event::Victory | Event::Defeat);
        for e in sim.game.events.iter().filter(|e| headline(e)) {
            // Rival clears can be decided several frames after the final wave.
            if sim.rivals.is_empty() || !matches!(e, Event::Victory) {
                audio.event(e, &sim.game);
            }
            st.effect(e);
        }
        if let Some(g) = sim.watched().and_then(|r| r.game()) {
            for e in g.events.iter().filter(|e| !headline(e) && !matches!(e, Event::Error)) {
                audio.event(e, g);
                if matches!(e, Event::Combine { .. } | Event::Forge { .. } | Event::Death { boss: true, .. }) {
                    st.effect(e);
                }
            }
        }
    }
    match sim.watch {
        None => audio.watch(&sim.game, None),
        Some(n) => {
            if let Some(g) = sim.watched().and_then(|r| r.game()) {
                audio.watch(g, Some(n));
            }
        }
    }
    let key = sim.run_key();
    // What happened this frame that achievements care about.
    let mut trigger = false;
    let mut clean_wave = None;
    for e in &sim.game.events {
        match e {
            Event::WaveStart { .. } => st.wave_lives = Some((sim.game.wave, sim.game.stats.lives_lost)),
            Event::WaveClear | Event::Victory => {
                trigger = true;
                if let Some((w, lost)) = st.wave_lives.take()
                    && lost == sim.game.stats.lives_lost
                {
                    clean_wave = Some(w);
                }
            }
            Event::Place { .. } | Event::Keep { .. } | Event::Combine { .. } | Event::Forge { .. } | Event::Upgrade { .. } | Event::Defeat => trigger = true,
            _ => {}
        }
    }
    // Damage per tower this wave: remember where each tower stood when the wave began.
    if sim.game.events.iter().any(|e| matches!(e, Event::WaveStart { .. })) {
        st.wave_dmg = sim.game.grid.iter().enumerate().filter_map(|(i, o)| if let Occ::Tower(t) = o { Some((i, t.damage_dealt)) } else { None }).collect();
    }
    // A settled race: did the player come first, and against whom? A Showdown settles once
    // everyone's done; Last One Standing as soon as only one board is left.
    let mut race_won = None;
    let mut settled = None;
    if !st.race_checked
        && let Some((won, skills)) = race::settle(&sim.game, &sim.rivals)
    {
        st.race_checked = true;
        trigger = true;
        if won {
            race_won = Some(trophy::RaceWin { contest: sim.game.contest, rivals: skills });
        }
        if sim.game.phase == Phase::Victory {
            audio.event(if won { &Event::Victory } else { &Event::WaveClear }, &sim.game);
        }
        settled = Some(race::standings("You", &sim.game, &sim.rivals));
    }
    let builtin = sim.test_map.is_none() && sim.maps.iter().any(|m| !m.custom && m.name == sim.game.map.name);
    let custom_map = sim.test_map.is_none() && sim.daily.is_none() && sim.maps.iter().any(|m| m.custom && m.name == sim.game.map.name);
    // Clutch, All In and the like look at this frame's events.
    trigger |= !sim.game.events.is_empty();
    let daily = sim.daily.is_some();
    let racing = !sim.rivals.is_empty();
    let record_journey = journey && !sim.debug && !sim.game.in_camp();
    // (Enemies faced in an Expedition count as met, though it has records of its own.)
    let sim_debug = sim.debug || sim.test_map.is_some();
    let Sim { game: g, save, maps, .. } = &mut *sim;
    if record_journey {
        // Only the final Hydra clear is a win. Keep relic-assisted boards out of
        // medals, trophies, replays, and regular map rankings.
        if !st.run_won && !st.run_ended && matches!(g.phase, Phase::Victory | Phase::GameOver) {
            st.run_won = g.phase == Phase::Victory;
            st.run_ended = !st.run_won;
            let score = g.journal().map(|j| j.points().total());
            st.new_best = save.record_expedition(g.waves_cleared(), g.lives, score);
        }
    }
    if !sim_debug && !g.exhibition() {
        trophy::meet(save, g);
    }
    // The longest maze on each map: one that has held for a whole wave.
    if !sim_debug && !g.exhibition() && g.events.iter().any(|e| matches!(e, Event::WaveClear | Event::Victory)) && save.note_maze(g, &today()) {
        st.new_maze = true;
        save.store();
    }
    if !debug {
        // Lifetime counts, saved once a wave (a lost run is saved just below).
        if trophy::tally(save, &g.bal, &g.events) {
            save.store();
        }
        if let Some(rows) = &settled {
            save.record_contest(&key, g.contest, rows);
        }
        if g.phase == Phase::Victory && !st.run_won {
            st.run_won = true;
            st.new_best = save.record_win(&key, g.lives, g.wave);
            // A Race finish: keep the fastest time (and how long the building took).
            if racing
                && g.contest == Contest::Race
                && let Some(time) = g.stats.race_time()
            {
                st.new_best_race = save.record_race(&key, time, g.stats.build_time as f32);
            }
        }
        if g.phase == Phase::GameOver && !st.run_ended {
            st.run_ended = true;
            st.new_best = save.record_end(&key, g.wave, st.run_won);
        }
        if trigger {
            let names: Vec<&str> = maps.iter().filter(|m| !m.custom).map(|m| m.name.as_str()).collect();
            let facts = trophy::Facts { game: g, won: st.run_won, daily, builtin_map: builtin, clean_wave, race_won, custom_map, speed: st.speed };
            let new = trophy::check(save, &facts, &names, &today());
            if !new.is_empty() {
                save.store();
                st.toasts.extend(new.into_iter().map(|a| (a, None)));
            }
        }
    }
    crate::rivals::update(&mut sim, &mut st.race, &mut audio);
    // Watching a rival: only the board on screen hands its events to the renderer, which
    // drains them, so your own are dropped here (achievements have seen them).
    if sim.watch.is_some() {
        sim.game.events.clear();
    }
    let g = &sim.game;
    // Saved runs: save at the start of every round; drop the save once the run is over.
    let (resumable, round_start, wave) = (run::resumable(g), g.phase == Phase::Build && g.placed.is_empty() && g.wave > 0, g.wave);
    if g.exhibition() { return; }
    if !resumable {
        sim.forget_saved_run();
    } else if (round_start || g.in_camp()) && st.autosaved != Some(wave) {
        st.autosaved = Some(wave);
        sim.save_run(st.run_won);
    }
}

/// A Race in which you're placing gems or choosing (the clock runs at 1x then).
pub fn race_building(g: &Game, racing: bool) -> bool {
    racing && g.contest == Contest::Race && matches!(g.phase, Phase::Build | Phase::Choose)
}

/// "Quit Game": save a run in progress, then exit.
fn quit_request(mut writer: MessageWriter<AppExit>, mut sim: ResMut<Sim>, st: Res<UiState>) {
    if sim.quit {
        sim.quit = false;
        sim.save_run(st.run_won);
        writer.write(AppExit::Success);
    }
}

/// Closing the window saves a run in progress too.
fn save_on_exit(mut exits: MessageReader<AppExit>, mut sim: ResMut<Sim>, st: Res<UiState>) {
    if exits.read().next().is_some() {
        sim.save_run(st.run_won);
    }
}

fn sync_scene(
    mut commands: Commands,
    st: Res<UiState>,
    mut sim: ResMut<Sim>,
    mut gfx: ResMut<Gfx>,
    mut fx: ResMut<effects::Effects>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform, Without<view::CreatureModel>>,
    mut models: ResMut<creatures::Models>,
    time: Res<Time>,
) {
    if sim.pending {
        return;
    }
    let lighter = sim.save.settings.reduced_fx || sim.save.settings.quality == facet_core::save::Quality::Low || st.speed >= 4;
    view::sync(lighter, &mut commands, &mut sim, &mut gfx, &mut fx, &mut mats, &mut transforms, &mut models, time.elapsed_secs());
}

#[allow(clippy::too_many_arguments)]
fn camera(
    input: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    sim: Res<Sim>,
    mut st: ResMut<UiState>,
    mut rig: ResMut<CamRig>,
    mut cam: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    if sim.screen != Screen::Playing {
        rig.yaw += dt * 0.04;
    } else {
        let (w, h) = (sim.game.map.w as f32, sim.game.map.h as f32);
        let request = st.cam_request.take();
        if input.just_pressed(KeyCode::Home) || request == Some(false) {
            rig.top = false;
            rig.target = Some(view_preset(w, h, false, rig.aspect));
            rig.manual = false;
        }
        if input.just_pressed(KeyCode::KeyV) || request == Some(true) {
            let top = if request == Some(true) { true } else { !rig.top };
            rig.top = top;
            rig.target = Some(view_preset(w, h, top, rig.aspect));
            rig.manual = false;
        }
        let before = (rig.focus, rig.yaw, rig.pitch, rig.dist);
        let fwd = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
        let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
        let pan_speed = rig.dist * 0.9 * dt;
        let mut pan = Vec3::ZERO;
        if input.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
            pan += fwd;
        }
        if input.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
            pan -= fwd;
        }
        if input.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
            pan += right;
        }
        if input.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
            pan -= right;
        }
        rig.focus += pan * pan_speed;
        // Keep the focus on (or near) the board.
        rig.focus.x = rig.focus.x.clamp(-4.0, w + 4.0);
        rig.focus.z = rig.focus.z.clamp(-4.0, h + 4.0);
        if input.pressed(KeyCode::KeyQ) {
            rig.yaw -= 1.5 * dt;
        }
        if input.pressed(KeyCode::KeyE) && sim.game.phase != Phase::Victory {
            rig.yaw += 1.5 * dt;
        }
        let d = motion.delta;
        if mouse.just_pressed(MouseButton::Right) {
            rig.right_drag = 0.0;
        }
        if mouse.pressed(MouseButton::Right) {
            rig.right_drag += d.length();
            rig.yaw -= d.x * 0.005;
            rig.pitch = (rig.pitch + d.y * 0.004).clamp(0.35, 1.53);
        }
        if mouse.pressed(MouseButton::Middle) {
            let k = rig.dist * 0.0022;
            rig.focus += (-right * d.x + fwd * d.y) * k;
        }
        if scroll.delta.y != 0.0 && !st.pointer_over_ui {
            rig.dist = (rig.dist * (1.0 - scroll.delta.y * 0.1)).clamp(6.0, 90.0);
        }
        // Any manual movement cancels an easing preset; otherwise ease towards it.
        if (rig.focus, rig.yaw, rig.pitch, rig.dist) != before {
            rig.target = None;
            rig.manual = true;
        } else if let Some((f, yaw, pitch, dist)) = rig.target {
            let k = 1.0 - (-dt * 7.0).exp();
            let mut dy = (yaw - rig.yaw) % std::f32::consts::TAU;
            if dy > std::f32::consts::PI {
                dy -= std::f32::consts::TAU;
            } else if dy < -std::f32::consts::PI {
                dy += std::f32::consts::TAU;
            }
            rig.focus = rig.focus.lerp(f, k);
            rig.yaw += dy * k;
            rig.pitch += (pitch - rig.pitch) * k;
            rig.dist += (dist - rig.dist) * k;
            if rig.focus.distance(f) < 0.01 && dy.abs() < 0.001 && (pitch - rig.pitch).abs() < 0.001 && (dist - rig.dist).abs() < 0.01 {
                rig.target = None;
            }
        }
    }
    let off = Vec3::new(rig.yaw.sin() * rig.pitch.cos(), rig.pitch.sin(), rig.yaw.cos() * rig.pitch.cos()) * rig.dist;
    // Screen shake: a small, quickly decaying jitter.
    let jitter = if sim.save.settings.screen_shake && st.shake > 0.0 {
        let t = time.elapsed_secs() * 40.0;
        Vec3::new(t.sin() * 0.7, (t * 1.3).cos() * 0.5, (t * 0.9).sin() * 0.7) * st.shake
    } else {
        Vec3::ZERO
    };
    // Never inside a hill.
    let mut eye = rig.focus + off + jitter;
    eye.y = eye.y.max(sim.scene.ground(eye.x, eye.z) + 1.0);
    for mut t in &mut cam {
        *t = Transform::from_translation(eye).looking_at(rig.focus + jitter, Vec3::Y);
    }
}

/// While playing, the 3D view fills the space left of the side panel.
fn viewport(sim: Res<Sim>, mut st: ResMut<UiState>, window: Query<&Window, With<PrimaryWindow>>, mut cam: Query<&mut Camera, With<Camera3d>>, mut rig: ResMut<CamRig>) {
    let (Ok(win), Ok(mut cam)) = (window.single(), cam.single_mut()) else { return };
    let (w, h) = (win.physical_width(), win.physical_height());
    // Automatic interface size: 100% up to a 1080-pixel-tall window, growing with it to 150%;
    // the handheld layout's own size on a handheld.
    let auto = ui::automatic_scale(&sim.save.settings, win.height());
    if (st.auto_scale - auto).abs() > 0.001 {
        st.auto_scale = auto;
    }
    let ui_scale = ui::zoom(&sim, &st);
    // The panel as it is while playing (the in-game UI scale), for framing the board.
    let play_panel = if no_ui() { 0.0 } else { ui::panel_w(&sim.save.settings) * win.scale_factor() * ui::base_scale(&sim.save.settings, &st).clamp(0.75, 2.0) };
    let aspect = (w as f32 - play_panel).max(1.0) / h.max(1) as f32;
    if (aspect - rig.aspect).abs() > rig.aspect * 0.005 {
        rig.aspect = aspect;
        // Reframe the preset view for the new shape, unless the player has moved the camera.
        if sim.screen == Screen::Playing && !rig.manual && sim.watch.is_none() {
            let (mw, mh) = (sim.game.map.w as f32, sim.game.map.h as f32);
            rig.target = Some(view_preset(mw, mh, rig.top, aspect));
        }
    }
    let panel = if sim.screen == Screen::Playing && !sim.game.in_camp() && !no_ui() { (ui::panel_w(&sim.save.settings) * win.scale_factor() * ui_scale) as u32 } else { 0 };
    let vw = w.saturating_sub(panel).max(1);
    let size = UVec2::new(vw, h.max(1));
    if cam.viewport.as_ref().is_none_or(|v| v.physical_size != size) {
        cam.viewport = Some(Viewport { physical_position: UVec2::ZERO, physical_size: size, ..default() });
    }
}

/// Finds the hovered cell and handles clicks on the board.
#[allow(clippy::too_many_arguments)]
fn hover(
    window: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut sim: ResMut<Sim>,
    mut st: ResMut<UiState>,
    rig: Res<CamRig>,
    pad: Res<pad::Pad>,
    mut audio: ResMut<Audio>,
) {
    st.hover = None;
    st.plan.update(&mut sim);
    if sim.screen != Screen::Playing || sim.game.playback.is_some() || sim.game.in_camp() {
        return;
    }
    let (Ok(window), Ok((camera, ct))) = (window.single(), cam.single()) else { return };
    if st.book {
        if mouse.just_pressed(MouseButton::Left) && !st.pointer_over_ui {
            st.book = false;
        }
        return;
    }
    let over_ui = st.pointer_over_ui;
    if let Some(cursor) = window.cursor_position().filter(|_| !over_ui)
        && let Ok(ray) = camera.viewport_to_world(ct, cursor)
        && let Some(p) = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
    {
        let c = (p.x.floor() as i32, p.z.floor() as i32);
        if sim.game.in_bounds(c) {
            st.hover = Some(c);
        }
    }

    // Watching a rival: hovering shows its towers, nothing more.
    if sim.watch.is_some() {
        if pad::active() {
            st.hover = None;
        }
        st.marked = None;
        st.preview = None;
        return;
    }

    // With a controller, the hovered cell is its cursor.
    if pad::active() && pad::board_mode(&sim, &st) {
        st.hover = pad.cursor.filter(|&c| sim.game.in_bounds(c));
    }

    // A Maze Trial: the same strokes, with rocks.
    if trials::on(&sim) {
        let (at, st, g) = (st.hover, &mut *st, &mut sim.game);
        if !pad::active() {
            if let Some(c) = at {
                if mouse.just_pressed(MouseButton::Left) {
                    st.trial.press(g, c);
                } else if mouse.pressed(MouseButton::Left) {
                    st.trial.drag(g, c);
                }
            }
            if !mouse.pressed(MouseButton::Left) {
                st.trial.release();
            }
        }
        if let Some(m) = st.trial.update(&mut sim, &mut st.toasts) {
            audio.event(if m == facet_core::trophy::Medal::Gold { &Event::Victory } else { &Event::WaveClear }, &sim.game);
        }
        st.marked = None;
        st.preview = None;
        return;
    }

    // Planning: strokes over the board instead of clicks.
    if st.plan.open {
        let (at, g) = (st.hover, &mut sim.game);
        st.marked = None;
        st.preview = None;
        if !pad::active() {
            let (left, right) = (MouseButton::Left, MouseButton::Right);
            if let Some(c) = at {
                if mouse.just_pressed(left) {
                    st.plan.press(g, c, false);
                } else if mouse.pressed(left) {
                    st.plan.drag(g, c);
                } else if mouse.just_released(right) && rig.right_drag < 6.0 {
                    st.plan.press(g, c, true);
                }
            }
            if !mouse.pressed(left) {
                st.plan.release();
            }
        }
        return;
    }

    let confirm = sim.save.settings.confirm_place && !pad::active();
    let g = &mut sim.game;
    // The mark only lasts while that cell can still take a gem.
    if st.marked.is_some_and(|c| g.phase != Phase::Build || !matches!(g.grid[g.idx(c)], Occ::Empty)) || !confirm {
        st.marked = None;
    }
    if mouse.just_pressed(MouseButton::Left) && !over_ui {
        match st.hover {
            // "Click twice to place": the first click on an empty cell only marks it. The gem
            // is rolled when it's placed, so this hides nothing and can't be used to re-roll.
            Some(c) if confirm && g.phase == Phase::Build && matches!(g.grid[g.idx(c)], Occ::Empty) && st.marked != Some(c) && g.can_place(c).is_ok() => {
                st.marked = Some(c);
                audio.click();
            }
            Some(c) => {
                st.marked = None;
                click_cell(g, c, &mut audio);
            }
            None => {
                st.marked = None;
                g.selected = None;
            }
        }
    }
    // A right click (not a drag) clears the selection.
    if mouse.just_released(MouseButton::Right) && rig.right_drag < 6.0 {
        g.selected = None;
    }

    // Path preview for the hovered cell, recomputed only when it or the board changes.
    st.preview = match (g.phase, st.hover) {
        (Phase::Build, Some(c)) => match st.preview.take() {
            Some(p) if p.0 == c && p.1 == g.rev => Some(p),
            _ => {
                let r = if g.can_place(c).is_ok() { g.route_with(Some(g.idx(c))) } else { None };
                Some((c, g.rev, r))
            }
        },
        _ => None,
    };
}

/// A click (or controller press) on a board cell: place a gem, or select a tower or rock.
pub fn click_cell(g: &mut Game, c: (i32, i32), audio: &mut Audio) {
    let i = g.idx(c);
    match (&g.grid[i], g.phase) {
        (Occ::Empty, Phase::Build) => g.place(c),
        (Occ::Tower(_) | Occ::Rock, _) => {
            g.selected = Some(i);
            audio.click();
        }
        _ => g.selected = None,
    }
}

fn draw_overlays(sim: Res<Sim>, st: Res<UiState>, mut gizmos: Gizmos) {
    view::overlays(&sim, &st, &mut gizmos);
}

#[cfg(test)]
mod look_tests {
    use super::*;
    use facet_core::save::Quality::*;

    #[test]
    fn edges_are_smoothed_one_way_only() {
        assert_eq!(smoothing(High, false), (Msaa::Off, true));
        assert_eq!(smoothing(High, true), (Msaa::Sample4, false));
        for (q, handheld) in [(Medium, false), (Medium, true), (Low, false), (Low, true)] {
            assert_eq!(smoothing(q, handheld), (Msaa::Off, false));
        }
    }
}

#[cfg(test)]
mod speed_tests {
    use super::*;

    fn race_board() -> Game {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(1), 0, 20, vec![], Some(9));
        g.set_contest(Contest::Race);
        g
    }

    #[test]
    fn fast_forward_stops_on_the_clearing_tick() {
        let mut g = race_board();
        let mut rivals = race::field(&g, &[bot::Skill::Expert], 9);
        let mut acc = 0.0;
        for _ in 0..5 {
            advance_play(&mut g, &mut rivals, &mut acc, 0.2, MAX_SPEED, false);
        }
        assert_eq!(g.stats.build_time, STEP as f64 * 60.0);
        g.phase = Phase::Wave;
        // No queued enemies. Even a large fast-forward frame should consume one tick.
        advance_play(&mut g, &mut rivals, &mut acc, 0.2, MAX_SPEED, false);
        assert_eq!((g.phase, acc), (Phase::Build, 0.0));
        assert_eq!(g.stats.build_time, STEP as f64 * 60.0);
        assert_eq!(g.stats.clock, STEP as f64 * 61.0);
        rivals[0].game_now();
        advance_play(&mut g, &mut rivals, &mut acc, 0.1, MAX_SPEED, false);
        assert_eq!(rivals[0].game_now().stats.clock, g.stats.clock);
    }

    #[test]
    fn identical_race_scores_at_normal_and_fast_speeds() {
        let play = |speed| {
            let mut g = race_board();
            let mut rivals = race::field(&g, &race::RIVAL_SKILLS, 9);
            let mut acc = 0.0;
            let mut frames = 0u32;
            while !matches!(g.phase, Phase::Victory | Phase::GameOver) {
                if g.phase == Phase::Build {
                    // Identical time to place and choose on every round.
                    for _ in 0..50 {
                        advance_play(&mut g, &mut rivals, &mut acc, 0.2, speed, false);
                    }
                    while matches!(g.phase, Phase::Build | Phase::Choose) {
                        assert!(bot::act(&mut g));
                    }
                }
                advance_play(&mut g, &mut rivals, &mut acc, 1.0 / 30.0, speed, false);
                g.events.clear();
                frames += 1;
                assert!(frames < 500_000);
            }
            for r in &mut rivals {
                while !r.finished() {
                    r.game_now();
                    r.tick(0, false, true, false);
                }
            }
            let scores = race::standings("You", &g, &rivals).into_iter().map(|s| {
                (s.name, s.status.build_time, s.status.clock, s.status.life_penalty, s.status.time, s.status.cleared)
            }).collect::<Vec<_>>();
            eprintln!("{speed}× at 30 FPS, {frames} combat frames, {scores:?}");
            assert!(g.stats.finish.is_some());
            (frames, scores)
        };
        let (frames, scores) = play(1);
        for speed in [8, MAX_SPEED] {
            let (fast_frames, fast_scores) = play(speed);
            assert_eq!(fast_scores, scores);
            assert!(fast_frames.abs_diff(frames / speed) <= 20);
        }
    }

    #[test]
    fn frame_rate_and_powers_menu_control_steps() {
        for (speed, _) in SPEEDS {
            let mut g = race_board();
            while g.phase != Phase::Wave { assert!(bot::act(&mut g)); }
            let mut acc = 0.0;
            advance_play(&mut g, &mut [], &mut acc, 0.2, speed, false);
            assert_eq!(g.stats.clock, (12 * speed) as f64 * STEP as f64);
            advance_play(&mut g, &mut [], &mut acc, 0.2, speed, true);
            assert_eq!(g.stats.clock, (12 * speed + 12) as f64 * STEP as f64);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arcade::tests::fixture;

    #[test]
    fn each_mode_keeps_its_own_setup() {
        let mut sim = fixture();
        sim.open_setup(Mode::Versus);
        sim.select_map(3);
        sim.setup_mut().diff = 2;
        sim.setup_mut().contest = Contest::LastStanding;
        assert!(sim.last_standing_picked());
        sim.open_setup(Mode::Solo);
        assert_eq!((sim.map, sim.setup().diff, sim.last_standing_picked()), (0, 0, false));
        sim.start_new(Some(5));
        assert!(sim.rivals.is_empty());
        sim.open_setup(Mode::Versus);
        assert_eq!((sim.map, sim.setup().diff, sim.setup().rivals.len()), (3, 2, 1));
        sim.start_new(Some(5));
        assert_eq!((sim.rivals.len(), sim.game.contest), (1, Contest::LastStanding));
    }

    /// A custom map deleted since the last run, or no rivals left in a hand-edited save.
    #[test]
    fn missing_map_opens_the_first() {
        let mut sim = fixture();
        sim.save.settings.versus = Setup { map: "Deleted".into(), ..Setup::default() };
        sim.map = 4;
        sim.open_setup(Mode::Versus);
        assert_eq!((sim.map, sim.setup().rivals.len()), (0, 1));
    }

    #[test]
    fn codes_open_their_mode() {
        let mut sim = fixture();
        let mut enter = |code: &str| {
            let (_, rules) = challenge::parse(code, &sim.bal, &sim.maps).unwrap();
            sim.apply_rules(rules.unwrap());
            (sim.mode, sim.map, sim.setup().clone())
        };
        let (mode, map, s) = enter("F1-9427-2-1-10-1-1-2-34");
        assert_eq!((mode, map, s.diff, s.draft, s.contest), (Mode::Versus, 2, 1, true, Contest::Race));
        assert_eq!((s.rivals.as_slice(), s.extras()), (["Expert".to_string(), "Mazer".into()].as_slice(), vec!["Draft", "Double Flyers"]));
        let (mode, map, s) = enter("F1-9427-5-0-30-0-0-0-0");
        assert_eq!((mode, map, s.length, s.rivals.len(), s.extras().len()), (Mode::Solo, 5, 30, 0, 0));
        let (mode, map, s) = enter("F1-9427-5-1-7-0-0-0-0");
        assert_eq!((mode, map, s.diff, s.length), (Mode::Rush, 5, 1, facet_core::data::RUSH));
        sim.start_new(Some(5));
        assert_eq!((sim.game.length, sim.game.wave_info(0).name.as_str()), (facet_core::data::RUSH, "Juggernaut"));
    }

    #[test]
    fn first_run_has_no_extras() {
        let mut sim = fixture();
        sim.save.settings.solo = Setup { diff: 2, draft: true, mutators: vec![Mutator::Haste], ..Setup::default() };
        sim.first_run();
        let g = &sim.game;
        assert_eq!((g.map.name.as_str(), g.diff, g.length, g.draft, g.mutators.len()), ("Crossroads", 0, 20, false, 0));
        assert!(sim.rivals.is_empty());
    }
}
