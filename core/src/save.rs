//! Persistent records and settings, stored as JSON in the user's data directory
//! (`$XDG_DATA_HOME/facet/save.json`, usually `~/.local/share/facet/save.json`).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Record {
    pub runs: u32,
    /// Historical JSON field for personal clears, including lower placements.
    pub wins: u32,
    /// Most waves cleared in a single run (including endless waves).
    pub best_cleared: u32,
    /// Most lives left when winning the run (all of its main waves).
    pub best_win_lives: Option<i32>,
    /// Only populated for scored expeditions. Older saves retain their separate life record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expedition_points: Option<u32>,
    /// Fastest Race finish (whatever place), with its building time.
    #[serde(default)]
    pub best_race: Option<RaceBest>,
    /// Settled contests per rival skill (`Skill::name()`), each skill once per contest.
    #[serde(default)]
    pub rivals: BTreeMap<String, RivalCount>,
    /// Per contest, separate from historical whole-field totals.
    #[serde(default)]
    pub contests: BTreeMap<String, ContestRecord>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct ContestRecord {
    pub played: u32,
    pub wins: u32,
    pub podiums: u32,
    pub opponents: BTreeMap<String, RivalCount>,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct RivalCount {
    pub races: u32,
    pub wins: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct RaceBest {
    /// Race time in seconds (lives lost already added).
    pub time: f32,
    /// Of the clock, seconds spent building.
    pub build: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

/// Screen layout: the desktop one, or the handheld one (Steam Deck: the side panel shows one
/// page at a time so nothing has to scroll).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout {
    /// Handheld on a Steam Deck (or under gamescope), desktop elsewhere.
    #[default]
    Auto,
    Desktop,
    Handheld,
}

/// Player preferences (all optional in the file, so older saves still load).
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    /// 0..1
    pub music_volume: f32,
    /// Play the original soundtrack instead of the new one.
    pub classic_music: bool,
    /// 0..1
    pub sfx_volume: f32,
    /// Birds, wind and water around the board. 0..1
    pub surroundings_volume: f32,
    pub fullscreen: bool,
    pub quality: Quality,
    pub health_bars: bool,
    pub floating_text: bool,
    pub screen_shake: bool,
    pub reduced_fx: bool,
    pub slow_power_menu: bool,
    /// Show first-game tips.
    pub tips: bool,
    /// Tips already dismissed.
    pub seen_tips: Vec<String>,
    /// Interface size (1.0 = 100%), when not automatic.
    pub ui_scale: f32,
    /// Interface size follows the window's height. `None` in saves from before the option:
    /// resolved at load (automatic unless a size other than 100% was chosen).
    pub ui_auto: Option<bool>,
    /// Desktop or handheld screen layout.
    pub layout: Layout,
    /// Look for a new release at startup.
    pub check_updates: bool,
    /// Mouse: the first click marks a cell, a second click on it places the gem (no misclicks).
    pub confirm_place: bool,
    /// The last New Run choices: difficulty, run length (0 = default) and mutators.
    pub run_diff: usize,
    pub run_length: u32,
    pub run_draft: bool,
    pub run_mutators: Vec<crate::game::Mutator>,
    /// Race opponents from before lineups (1–3: one of that skill, 4: one of each). Moved
    /// into `run_rivals` when the save loads.
    pub run_race: usize,
    /// Race rivals, as skill names (empty: no race).
    pub run_rivals: Vec<String>,
    pub run_contest: crate::game::Contest,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            music_volume: 0.8,
            classic_music: false,
            sfx_volume: 0.8,
            surroundings_volume: 0.8,
            fullscreen: false,
            quality: Quality::High,
            health_bars: true,
            floating_text: true,
            screen_shake: true,
            reduced_fx: false,
            slow_power_menu: true,
            tips: true,
            seen_tips: Vec::new(),
            ui_scale: 1.0,
            ui_auto: None,
            layout: Layout::Auto,
            check_updates: true,
            confirm_place: false,
            run_diff: 0,
            run_length: 0,
            run_draft: false,
            run_mutators: Vec::new(),
            run_race: 0,
            run_rivals: Vec::new(),
            run_contest: crate::game::Contest::Showdown,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Save {
    pub music: bool,
    pub sfx: bool,
    /// Keyed by "map / difficulty".
    pub records: HashMap<String, Record>,
    /// Most gold retained on a leak-free clear, keyed by the complete puzzle code.
    #[serde(default)]
    pub puzzles: HashMap<String, u32>,
    #[serde(default)]
    pub settings: Settings,
    /// Achievements (medals come from the records).
    #[serde(default)]
    pub trophies: crate::trophy::Trophies,
}

impl Default for Save {
    fn default() -> Save {
        Save { music: true, sfx: true, records: HashMap::new(), puzzles: HashMap::new(), settings: Settings::default(), trophies: Default::default() }
    }
}

/// The records key: "Map / Difficulty", plus " · 40 waves" (or 30, 50) for a run length other than the
/// default (`length` None) and " + Mutator" for each mutator, in a fixed order, so older
/// records still match.
pub fn record_key(map: &str, diff: &str, length: Option<u32>, mutators: &[crate::game::Mutator]) -> String {
    let mut k = format!("{map} / {diff}");
    if let Some(l) = length {
        k.push_str(&format!(" · {l} waves"));
    }
    for m in crate::game::Mutator::ALL {
        if mutators.contains(&m) {
            k.push_str(" + ");
            k.push_str(m.name());
        }
    }
    k
}

/// The per-user folder for saves and custom maps: `~/.local/share/facet` on Linux,
/// `%APPDATA%\facet` on Windows.
pub fn user_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("facet"))
}

#[cfg(not(test))]
fn path() -> Option<PathBuf> {
    Some(user_dir()?.join("save.json"))
}

/// Tests never touch the player's real save.
#[cfg(test)]
fn path() -> Option<PathBuf> {
    None
}

impl Save {
    pub fn load() -> Save {
        let text = path().and_then(|p| std::fs::read_to_string(p).ok());
        let mut save = match &text {
            Some(t) => Save::parse(t).unwrap_or_else(|| {
                // Unreadable (corrupt, or written by a newer build): keep a copy, because the
                // next store() replaces the file with the defaults.
                if let Some(p) = path() {
                    let _ = std::fs::copy(&p, p.with_extension("json.bad"));
                }
                Save::default()
            }),
            None => Save::default(),
        };
        // A hand-edited volume can't be out of range (sfx is boosted 1.25x where played).
        let st = &mut save.settings;
        st.music_volume = if st.music_volume.is_finite() { st.music_volume.clamp(0.0, 1.0) } else { 0.8 };
        st.sfx_volume = if st.sfx_volume.is_finite() { st.sfx_volume.clamp(0.0, 1.0) } else { 0.8 };
        st.surroundings_volume = if st.surroundings_volume.is_finite() { st.surroundings_volume.clamp(0.0, 1.0) } else { 0.8 };
        save
    }

    /// Reads a save field by field, so one bad field (say an enum value from a newer build)
    /// costs only that field. None when the text isn't a JSON object at all.
    fn parse(text: &str) -> Option<Save> {
        let serde_json::Value::Object(mut m) = serde_json::from_str(text).ok()? else { return None };
        fn field<T: serde::de::DeserializeOwned + Default>(m: &mut serde_json::Map<String, serde_json::Value>, k: &str) -> T {
            m.remove(k).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
        }
        let d = Save::default();
        let mut save = Save {
            music: m.remove("music").and_then(|v| v.as_bool()).unwrap_or(d.music),
            sfx: m.remove("sfx").and_then(|v| v.as_bool()).unwrap_or(d.sfx),
            records: field(&mut m, "records"),
            puzzles: field(&mut m, "puzzles"),
            settings: field(&mut m, "settings"),
            trophies: field(&mut m, "trophies"),
        };
        save.migrate_records();
        Some(save)
    }

    fn migrate_records(&mut self) {
        // Before maps, a plain difficulty meant Crossroads. Daily and Expedition
        // instead belong to the whole run. Recover their old misplaced entries too.
        let global = |key: &str| key == crate::game::expedition::RECORD || key.starts_with("Daily ");
        let mut moves = Vec::new();
        for key in self.records.keys() {
            if let Some(name) = key.strip_prefix("Crossroads / ").filter(|n| global(n)) {
                moves.push((key.clone(), name.to_owned()));
            } else if !key.contains(" / ") && !global(key) {
                moves.push((key.clone(), format!("Crossroads / {key}")));
            }
        }
        for (from, to) in moves {
            let Some(old) = self.records.remove(&from) else { continue };
            // A player may have played again after the previous migration.
            self.records.entry(to).and_modify(|r| {
                r.runs = r.runs.saturating_add(old.runs);
                r.wins = r.wins.saturating_add(old.wins);
                r.best_cleared = r.best_cleared.max(old.best_cleared);
                r.best_win_lives = r.best_win_lives.max(old.best_win_lives);
                r.expedition_points = r.expedition_points.max(old.expedition_points);
            }).or_insert(old);
        }
    }

    pub fn store(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Write a temporary file and rename it over the save, so a crash or power loss
        // mid-write can't leave a half-written file (which would load as an empty save).
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    pub fn record(&self, difficulty: &str) -> Record {
        self.records.get(difficulty).cloned().unwrap_or_default()
    }

    /// A completed expedition or an elimination, written once with the matching score.
    pub fn record_expedition(&mut self, cleared: u32, lives: i32, score: Option<u32>) -> bool {
        let r = self.records.entry(crate::game::expedition::RECORD.into()).or_default();
        r.runs += 1;
        r.best_cleared = r.best_cleared.max(cleared);
        if lives > 0 {
            r.wins += 1;
            r.best_win_lives = Some(r.best_win_lives.unwrap_or(0).max(lives));
        }
        let better = score.is_some_and(|points| r.expedition_points.is_none_or(|old| points > old));
        if better { r.expedition_points = score; }
        self.store();
        better
    }

    /// Records the main game being won. Returns true if it's a new best.
    pub fn record_win(&mut self, difficulty: &str, lives: i32, cleared: u32) -> bool {
        let r = self.records.entry(difficulty.to_string()).or_default();
        r.runs += 1;
        r.wins += 1;
        let better = r.best_win_lives.is_none_or(|b| lives > b);
        if better {
            r.best_win_lives = Some(lives);
        }
        r.best_cleared = r.best_cleared.max(cleared);
        self.store();
        better
    }

    /// Records a Race finish time. Returns true if it's the fastest yet.
    pub fn record_race(&mut self, key: &str, time: f32, build: f32) -> bool {
        let r = self.records.entry(key.to_string()).or_default();
        let better = r.best_race.is_none_or(|b| time < b.time);
        if better {
            r.best_race = Some(RaceBest { time, build });
            self.store();
        }
        better
    }

    /// Record each opposing board independently, including multiple bots of one skill.
    pub fn record_contest(&mut self, key: &str, contest: crate::game::Contest, rows: &[crate::race::Standing]) {
        use crate::race::{Outcome, outcome, rank};
        let result = outcome(rows, contest);
        if rows.len() < 2 || result == Outcome::Pending {
            return;
        }
        let record = self.records.entry(key.to_string()).or_default();
        let scores = record.contests.entry(contest.name().into()).or_default();
        let (place, _) = rank(rows);
        scores.played += 1;
        scores.wins += u32::from(result == Outcome::Victory);
        scores.podiums += u32::from(place <= 3 && result != Outcome::Defeated);
        for row in rows {
            if let Some(skill) = row.skill {
                let c = scores.opponents.entry(skill.name().into()).or_default();
                c.races += 1;
                c.wins += u32::from(place < row.place);
            }
        }
        self.store();
    }

    /// Recreate the old whole-field format in compatibility tests only.
    #[cfg(test)]
    fn record_rivals(&mut self, key: &str, rivals: &[crate::bot::Skill], won: bool) {
        let r = self.records.entry(key.to_string()).or_default();
        let names: std::collections::BTreeSet<&str> = rivals.iter().map(|s| s.name()).collect();
        for n in names {
            let c = r.rivals.entry(n.to_string()).or_default();
            c.races += 1;
            if won {
                c.wins += 1;
            }
        }
        self.store();
    }

    /// Records a run ending in defeat. `counted` is true when the run was already
    /// counted by a win (an endless run after victory). Returns true if it's a new best.
    pub fn record_end(&mut self, difficulty: &str, cleared: u32, counted: bool) -> bool {
        let r = self.records.entry(difficulty.to_string()).or_default();
        if !counted {
            r.runs += 1;
        }
        let better = cleared > r.best_cleared;
        r.best_cleared = r.best_cleared.max(cleared);
        self.store();
        better
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_records_survive_restarts_and_recover_misplaced_bests() {
        use crate::game::expedition::RECORD;
        let mut save = Save::default();
        save.record_expedition(20, 12, Some(3800));
        save.record_win("Crossroads / Expedition", 16, 20);
        save.records.get_mut("Crossroads / Expedition").unwrap().expedition_points = Some(4025);
        save.record_win("Daily 2026-12-24", 18, 20);
        save.record_end("Crossroads / Daily 2026-12-24", 10, false);
        save.record_win("Hard", 3, 20);
        for _ in 0..2 {
            save = Save::parse(&serde_json::to_string(&save).unwrap()).unwrap();
            let e = save.record(RECORD);
            assert_eq!((e.runs, e.wins, e.best_win_lives, e.expedition_points), (2, 2, Some(16), Some(4025)));
            let d = save.record("Daily 2026-12-24");
            assert_eq!((d.runs, d.wins, d.best_win_lives), (2, 1, Some(18)));
            assert_eq!(save.record("Crossroads / Hard").wins, 1);
            assert_eq!(save.records.len(), 3);
        }
    }

    /// Every non-default length gets its own records key.
    #[test]
    fn record_key_per_length() {
        assert_eq!(record_key("Crossroads", "Normal", None, &[]), "Crossroads / Normal");
        assert_eq!(record_key("Crossroads", "Normal", Some(50), &[]), "Crossroads / Normal · 50 waves");
    }

    /// Only a faster time replaces the best; slower ones leave it be.
    #[test]
    fn best_race_time() {
        let mut s = Save::default();
        let key = "Crossroads / Normal";
        assert!(s.record_race(key, 900.0, 400.0));
        assert!(!s.record_race(key, 950.0, 300.0));
        assert!(s.record_race(key, 840.0, 380.0));
        assert_eq!(s.record(key).best_race, Some(RaceBest { time: 840.0, build: 380.0 }));
        // Records saved before race times load without one.
        let old: Record = serde_json::from_str(r#"{"runs":2,"wins":1,"best_cleared":20,"best_win_lives":9}"#).unwrap();
        assert_eq!(old.best_race, None);
    }

    /// A bad field loses only itself; non-JSON is refused (so load() backs the file up).
    #[test]
    fn parse_is_lenient_per_field() {
        let s = Save::parse(r#"{"music":false,"records":{"A / B":{"runs":3,"wins":1,"best_cleared":9,"best_win_lives":null}},"settings":{"quality":"Ultra"}}"#).unwrap();
        assert!(!s.music && s.sfx);
        assert_eq!(s.record("A / B").runs, 3);
        assert_eq!(s.settings.quality, Quality::High);
        assert!(Save::parse("{ not json").is_none());
    }

    /// A save.json in v0.1.15's Record shape (no per-rival counts).
    const V0_1_15_SAVE: &str = r#"{"music":true,"sfx":false,"records":{
        "Crossroads / Normal":{"runs":5,"wins":2,"best_cleared":20,"best_win_lives":12,"best_race":{"time":812.5,"build":301.0}},
        "The Coil / Hard · 40 waves":{"runs":3,"wins":0,"best_cleared":27,"best_win_lives":null}}}"#;

    #[test]
    fn old_save_loads_with_empty_rivals() {
        let s = Save::parse(V0_1_15_SAVE).unwrap();
        assert_eq!(s.records.len(), 2);
        let a = s.record("Crossroads / Normal");
        assert_eq!((a.runs, a.wins, a.best_cleared, a.best_win_lives), (5, 2, 20, Some(12)));
        assert_eq!(a.best_race, Some(RaceBest { time: 812.5, build: 301.0 }));
        let b = s.record("The Coil / Hard · 40 waves");
        assert_eq!((b.runs, b.wins, b.best_cleared, b.best_win_lives, b.best_race), (3, 0, 27, None, None));
        assert!(a.rivals.is_empty() && b.rivals.is_empty());
        assert!(a.contests.is_empty() && b.contests.is_empty());
    }

    #[test]
    fn record_rivals_counts_each_skill_once() {
        use crate::bot::Skill::*;
        let mut s = Save::default();
        let key = "Crossroads / Normal";
        s.record_rivals(key, &[Amateur, Expert, Expert], true);
        let r = s.record(key).rivals;
        assert_eq!(r.len(), 2);
        assert_eq!(r[Amateur.name()], RivalCount { races: 1, wins: 1 });
        assert_eq!(r[Expert.name()], RivalCount { races: 1, wins: 1 });
        s.record_rivals(key, &[Expert], false);
        let r = s.record(key).rivals;
        assert_eq!(r[Expert.name()], RivalCount { races: 2, wins: 1 });
        assert_eq!(r[Amateur.name()], RivalCount { races: 1, wins: 1 });
    }

    #[test]
    fn rivals_round_trip() {
        use crate::bot::Skill::*;
        let mut s = Save::parse(V0_1_15_SAVE).unwrap();
        let key = "Crossroads / Normal";
        s.record_rivals(key, &[Mazer, Proficient], true);
        s.record_rivals(key, &[Mazer], false);
        let back = Save::parse(&serde_json::to_string_pretty(&s).unwrap()).unwrap();
        let (a, b) = (s.record(key), back.record(key));
        assert_eq!((a.runs, a.wins, a.best_cleared, a.best_win_lives, a.best_race), (b.runs, b.wins, b.best_cleared, b.best_win_lives, b.best_race));
        assert_eq!(b.rivals[Mazer.name()], RivalCount { races: 2, wins: 1 });
        assert_eq!(b.rivals[Proficient.name()], RivalCount { races: 1, wins: 1 });
        assert_eq!(a.rivals, b.rivals);
        assert_eq!(back.record("The Coil / Hard · 40 waves").best_cleared, 27);
        assert!(back.music && !back.sfx);
    }
}
