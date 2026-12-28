//! Balance data. Loaded from `data/balance.json` at runtime if present (so it can be
//! tweaked without recompiling), otherwise falls back to the copy embedded at build time.

use serde::{Deserialize, Serialize};

const EMBEDDED: &str = include_str!("../../data/balance.json");
const EMBEDDED_MAPS: &str = include_str!("../../data/maps.json");
/// The built-in maps when running from the project folder.
const DEV_MAPS: &str = "data/maps.json";

/// A map: grid size, checkpoints, fixed walls and a visual theme.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct MapDef {
    pub name: String,
    pub desc: String,
    /// Ground palette: meadow, autumn, ash, marsh, snow, desert or cavern.
    pub theme: String,
    pub w: i32,
    pub h: i32,
    pub waypoints: Vec<(i32, i32)>,
    /// Impassable, unbuildable rectangles: [x, y, width, height].
    #[serde(default)]
    pub walls: Vec<[i32; 4]>,
    /// How walls look: "rock" (cliffs) or "water" (lakes).
    #[serde(default)]
    pub wall_style: String,
    /// Made in the map editor (not part of the daily challenge rotation).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub custom: bool,
}

impl MapDef {
    /// Whether the built-in maps can be edited: only when running from the project folder,
    /// where they live in `data/maps.json` (an installed game has them built in).
    pub fn builtins_editable() -> bool {
        std::path::Path::new(DEV_MAPS).is_file()
    }

    /// Saves maps: custom ones to `maps.json` in the user folder, built-in ones to
    /// `data/maps.json` when running from the project (ignored otherwise). The previous files
    /// are kept as `maps.json.bak`.
    pub fn save_all(maps: &[MapDef]) -> Result<(), String> {
        let (custom, builtin): (Vec<MapDef>, Vec<MapDef>) = maps.iter().cloned().partition(|m| m.custom);
        let dir = crate::save::user_dir().ok_or("No user folder to save maps in")?;
        Self::save_all_in(&dir, &custom)?;
        if Self::builtins_editable() && !builtin.is_empty() {
            Self::save_all_in(std::path::Path::new("data"), &builtin)?;
        }
        Ok(())
    }

    /// Like `save_all`, into another folder.
    pub fn save_all_in(dir: &std::path::Path, maps: &[MapDef]) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("maps.json");
        if path.exists() {
            let _ = std::fs::copy(&path, dir.join("maps.json.bak"));
        }
        // One field per line in a fixed order, arrays inline: easy to read and hand-edit.
        let j = |v: &dyn erased::Json| v.json();
        let mut out = String::from("[\n");
        for (i, m) in maps.iter().enumerate() {
            let mut fields = vec![
                format!("\"name\": {}", j(&m.name)),
                format!("\"desc\": {}", j(&m.desc)),
                format!("\"theme\": {}", j(&m.theme)),
                format!("\"w\": {}, \"h\": {}", m.w, m.h),
                format!("\"waypoints\": {}", j(&m.waypoints)),
                format!("\"walls\": {}", j(&m.walls)),
                format!("\"wall_style\": {}", j(&m.wall_style)),
            ];
            if m.custom {
                fields.push("\"custom\": true".into());
            }
            out.push_str("  {\n    ");
            out.push_str(&fields.join(",\n    "));
            out.push_str(if i + 1 < maps.len() { "\n  },\n" } else { "\n  }\n" });
        }
        out.push_str("]\n");
        // Temp file plus rename, like save.json, so a crash mid-write can't leave half a file.
        let tmp = dir.join("maps.json.tmp");
        std::fs::write(&tmp, out).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Checks that a map is playable: returns a reason if not.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("Give the map a name".into());
        }
        if !(4..=200).contains(&self.w) || !(4..=200).contains(&self.h) {
            return Some("The map size is out of range".into());
        }
        if self.waypoints.len() < 2 {
            return Some("Place at least a start and an exit checkpoint".into());
        }
        for &(x, y) in &self.waypoints {
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                return Some("A checkpoint is outside the map".into());
            }
            if self.is_wall(x, y) {
                return Some("A checkpoint is inside a wall".into());
            }
        }
        if crate::path::full_route(self.w, self.h, &self.waypoints, &|x, y| self.is_wall(x, y)).is_none() {
            return Some("The checkpoints aren't connected: open a path between them".into());
        }
        None
    }

    /// Loads the built-in maps (`data/maps.json` in the project, else the built-in copy),
    /// followed by the custom maps from the user folder.
    pub fn load_all() -> (Vec<MapDef>, Option<String>) {
        let embedded = || serde_json::from_str::<Vec<MapDef>>(EMBEDDED_MAPS).expect("embedded maps.json is invalid");
        let (mut maps, mut err) = match std::fs::read_to_string(DEV_MAPS) {
            Ok(text) => match serde_json::from_str::<Vec<MapDef>>(&text) {
                Ok(m) if !m.is_empty() => (m, None),
                Ok(_) => (embedded(), Some("maps.json is empty, using defaults".into())),
                Err(e) => (embedded(), Some(format!("maps.json error, using defaults: {e}"))),
            },
            Err(_) => (embedded(), None),
        };
        if let Some(dir) = crate::save::user_dir()
            && let Ok(text) = std::fs::read_to_string(dir.join("maps.json"))
        {
            match serde_json::from_str::<Vec<MapDef>>(&text) {
                Ok(user) => {
                    for mut m in user {
                        m.custom = true;
                        // A hand-edited map that can't be played would crash when started.
                        if let Some(p) = m.problem() {
                            err = Some(format!("Custom map '{}' was skipped: {p}", m.name));
                            continue;
                        }
                        if !maps.iter().any(|o| o.name == m.name) {
                            maps.push(m);
                        }
                    }
                }
                Err(e) => err = Some(format!("Your custom maps couldn't be read: {e}")),
            }
        }
        (maps, err)
    }

    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        self.walls.iter().any(|r| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3])
    }
}

fn one() -> f32 {
    1.0
}

/// Stats shared by basic gems and special towers. Every effect field is optional in
/// the JSON; zero/false means the tower doesn't have that effect.
#[derive(Deserialize, Clone)]
pub struct TowerDef {
    pub name: String,
    pub color: [u8; 3],
    pub damage: f32,
    pub cooldown: f32,
    pub range: f32,
    /// Splash radius (cells). Splash hits take a fraction of the damage.
    #[serde(default)]
    pub splash: f32,
    /// Slow fraction (0.25 = 25% slower) for a couple of seconds.
    #[serde(default)]
    pub slow: f32,
    /// Poison damage per second (ignores armor).
    #[serde(default)]
    pub poison: f32,
    /// Number of extra targets lightning jumps to.
    #[serde(default)]
    pub chain: f32,
    /// Critical strike chance.
    #[serde(default)]
    pub crit: f32,
    /// Ignores armor.
    #[serde(default)]
    pub pierce: bool,
    /// Temporarily reduces target armor by this much.
    #[serde(default)]
    pub shred: f32,
    /// Damage bonus granted to other towers nearby (0.25 = +25%).
    #[serde(default)]
    pub aura: f32,
    /// Damage multiplier against flying enemies.
    #[serde(default = "one")]
    pub air_mult: f32,
    /// Can't attack flying enemies.
    #[serde(default)]
    pub ground_only: bool,
    /// Reveals invisible enemies within its range (for every tower).
    #[serde(default)]
    pub detect: bool,
    /// Sets the ground on fire where it hits: damage per second to ground enemies standing in it.
    #[serde(default)]
    pub burn: f32,
    /// Extra gold for each enemy this tower finishes off.
    #[serde(default)]
    pub bounty: f32,
    /// Damage bonus per road cell in range (0.05 = +5% each): rewards a tower set where the
    /// maze winds past it.
    #[serde(default)]
    pub road: f32,
    /// Damage bonus per kill (0.01 = +1% each), up to `game::GROWTH_CAP`.
    #[serde(default)]
    pub growth: f32,
    pub detail: String,
    /// Specials only: ingredients as (gem or special name, tier index; ignored for specials).
    #[serde(default)]
    pub recipe: Vec<(String, usize)>,
    /// Specials made from another special.
    #[serde(skip)]
    pub ascended: bool,
}

/// One recipe ingredient.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ing {
    /// A gem of this type and tier.
    Gem(usize, usize),
    /// A special tower of this kind (any level).
    Special(usize),
}

#[derive(Deserialize, Clone)]
pub struct WaveKind {
    pub name: String,
    /// Which creature model to use (see `model_for` in the game's `creatures.rs`).
    #[serde(default)]
    pub look: String,
    pub color: [u8; 3],
    pub count: u32,
    pub hp_mult: f32,
    pub speed_mult: f32,
    pub armor: f32,
    /// Visual radius in cells.
    pub size: f32,
    #[serde(default)]
    pub air: bool,
    #[serde(default)]
    pub boss: bool,
    /// Lives lost if one gets through (bosses use the difficulty's boss_lives instead).
    #[serde(default = "one_life")]
    pub lives: i32,
    /// Short description of special abilities, shown in the wave preview.
    #[serde(default)]
    pub desc: String,
    /// What works against it, for the Bestiary and the card when it first comes.
    #[serde(default)]
    pub tip: String,
    #[serde(default)]
    pub unslowable: bool,
    /// Fraction of max HP regenerated per second.
    #[serde(default)]
    pub regen: f32,
    /// On death, splits into `split_count` enemies of this kind.
    #[serde(default)]
    pub split_into: Option<String>,
    #[serde(default)]
    pub split_count: u32,
    #[serde(skip)]
    pub split_kind: Option<usize>,
    /// Can only be targeted when revealed by a detector tower (or right next to a tower).
    #[serde(default)]
    pub invisible: bool,
    /// Heals other enemies within `HEAL_RANGE` by this fraction of their max HP per second.
    #[serde(default)]
    pub heal: f32,
    /// Shield worth this fraction of max HP; absorbs damage first and recharges when unhit.
    #[serde(default)]
    pub shield: f32,
    /// Speed multiplier during periodic sprints (0 = never sprints).
    #[serde(default)]
    pub sprint: f32,
    /// Immune to slows, poison and armor shred.
    #[serde(default)]
    pub immune: bool,
    /// A stronger take on a familiar enemy (the long game): drawn with a glowing aura.
    #[serde(default)]
    pub elite: bool,
    /// The first time it dies it rises again with this fraction of its max HP.
    #[serde(default)]
    pub revive: f32,
    /// When struck, vanishes and reappears this many cells further along its path (at most
    /// once every `BLINK_COOLDOWN` seconds).
    #[serde(default)]
    pub blink: f32,
    /// Calls up `summon_count` enemies of this kind every `summon_every` seconds, and/or each
    /// time it loses another 1/`summon_steps` of its HP.
    #[serde(default)]
    pub summon: Option<String>,
    #[serde(default)]
    pub summon_count: u32,
    #[serde(default)]
    pub summon_every: f32,
    #[serde(default)]
    pub summon_steps: u32,
    #[serde(skip)]
    pub summon_kind: Option<usize>,
    /// Other enemies within `RALLY_RANGE` move this much faster (0.3 = 30%).
    #[serde(default)]
    pub rally: f32,
}

#[derive(Deserialize, Clone)]
pub struct Difficulty {
    pub name: String,
    pub desc: String,
    /// HP multiplier per wave, early in a run.
    pub hp_growth: f32,
    /// HP multiplier per wave once the curve has eased (see `WaveDefs::ease_from`). Defaults to
    /// `hp_growth` (no easing).
    #[serde(default)]
    pub hp_growth_late: Option<f32>,
    pub lives: i32,
    pub boss_lives: i32,
    pub gold_mult: f32,
}

fn one_life() -> i32 {
    1
}

#[derive(Deserialize, Clone)]
pub struct WaveDefs {
    pub base_hp: f32,
    pub armor_per_waves: u32,
    pub base_speed: f32,
    pub base_gold: f32,
    pub gold_per_wave: f32,
    pub wave_bonus: u32,
    pub spawn_interval: f32,
    pub kinds: Vec<WaveKind>,
    /// Which kind (by name) each wave uses. Its length is the number of waves.
    pub sequence: Vec<String>,
    /// Waves after `sequence` in longer runs (wave 21 onward), in order.
    #[serde(default)]
    pub long_sequence: Vec<String>,
    /// Waves after `long_sequence` in the longest runs (wave 41 onward), in order. Each wave is
    /// a mix of kinds with a count each; the first is the wave's lead (what the forecast, boss
    /// checks and the spawn pace go by). Absent: no such waves.
    #[serde(default)]
    pub late_sequence: Vec<Vec<MixPart>>,
    /// Endless mode: waves after the run's last wave cycle through this list.
    pub endless_sequence: Vec<String>,
    /// Run lengths offered on the title screen. The first is the default.
    #[serde(default)]
    pub lengths: Vec<u32>,
    #[serde(default)]
    pub blitz_sequence: Vec<String>,
    #[serde(default)]
    pub rush: Option<Rush>,
    /// 0-based wave where HP growth starts easing from `hp_growth` toward `hp_growth_late`...
    #[serde(default)]
    pub ease_from: u32,
    /// ...reaching it this many waves later.
    #[serde(default = "one_wave")]
    pub ease_waves: u32,
}

/// One kind in a mixed wave: how many of it spawn (before mutators).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixPart {
    pub kind: String,
    pub count: u32,
}

fn one_wave() -> u32 {
    1
}

#[derive(Deserialize, Clone)]
pub struct Balance {
    pub difficulties: Vec<Difficulty>,
    pub start_gold: u32,
    pub gems_per_round: usize,
    pub rock_removal_cost: u32,
    pub tier_names: Vec<String>,
    pub tier_damage_mult: Vec<f32>,
    pub range_per_rank: f32,
    pub luck_costs: Vec<u32>,
    /// Emergency powers (Starfall, Frost, Revealing Light, Skyhook, in that order): the price
    /// is `base + per_wave × wave number`.
    #[serde(default = "default_power_costs")]
    pub power_costs: Vec<PowerCost>,
    pub luck_odds: Vec<Vec<u32>>,
    pub gems: Vec<TowerDef>,
    pub specials: Vec<TowerDef>,
    pub special_level_mult: Vec<f32>,
    pub special_upgrade_costs: Vec<u32>,
    /// Refining a placed gem one quality up: the cost to reach each quality after the first
    /// (empty: no refining).
    #[serde(default)]
    pub refine_costs: Vec<u32>,
    /// Recutting a placed gem one quality down (for recipes that need a lower quality).
    #[serde(default = "default_recut_cost")]
    pub recut_cost: u32,
    pub waves: WaveDefs,

    /// Resolved from the JSON names at load time.
    #[serde(skip)]
    pub recipes: Vec<Vec<Ing>>,
    #[serde(skip)]
    pub wave_kinds: Vec<usize>,
    #[serde(skip)]
    pub blitz_kinds: Vec<usize>,
    #[serde(skip)]
    pub long_kinds: Vec<usize>,
    #[serde(skip)]
    pub endless_kinds: Vec<usize>,
    /// `late_sequence` resolved: (kind, count) per part.
    #[serde(skip)]
    pub late_kinds: Vec<Vec<(usize, u32)>>,
}

pub const BLITZ: u32 = 10;
/// The length that stands for a Boss Rush: one wave for each of the seven bosses.
pub const RUSH: u32 = 7;

/// Boss Rush: rounds to build in, then one boss after another.
#[derive(Deserialize, Clone)]
pub struct Rush {
    /// The bosses in order.
    pub sequence: Vec<String>,
    /// Which wave of a normal run each boss is as strong as (counted from 1).
    pub strength: Vec<u32>,
    /// Rounds to build in before the first boss, on top of its own.
    pub prelude: u32,
    /// The same between two bosses.
    pub between: u32,
    /// Extra gold at the start, and for every boss.
    pub gold: u32,
    pub purse: u32,
    /// Enemy health on each difficulty, as a share of the normal rules' (1 where missing).
    #[serde(default)]
    pub health: Vec<f32>,
    #[serde(skip)]
    pub kinds: Vec<usize>,
}

impl Balance {
    pub fn load() -> (Balance, Option<String>) {
        match std::fs::read_to_string("data/balance.json") {
            Ok(text) => match Self::parse(&text) {
                Ok(b) => (b, None),
                Err(e) => (Self::embedded(), Some(format!("balance.json error, using defaults: {e}"))),
            },
            Err(_) => (Self::embedded(), None),
        }
    }

    fn embedded() -> Balance {
        Self::parse(EMBEDDED).expect("embedded balance.json is invalid")
    }

    fn parse(text: &str) -> Result<Balance, String> {
        let mut b: Balance = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let gem_idx = |n: &str| b.gems.iter().position(|g| g.name == n);
        let special_idx = |n: &str| b.specials.iter().position(|g| g.name == n);
        let mut recipes = Vec::new();
        for (si, s) in b.specials.iter().enumerate() {
            let mut r = Vec::new();
            for (name, tier) in &s.recipe {
                if let Some(g) = gem_idx(name) {
                    if *tier >= b.tier_names.len() {
                        return Err(format!("{}: tier {tier} out of range", s.name));
                    }
                    r.push(Ing::Gem(g, *tier));
                } else if let Some(sp) = special_idx(name).filter(|&sp| sp != si) {
                    r.push(Ing::Special(sp));
                } else {
                    return Err(format!("{}: unknown ingredient '{name}'", s.name));
                }
            }
            if r.is_empty() {
                return Err(format!("{}: empty recipe", s.name));
            }
            recipes.push(r);
        }
        for (s, r) in b.specials.iter_mut().zip(&recipes) {
            s.ascended = r.iter().any(|i| matches!(i, Ing::Special(_)));
        }
        b.recipes = recipes;
        let kinds = &b.waves.kinds;
        let kind_idx = |name: &str| kinds.iter().position(|k| k.name == name).ok_or(format!("unknown wave kind '{name}'"));
        b.blitz_kinds = b.waves.blitz_sequence.iter().map(|n| kind_idx(n)).collect::<Result<_, _>>()?;
        let rush_kinds = b.waves.rush.iter().flat_map(|r| &r.sequence).map(|n| kind_idx(n)).collect::<Result<Vec<_>, _>>()?;
        b.wave_kinds = b.waves.sequence.iter().map(|n| kind_idx(n)).collect::<Result<_, _>>()?;
        b.long_kinds = b.waves.long_sequence.iter().map(|n| kind_idx(n)).collect::<Result<_, _>>()?;
        b.endless_kinds = b.waves.endless_sequence.iter().map(|n| kind_idx(n)).collect::<Result<_, _>>()?;
        b.late_kinds = b
            .waves
            .late_sequence
            .iter()
            .map(|w| w.iter().map(|p| kind_idx(&p.kind).map(|k| (k, p.count))).collect::<Result<Vec<_>, _>>())
            .collect::<Result<_, _>>()?;
        if b.late_kinds.iter().any(|w| w.is_empty() || w.iter().any(|&(_, c)| c == 0)) {
            return Err("every late wave needs at least one kind, each with a count above 0".into());
        }
        let splits: Vec<Option<usize>> =
            kinds.iter().map(|k| k.split_into.as_deref().map(kind_idx).transpose()).collect::<Result<_, _>>()?;
        let summons: Vec<Option<usize>> =
            kinds.iter().map(|k| k.summon.as_deref().map(kind_idx).transpose()).collect::<Result<_, _>>()?;
        // Children walk on from their parent's spot in its path (route for ground enemies,
        // checkpoints for flyers), so they must travel the same way.
        for (k, child) in kinds.iter().zip(splits.iter().zip(&summons)).flat_map(|(k, (s, m))| [(k, s), (k, m)]) {
            if let Some(c) = child.map(|c| &kinds[c])
                && c.air != k.air
            {
                return Err(format!("{}: spawns {}, which must fly too, or walk too", k.name, c.name));
            }
        }
        for ((k, s), m) in b.waves.kinds.iter_mut().zip(splits).zip(summons) {
            k.split_kind = s;
            k.summon_kind = m;
            if k.summon_kind.is_some() && ((k.summon_every <= 0.0 && k.summon_steps < 2) || k.summon_count == 0) {
                return Err(format!("{}: a summoner needs summon_count and summon_every or summon_steps", k.name));
            }
        }
        if let Some(r) = &mut b.waves.rush {
            r.kinds = rush_kinds;
            if r.kinds.len() != RUSH as usize || r.strength.len() != r.kinds.len() || r.strength.contains(&0) || !r.strength.is_sorted() {
                return Err(format!("rush needs {RUSH} bosses and the strength of each, from 1 up, in order"));
            }
            if r.health.iter().any(|h| !(0.1..=10.0).contains(h)) {
                return Err("rush health must be between 0.1 and 10".into());
            }
        }
        if b.difficulties.is_empty() || b.wave_kinds.is_empty() || b.endless_kinds.is_empty() {
            return Err("need at least one difficulty, wave and endless wave".into());
        }
        if b.tier_names.len() != b.tier_damage_mult.len() || b.tier_names.is_empty() {
            return Err("tier_names and tier_damage_mult need one entry per tier".into());
        }
        if b.special_level_mult.len() != b.special_upgrade_costs.len() + 1 {
            return Err("special_level_mult needs one more entry than special_upgrade_costs".into());
        }
        if !b.refine_costs.is_empty() && b.refine_costs.len() + 1 != b.tier_names.len() {
            return Err("refine_costs needs one entry per quality after the first".into());
        }
        if b.luck_odds.len() != b.luck_costs.len() + 1 || b.luck_odds.iter().any(|o| o.iter().sum::<u32>() == 0) {
            return Err("luck_odds needs one non-zero row more than luck_costs".into());
        }
        if b.gems.is_empty() || b.gems_per_round == 0 {
            return Err("need at least one gem and gems_per_round > 0".into());
        }
        let most = (b.wave_kinds.len() + b.long_kinds.len() + b.late_kinds.len()) as u32;
        if b.waves.lengths.is_empty() {
            b.waves.lengths = vec![b.wave_kinds.len() as u32];
        }
        if b.waves.lengths.contains(&BLITZ) && (b.blitz_kinds.len() != BLITZ as usize
            || ![4, 9].iter().all(|&i| b.waves.kinds[b.blitz_kinds[i]].boss)) {
            return Err("Blitz requires 10 waves with bosses on waves 5 and 10".into());
        }
        if let Some(l) = b.waves.lengths.iter().find(|&&l| l != BLITZ && (l == RUSH || l < b.wave_kinds.len() as u32 || l > most)) {
            return Err(format!("run length {l} needs {} to {most} waves", b.wave_kinds.len()));
        }
        Ok(b)
    }

    pub fn max_tier(&self) -> usize {
        self.tier_damage_mult.len() - 1
    }

    /// The default run length (the first of `lengths`: the classic 20 waves).
    pub fn wave_count(&self) -> u32 {
        self.waves.lengths[0]
    }

    /// Wave kind for 0-based wave `w` in a run of `length` waves: the main sequence, then the
    /// long one, then the late mixes (a mixed wave's lead kind), then (past the run's end) the
    /// endless cycle.
    pub fn kind_for_wave(&self, w: u32, length: u32) -> usize {
        match self.mix_for_wave(w, length) {
            Some(mix) => mix[0].0,
            None => self.single_kind(w, length),
        }
    }

    /// The (kind, count) parts of a mixed wave, lead first; `None` for a one-kind wave.
    pub fn mix_for_wave(&self, w: u32, length: u32) -> Option<&[(usize, u32)]> {
        let (w, length) = (w as usize, length as usize);
        let from = self.wave_kinds.len() + self.long_kinds.len();
        (w >= from && w < length).then(|| self.late_kinds.get(w - from)).flatten().map(|v| v.as_slice())
    }

    /// Every enemy kind that shows up in 0-based wave `w`, with what splits off them or is
    /// called up by them.
    pub fn kinds_in_wave(&self, w: u32, length: u32) -> Vec<usize> {
        let mut all = match self.mix_for_wave(w, length) {
            Some(mix) => mix.iter().map(|m| m.0).collect(),
            None => vec![self.kind_for_wave(w, length)],
        };
        self.add_young(&mut all);
        all
    }

    /// Adds what splits off these kinds or is called up by them.
    pub fn add_young(&self, kinds: &mut Vec<usize>) {
        let mut i = 0;
        while i < kinds.len() {
            let k = &self.waves.kinds[kinds[i]];
            for young in [k.split_kind, k.summon_kind].into_iter().flatten() {
                if !kinds.contains(&young) {
                    kinds.push(young);
                }
            }
            i += 1;
        }
    }

    /// The Boss Rush rules, if that's what this run length stands for.
    pub fn rush(&self, length: u32) -> Option<&Rush> {
        self.waves.rush.as_ref().filter(|_| length == RUSH)
    }

    /// Whether a run can have this length.
    pub fn allows_length(&self, length: u32) -> bool {
        self.waves.lengths.contains(&length) || self.rush(length).is_some()
    }

    /// Which wave of a normal run (0-based) wave `w` is as strong as.
    pub fn strength(&self, w: u32, length: u32) -> u32 {
        match self.rush(length) {
            Some(r) => match r.strength.get(w as usize) {
                Some(s) => s - 1,
                None => r.strength.last().unwrap() + (w - length),
            },
            None => w,
        }
    }

    fn single_kind(&self, w: u32, length: u32) -> usize {
        if let Some(r) = self.rush(length) {
            return r.kinds.get(w as usize).copied().unwrap_or_else(|| self.endless_kinds[(w - length) as usize % self.endless_kinds.len()]);
        }
        let (w, length) = (w as usize, length as usize);
        if length == BLITZ as usize && !self.blitz_kinds.is_empty() {
            return self.blitz_kinds.get(w).copied().unwrap_or_else(|| self.endless_kinds[(w - length) % self.endless_kinds.len()]);
        }
        let main = self.wave_kinds.len();
        if w < main {
            self.wave_kinds[w]
        } else if w < length && w - main < self.long_kinds.len() {
            self.long_kinds[w - main]
        } else {
            // saturating: a wave inside a run but past every sequence can't underflow
            self.endless_kinds[w.saturating_sub(length.max(main)) % self.endless_kinds.len()]
        }
    }

    /// HP multiplier for 0-based wave `w` (before the enemy kind's own multiplier): grows by
    /// `hp_growth` each wave, easing to `hp_growth_late` after `ease_from`.
    pub fn hp_scale(&self, diff: usize, w: u32) -> f32 {
        let d = &self.difficulties[diff];
        let late = d.hp_growth_late.unwrap_or(d.hp_growth);
        let from = self.waves.ease_from;
        if late == d.hp_growth || w <= from {
            return d.hp_growth.powi(w as i32);
        }
        let mut s = d.hp_growth.powi(from as i32);
        let span = self.waves.ease_waves.max(1) as f32;
        for k in from + 1..=w {
            let t = ((k - from) as f32 / span).min(1.0);
            s *= d.hp_growth + (late - d.hp_growth) * t;
        }
        s
    }
}

/// Tiny helper so `save_all` can format different field types the same way.
mod erased {
    pub trait Json {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap_or_default()
        }
    }
}

fn default_recut_cost() -> u32 {
    25
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct PowerCost {
    pub base: u32,
    pub per_wave: u32,
}

fn default_power_costs() -> Vec<PowerCost> {
    [(20, 5), (15, 4), (10, 3), (15, 4)].into_iter().map(|(base, per_wave)| PowerCost { base, per_wave }).collect()
}
