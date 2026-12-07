//! Persistent records and settings, stored as JSON in the user's data directory
//! (`$XDG_DATA_HOME/facet/save.json`, usually `~/.local/share/facet/save.json`).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Record {
    pub runs: u32,
    pub wins: u32,
    /// Most waves cleared in a single run (including endless waves).
    pub best_cleared: u32,
    /// Most lives left when winning the run (all of its main waves).
    pub best_win_lives: Option<i32>,
    /// Fastest Race finish (whatever place), with its building time.
    #[serde(default)]
    pub best_race: Option<RaceBest>,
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
    pub fullscreen: bool,
    pub quality: Quality,
    pub health_bars: bool,
    pub floating_text: bool,
    /// Show first-game tips.
    pub tips: bool,
    /// Tips already dismissed.
    pub seen_tips: Vec<String>,
    /// Interface size (1.0 = 100%).
    pub ui_scale: f32,
    /// Desktop or handheld screen layout.
    pub layout: Layout,
    /// Look for a new release at startup.
    pub check_updates: bool,
    /// Mouse: the first click marks a cell, a second click on it places the gem (no misclicks).
    pub confirm_place: bool,
    /// The last New Run choices: difficulty, run length (0 = default) and mutators.
    pub run_diff: usize,
    pub run_length: u32,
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
            fullscreen: false,
            quality: Quality::High,
            health_bars: true,
            floating_text: true,
            tips: true,
            seen_tips: Vec::new(),
            ui_scale: 1.0,
            layout: Layout::Auto,
            check_updates: true,
            confirm_place: false,
            run_diff: 0,
            run_length: 0,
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
    #[serde(default)]
    pub settings: Settings,
    /// Achievements (medals come from the records).
    #[serde(default)]
    pub trophies: crate::trophy::Trophies,
}

impl Default for Save {
    fn default() -> Save {
        Save { music: true, sfx: true, records: HashMap::new(), settings: Settings::default(), trophies: Default::default() }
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
        // Records from before maps existed were all played on Crossroads.
        let old: Vec<String> = save.records.keys().filter(|k| !k.contains(" / ")).cloned().collect();
        for k in old {
            if let Some(r) = save.records.remove(&k) {
                save.records.insert(format!("Crossroads / {k}"), r);
            }
        }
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
        Some(Save {
            music: m.remove("music").and_then(|v| v.as_bool()).unwrap_or(d.music),
            sfx: m.remove("sfx").and_then(|v| v.as_bool()).unwrap_or(d.sfx),
            records: field(&mut m, "records"),
            settings: field(&mut m, "settings"),
            trophies: field(&mut m, "trophies"),
        })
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

    /// Records a run ending in defeat. `counted` is false when the run was already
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
}
