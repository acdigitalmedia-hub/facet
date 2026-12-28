//! Game state and simulation. Everything here runs in fixed time steps and knows
//! nothing about drawing; positions are in grid units (cell (x,y) spans x..x+1).

pub use glam::Vec2 as GVec2;
use glam::{vec2, Vec2};

use crate::color::{Color, GOLD, GRAY};
use crate::rng as rand;

use crate::data::{Balance, Ing, MapDef, TowerDef};
use crate::path::{full_route, Cell};

mod puzzle;
pub mod trial;
mod replay;
pub use puzzle::Puzzle;
pub use replay::{Decision, Tape, Split, Replay, Playback};
pub mod expedition;
pub mod journey;
use journey::{Battle, Journal};
use expedition::{Encounter, Expedition, Relic};
pub mod album;
mod gamble;
#[cfg(test)]
mod mischief;
mod draft;
mod forecast;
mod powers;
pub use forecast::{Forecast, Gap};
pub use powers::{HOOK_DAMAGE, HOOK_SECS, Power, STARFALL_RADIUS};

pub const TICKS_PER_SECOND: u32 = 60;
pub const STEP: f32 = 1.0 / TICKS_PER_SECOND as f32;
pub const AURA_RANGE: f32 = 3.0;
/// The most a growing tower (`growth`) gains from its kills: +150%.
pub const GROWTH_CAP: f32 = 1.5;
const PROJECTILE_SPEED: f32 = 14.0;
const SLOW_DURATION: f32 = 2.0;
const POISON_DURATION: f32 = 4.0;
const SHRED_DURATION: f32 = 5.0;
const CHAIN_RANGE: f32 = 2.5;
const SPLASH_FRACTION: f32 = 0.5;
const CRIT_MULT: f32 = 2.5;
const BOSS_GOLD_MULT: f32 = 10.0;
/// Menders heal allies within this distance.
pub const HEAL_RANGE: f32 = 2.5;
/// Reach of a rallying enemy's speed boost.
pub const RALLY_RANGE: f32 = 2.5;
/// Seconds between blinks.
const BLINK_COOLDOWN: f32 = 3.0;
/// Towers always see invisible enemies this close to them.
pub const SEE_NEAR: f32 = 1.6;
/// How long an invisible enemy stays visible after being revealed.
const REVEAL_LINGER: f32 = 0.6;
pub const BURN_DURATION: f32 = 3.0;
pub const BURN_RADIUS: f32 = 0.8;
/// Seconds without being hit before a shield starts recharging.
const SHIELD_DELAY: f32 = 2.5;
/// Regenerating bosses only heal after this long without taking damage (poison counts).
pub const REGEN_DELAY: f32 = 2.0;
/// Menders only heal allies that haven't been hit for this long.
pub const HEAL_DELAY: f32 = 1.0;
/// Sprint cycle: seconds between sprints, and sprint length.
const SPRINT_PERIOD: f32 = 4.0;
const SPRINT_TIME: f32 = 1.2;

/// Optional rules that change a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Mutator {
    /// Flying waves have twice as many enemies.
    DoubleFlyers,
    /// 50% more enemies, each with 25% less HP.
    Horde,
    /// Enemies have +3 armor.
    Fortified,
    /// Enemies move 20% faster.
    Haste,
    /// Rocks can't be removed.
    Bedrock,
    /// Half the lives, 30% more gold.
    Fragile,
    /// Tougher enemies, and one new gem a round can be gambled.
    HighStakes,
}

impl Mutator {
    pub const ALL: [Mutator; 7] = [Mutator::DoubleFlyers, Mutator::Horde, Mutator::Fortified, Mutator::Haste, Mutator::Bedrock, Mutator::Fragile, Mutator::HighStakes];

    pub fn name(self) -> &'static str {
        match self {
            Mutator::DoubleFlyers => "Double Flyers",
            Mutator::Horde => "Horde",
            Mutator::Fortified => "Fortified",
            Mutator::Haste => "Haste",
            Mutator::Bedrock => "Bedrock",
            Mutator::Fragile => "Fragile",
            Mutator::HighStakes => "High Stakes",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Mutator::DoubleFlyers => "Flying waves have twice as many enemies.",
            Mutator::Horde => "50% more enemies, each with 25% less HP.",
            Mutator::Fortified => "Every enemy has +3 armor.",
            Mutator::Haste => "Enemies move 20% faster.",
            Mutator::Bedrock => "Rocks can't be removed.",
            Mutator::Fragile => "Half the lives, but 30% more gold.",
            Mutator::HighStakes => "Gamble one new gem a round. Enemies have 15% more HP.",
        }
    }
}

/// A patch of burning ground.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Patch {
    pub pos: Vec2,
    pub dps: f32,
    pub t: f32,
    pub src: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Placing this round's gems.
    Build,
    /// All gems placed; pick one to keep (the rest become rocks).
    Choose,
    Wave,
    GameOver,
    Victory,
}

/// Things that happened during a step, for sound and visual effects. Positions are in grid units.
#[derive(Clone)]
pub enum Event {
    Place { pos: Vec2, gem: usize },
    Keep { pos: Vec2, color: Color },
    Combine { pos: Vec2, color: Color },
    Forge { pos: Vec2, color: Color },
    Upgrade { pos: Option<Vec2>, color: Color },
    /// Tower cell `src` fired.
    Shot { src: usize },
    Splash { pos: Vec2, color: Color, radius: f32 },
    Chain,
    Crit { pos: Vec2, color: Color },
    /// A projectile from tower cell `src` struck its target.
    Impact { pos: Vec2, src: usize },
    Death { pos: Vec2, color: Color, boss: bool, kind: usize },
    GateWarning,
    Leak { lives: i32 },
    WaveStart { boss: bool, name: String, number: u32 },
    WaveClear,
    Victory,
    Defeat,
    Error,
    RockRemoved { pos: Vec2 },
    /// A puff of magic: an enemy blinked away, rose again or was summoned.
    Puff { pos: Vec2, color: Color },
    /// An emergency power was used (Starfall's spot, for the others none).
    Power { power: Power, pos: Option<Vec2> },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Gem(usize),
    Special(usize),
}

/// Which enemy in range a tower shoots at.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, serde::Serialize, serde::Deserialize)]
pub enum Target {
    /// Furthest along the path (closest to escaping).
    #[default]
    First,
    /// Least far along.
    Last,
    /// Most HP left (bosses among their escorts, tough enemies).
    Strongest,
    /// Least HP left (finishes kills, thins out swarms).
    Weakest,
}

impl Target {
    pub const ALL: [Target; 4] = [Target::First, Target::Last, Target::Strongest, Target::Weakest];

    pub fn name(self) -> &'static str {
        match self {
            Target::First => "First",
            Target::Last => "Last",
            Target::Strongest => "Strongest",
            Target::Weakest => "Weakest",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Target::First => "The enemy furthest along the path, closest to escaping.",
            Target::Last => "The enemy least far along the path.",
            Target::Strongest => "The enemy with the most HP left: bosses, tough enemies.",
            Target::Weakest => "The enemy with the least HP left: finishes kills, thins swarms.",
        }
    }

    pub fn next(self) -> Target {
        let k = Target::ALL.iter().position(|&t| t == self).unwrap_or(0);
        Target::ALL[(k + 1) % Target::ALL.len()]
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Tower {
    pub kind: Kind,
    #[serde(default)]
    pub target: Target,
    /// Tier for gems, upgrade level for specials (both 0-based).
    pub rank: usize,
    pub cooldown: f32,
    /// Placed this round and not yet kept.
    pub fresh: bool,
    pub damage_dealt: f32,
    pub kills: u32,
    /// 1.0 right after firing, decays to 0 (for the firing pulse).
    pub flash: f32,
}

impl Tower {
    pub fn new(kind: Kind, rank: usize, fresh: bool) -> Tower {
        Tower { kind, target: Target::First, rank, cooldown: 0.0, fresh, damage_dealt: 0.0, kills: 0, flash: 0.0 }
    }
    pub fn gem(&self) -> Option<usize> {
        match self.kind {
            Kind::Gem(g) => Some(g),
            Kind::Special(_) => None,
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Occ {
    Empty,
    Rock,
    /// Permanent map terrain (cliff or lake): impassable and unbuildable.
    Wall,
    Tower(Tower),
}

/// A tower's effective numbers after tier/level scaling.
pub struct Stats {
    pub damage: f32,
    pub cooldown: f32,
    pub range: f32,
    pub splash: f32,
    pub slow: f32,
    pub poison: f32,
    pub chain: usize,
    pub crit: f32,
    pub pierce: bool,
    pub shred: f32,
    pub aura: f32,
    pub air_mult: f32,
    pub ground_only: bool,
    pub detect: bool,
    pub burn: f32,
    pub bounty: f32,
    pub road: f32,
    pub growth: f32,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Creep {
    pub id: u64,
    pub kind: usize,
    pub air: bool,
    pub boss: bool,
    pub unslowable: bool,
    pub regen: f32,
    pub lives: i32,
    pub pos: Vec2,
    /// Unit vector of the current movement direction.
    pub dir: Vec2,
    /// Seconds alive, for animation.
    pub age: f32,
    /// Index of the cell (ground: route, air: waypoints) currently being walked towards.
    pub next: usize,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub armor: f32,
    pub slow: f32,
    pub slow_t: f32,
    /// Frost and Skyhook both halve speed, independently of tower effects.
    #[serde(default)]
    pub power_slow_t: f32,
    pub poison_dps: f32,
    pub poison_t: f32,
    pub poison_src: usize,
    pub shred: f32,
    pub shred_t: f32,
    pub gold: u32,
    pub traveled: f32,
    pub last_hit: Option<usize>,
    /// Hit flash timer.
    pub flash: f32,
    pub invisible: bool,
    /// Seconds left of being visible (invisible enemies only).
    pub revealed: f32,
    pub heal: f32,
    pub shield: f32,
    pub max_shield: f32,
    /// Seconds since last hit (for shield recharge).
    pub since_hit: f32,
    pub sprint: f32,
    pub immune: bool,
    /// Skyhook: seconds of extra damage left.
    #[serde(default)]
    pub hooked: f32,
    /// Revive fraction left (0 once it has risen again).
    #[serde(default)]
    pub revive: f32,
    #[serde(default)]
    pub blink: f32,
    /// Seconds until it can blink again.
    #[serde(default)]
    pub blink_cd: f32,
    /// Struck since the last step (blinkers react to it).
    #[serde(default)]
    pub struck: bool,
    /// Seconds until the next timed summon.
    #[serde(default)]
    pub summon_t: f32,
    /// Summons made for HP lost so far.
    #[serde(default)]
    pub summoned: u32,
    #[serde(default)]
    pub rally: f32,
    #[serde(default)]
    was_revealed: bool,
}

/// Escapes in the latest wave, grouped by enemy type. Kept until the next fight.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Escape {
    pub kind: usize,
    pub count: u32,
    pub lives: i32,
    pub hp_fraction_sum: f32,
    pub unseen: u32,
    pub longest_unhit: f32,
}

impl Creep {
    pub fn effective_slow(&self) -> f32 {
        if self.power_slow_t > 0.0 { self.slow.max(0.5) } else { self.slow }
    }

    fn can_slow(&self) -> bool {
        self.hp > 0.0 && !self.unslowable && !self.immune
    }

    /// Whether towers can target this enemy right now.
    pub fn visible(&self) -> bool {
        !self.invisible || self.revealed > 0.0
    }

    /// Whether it is mid-sprint.
    pub fn sprinting(&self) -> bool {
        self.sprint > 0.0 && self.age % SPRINT_PERIOD > SPRINT_PERIOD - SPRINT_TIME
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub target: u64,
    pub src: usize,
    pub damage: f32,
    pub color: Color,
    pub size: f32,
}

pub enum FxKind {
    Beam(Vec2, Vec2),
    Ring(Vec2, f32),
    Text(Vec2, String),
}

pub struct Fx {
    pub kind: FxKind,
    pub color: Color,
    pub t: f32,
    pub life: f32,
}

pub struct WaveInfo {
    pub name: String,
    pub count: u32,
    pub hp: f32,
    pub speed: f32,
    pub armor: f32,
    pub gold: u32,
    pub air: bool,
    pub boss: bool,
    pub elite: bool,
    pub desc: String,
}

/// Tower positions are fixed during combat. Cache only data that changes with
/// placement or quality. Cooldowns, targeting and kill bonuses stay live.
struct WaveTowers {
    shots: Vec<(usize, f32)>,
    sight: Vec<(Vec2, f32)>,
}

impl WaveTowers {
    fn new(g: &Game) -> Self {
        let mut shots = Vec::new();
        let mut sight = Vec::new();
        let mut auras = Vec::new();
        for (i, cell) in g.grid.iter().enumerate() {
            let Occ::Tower(t) = cell else { continue };
            let stats = g.stats(t);
            let pos = g.center(i);
            shots.push((i, 0.0));
            sight.push((pos, stats.sight_range()));
            if stats.aura > 0.0 {
                auras.push((i, pos, stats.aura));
            }
        }
        for (i, bonus) in &mut shots {
            for &(other, pos, aura) in &auras {
                if *i != other && pos.distance(g.center(*i)) <= AURA_RANGE {
                    *bonus += aura;
                }
            }
        }
        Self { shots, sight }
    }
}

impl Stats {
    /// Even a non-detector can reveal enemies immediately beside it.
    pub fn sight_range(&self) -> f32 {
        if self.detect { self.range.max(SEE_NEAR) } else { SEE_NEAR }
    }
}

/// Serializable for saved runs. The balance isn't saved: [`Game::rebind`] puts the current one
/// back (and checks the saved run still fits it). Effects and pending events aren't saved.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Game {
    #[serde(skip, default = "placeholder_balance")]
    pub bal: Balance,
    pub map: MapDef,
    /// Index into `bal.difficulties`.
    pub diff: usize,
    /// Playing past the main waves.
    pub endless: bool,
    /// Waves in this run before victory (endless can continue after).
    #[serde(default = "classic_length")]
    pub length: u32,
    pub phase: Phase,
    pub grid: Vec<Occ>,
    pub route: Vec<Cell>,
    pub creeps: Vec<Creep>,
    pub projectiles: Vec<Projectile>,
    #[serde(skip)]
    pub fx: Vec<Fx>,
    pub lives: i32,
    pub gold: u32,
    pub luck: usize,
    /// 0-based index of the current (or next) wave.
    pub wave: u32,
    /// Cells holding this round's fresh gems, in placement order.
    pub placed: Vec<usize>,
    /// Selected cell (a tower or a rock).
    pub selected: Option<usize>,
    pub total_kills: u32,
    #[serde(skip)]
    pub message: Option<(String, f32)>,
    /// Bumped whenever the board layout changes.
    pub rev: u64,
    /// Events since the last drain (sound/visual effects).
    #[serde(skip)]
    pub events: Vec<Event>,
    /// Burning ground.
    pub patches: Vec<Patch>,
    pub mutators: Vec<Mutator>,
    /// Gem rolls come from this stream (part of a saved run, so quitting and resuming can't
    /// re-roll anything). Seeded runs (daily challenge) give every player the same gems.
    roll_state: Option<u64>,
    /// Original seed, separate from the advancing random stream. Absent on older runs.
    #[serde(default)]
    pub run_seed: Option<u64>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub draft_pick: usize,
    #[serde(default)]
    pub puzzle: Option<Puzzle>,
    /// A Maze Trial: rocks only, no waves.
    #[serde(skip)]
    pub trial: Option<trial::Trial>,
    #[serde(default)]
    pub expedition: Option<Expedition>,
    #[serde(default)]
    pub tape: Option<Tape>,
    #[serde(default)]
    pub history: Vec<Split>,
    #[serde(default)]
    pub ghost: Vec<Split>,
    #[serde(skip)]
    pub playback: Option<Playback>,
    #[serde(default)]
    pub pinned: Option<usize>,
    /// Combat randomness (crits, spawn jitter), separate from the gem rolls so that a run with
    /// the same seed and the same moves plays out the same way.
    #[serde(default = "default_sim_state")]
    sim_state: u64,
    spawn_left: u32,
    spawn_t: f32,
    next_id: u64,
    /// Rounds still to come before the next wave, on top of its own (Boss Rush).
    #[serde(default)]
    pub quiet: u32,
    /// The board round by round, for the time-lapse at the end.
    #[serde(default)]
    album: Vec<album::Page>,
    /// This round's gamble has been taken (High Stakes).
    #[serde(default)]
    pub gambled: bool,
    /// Build phase only: no empty cell can take a gem (see [`Game::skip_round`]).
    #[serde(default)]
    pub no_room: bool,
    /// Counts for achievements (saved with the run).
    #[serde(default)]
    pub stats: RunStats,
    /// How the race is ranked, when racing (rivals get a copy).
    #[serde(default)]
    pub contest: Contest,
    /// Building is on hold (a paused Race: no planning on a stopped clock).
    #[serde(skip)]
    pub hold: bool,
    /// Emergency powers used this wave (by `Power::index`).
    #[serde(default)]
    pub powers_used: Vec<bool>,
    /// Revealing Light is on for this wave.
    #[serde(default)]
    pub light: bool,
    /// Skyhook: seconds left in which arriving flyers get hooked too.
    #[serde(default)]
    pub hook_t: f32,
    #[serde(default)]
    pub escapes: Vec<Escape>,
    #[serde(default)]
    gate_warned: bool,
    #[serde(skip)]
    wave_towers: Option<WaveTowers>,
}

/// What the player did this run, for achievements.
#[derive(Clone, Copy, Default, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RunStats {
    pub rocks_removed: u32,
    pub forged: u32,
    /// Combines of four matching gems (two qualities at once).
    pub four_kinds: u32,
    /// Lives lost so far.
    pub lives_lost: i32,
    /// Seconds into the current wave (on a lost run: how long the last wave was held).
    pub wave_time: f32,
    /// Damage dealt by all towers this run (including towers since combined away).
    pub damage: f64,
    /// Excess damage on killing blows, excluded from damage shares.
    pub overkill: f64,
    /// Retain the largest individual contribution after its tower is used in a recipe.
    pub best_ingredient_damage: f32,
    /// Gems refined, and recut.
    pub refined: u32,
    pub recut: u32,
    /// Recuts that made a recipe ready.
    pub recut_ready: u32,
    /// Emergency powers used.
    pub powers: u32,
    /// Older runs have no spending history, so cannot compete for the efficiency award.
    pub gold_spent: Option<u32>,
    /// Game seconds since the run began (building and waves; not after it's over). Races
    /// are timed on it.
    /// (f64: summed 60 times a second for an hour, an f32 would drift by seconds.)
    pub clock: f64,
    /// Game seconds spent building and choosing.
    pub build_time: f64,
    /// The clock when the run's last wave was cleared.
    pub finish: Option<f64>,
}

impl RunStats {
    /// Race time: the finish plus [`LIFE_PENALTY`] per life lost.
    pub fn race_time(&self) -> Option<f32> {
        self.finish.map(|f| f as f32 + self.lives_lost as f32 * LIFE_PENALTY)
    }
}

/// Race: seconds added to a finish time for every life lost.
pub const LIFE_PENALTY: f32 = 5.0;

/// "12:05" (minutes and seconds).
pub fn clock_text(secs: f32) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// How a race is ranked (see `race::standings`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Contest {
    /// Clear all waves, then compare lives left, powers used and combat time.
    #[default]
    Showdown,
    /// Play on into endless until one board is left.
    LastStanding,
    /// First to clear every wave, on one shared clock (lives lost add time). Nobody waits
    /// for anybody.
    Race,
}

impl Contest {
    pub const ALL: [Contest; 3] = [Contest::Showdown, Contest::LastStanding, Contest::Race];

    pub fn name(self) -> &'static str {
        match self {
            Contest::Showdown => "Showdown",
            Contest::LastStanding => "Last One Standing",
            Contest::Race => "Race",
        }
    }
}

fn default_sim_state() -> u64 {
    0x2545_F491_4F6C_DD1D
}

fn classic_length() -> u32 {
    20
}

fn placeholder_balance() -> Balance {
    Balance::load().0
}

pub fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba(c[0], c[1], c[2], 255)
}

impl Game {
    pub fn new(bal: Balance, map: MapDef, diff: usize) -> Game {
        let length = bal.wave_count();
        Game::with_options(bal, map, diff, length, Vec::new(), None)
    }

    /// A game of `length` waves with mutators and (for seeded runs) a fixed gem-roll seed.
    pub fn with_options(bal: Balance, map: MapDef, diff: usize, length: u32, mutators: Vec<Mutator>, seed: Option<u64>) -> Game {
        let diff = diff.min(bal.difficulties.len() - 1);
        let length = if bal.allows_length(length) { length } else { bal.wave_count() };
        let n = (map.w * map.h) as usize;
        let mut grid = vec![Occ::Empty; n];
        for y in 0..map.h {
            for x in 0..map.w {
                if map.is_wall(x, y) && !map.waypoints.contains(&(x, y)) {
                    grid[(y * map.w + x) as usize] = Occ::Wall;
                }
            }
        }
        let seed = seed.unwrap_or_else(|| rand::gen_range(1u32, u32::MAX) as u64 * 0x1_0000_0001);
        let mut g = Game {
            map,
            phase: Phase::Build,
            grid,
            route: Vec::new(),
            creeps: Vec::new(),
            projectiles: Vec::new(),
            fx: Vec::new(),
            lives: if mutators.contains(&Mutator::Fragile) { (bal.difficulties[diff].lives / 2).max(1) } else { bal.difficulties[diff].lives },
            diff,
            endless: false,
            length,
            gold: bal.start_gold + if length == crate::data::BLITZ { 40 } else { bal.rush(length).map_or(0, |r| r.gold) },
            album: Vec::new(),
            gambled: false,
            quiet: bal.rush(length).map_or(0, |r| r.prelude),
            luck: usize::from(length == crate::data::BLITZ && !bal.luck_costs.is_empty()),
            wave: 0,
            placed: Vec::new(),
            selected: None,
            total_kills: 0,
            message: None,
            rev: 0,
            events: Vec::new(),
            patches: Vec::new(),
            mutators,
            run_seed: Some(seed),
            draft: false,
            draft_pick: 0,
            expedition: None,
            trial: None,
            puzzle: None, tape: None, history: Vec::new(), ghost: Vec::new(), playback: None,
            pinned: None,
            roll_state: Some(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            sim_state: 0,
            spawn_left: 0,
            spawn_t: 0.0,
            next_id: 1,
            no_room: false,
            stats: RunStats { gold_spent: Some(0), ..Default::default() },
            contest: Contest::default(),
            hold: false,
            powers_used: Vec::new(),
            light: false,
            hook_t: 0.0,
            escapes: Vec::new(),
            gate_warned: false,
            wave_towers: None,
            bal,
        };
        g.route = g.route_with(None).expect("waypoints must be connected on an empty map");
        g.sim_state = g.roll_state.unwrap_or(1).rotate_left(29) ^ 0xD1B5_4A32_D192_ED03 | 1;
        g
    }

    /// Waves in this run (before endless).
    pub fn wave_count(&self) -> u32 {
        self.length
    }

    /// Enemy kind of 0-based wave `w` in this run.
    pub fn kind_for_wave(&self, w: u32) -> usize {
        if let Some(e) = &self.expedition {
            if let Some(pack) = e.pack_wave(w, &self.bal) { return pack[0].0; }
            return self.bal.blitz_kinds[e.kind_index(w)];
        }
        self.bal.kind_for_wave(w, self.length)
    }

    pub fn has(&self, m: Mutator) -> bool {
        self.mutators.contains(&m)
    }

    /// A gem roll in [0, n): from the seeded stream if there is one.
    fn roll(&mut self, n: u32) -> u32 {
        match &mut self.roll_state {
            Some(x) => {
                *x ^= *x >> 12;
                *x ^= *x << 25;
                *x ^= *x >> 27;
                ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) % n.max(1) as u64) as u32
            }
            None => rand::gen_range(0, n.max(1)),
        }
    }

    /// Combat randomness in [lo, hi).
    fn sim_range(&mut self, lo: f32, hi: f32) -> f32 {
        let x = &mut self.sim_state;
        *x ^= *x >> 12;
        *x ^= *x << 25;
        *x ^= *x >> 27;
        let u = (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * u
    }

    // ---- Grid helpers ----

    pub fn w(&self) -> i32 {
        self.map.w
    }
    pub fn h(&self) -> i32 {
        self.map.h
    }
    pub fn idx(&self, c: Cell) -> usize {
        (c.1 * self.w() + c.0) as usize
    }
    pub fn cell_of(&self, i: usize) -> Cell {
        (i as i32 % self.w(), i as i32 / self.w())
    }
    pub fn center(&self, i: usize) -> Vec2 {
        let c = self.cell_of(i);
        vec2(c.0 as f32 + 0.5, c.1 as f32 + 0.5)
    }
    pub fn in_bounds(&self, c: Cell) -> bool {
        c.0 >= 0 && c.1 >= 0 && c.0 < self.w() && c.1 < self.h()
    }
    pub fn is_waypoint(&self, c: Cell) -> bool {
        self.map.waypoints.contains(&c)
    }
    pub fn tower(&self, i: usize) -> Option<&Tower> {
        match &self.grid[i] {
            Occ::Tower(t) => Some(t),
            _ => None,
        }
    }
    pub fn is_rock(&self, i: usize) -> bool {
        matches!(self.grid[i], Occ::Rock)
    }
    fn between_waves(&self) -> bool {
        matches!(self.phase, Phase::Build | Phase::Choose)
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), 2.5));
    }

    /// After loading a saved run: attach the current balance and check that everything in the
    /// run still exists in it (a newer version might have removed something).
    pub fn rebind(&mut self, bal: Balance) -> Result<(), String> {
        if self.puzzle.is_some() {
            return Err("puzzles restart from their scenario code".into());
        }
        if let Some(e) = &self.expedition
            && (!e.valid(self) || bal.blitz_kinds.len() != 10 || self.luck >= bal.luck_odds.len())
        {
            return Err("the saved expedition is incompatible".into());
        }
        let max = bal.max_tier();
        for o in &self.grid {
            if let Occ::Tower(t) = o {
                let ok = match t.kind {
                    Kind::Gem(g) => g < bal.gems.len() && t.rank <= max,
                    Kind::Special(s) => s < bal.specials.len(),
                };
                if !ok {
                    return Err("a tower in the saved run no longer exists".into());
                }
            }
        }
        if self.creeps.iter().any(|c| c.kind >= bal.waves.kinds.len()) || self.diff >= bal.difficulties.len() || (self.expedition.is_none() && !bal.allows_length(self.length)) {
            return Err("the saved run doesn't fit this version".into());
        }
        if self.draft && self.run_seed.is_none() {
            return Err("the saved draft has no seed".into());
        }
        self.draft_pick = self.draft_pick.min(2);
        self.pinned = self.pinned.filter(|&r| r < bal.recipes.len());
        self.escapes.retain(|e| e.kind < bal.waves.kinds.len() && e.count > 0);
        if self.grid.len() != (self.map.w * self.map.h) as usize {
            return Err("the saved map is damaged".into());
        }
        // Cell indexes kept in the run must point into the grid (an edited or cut-off file
        // could otherwise panic on indexing later).
        let n = self.grid.len();
        let bad_cell = self.selected.is_some_and(|i| i >= n)
            || self.placed.iter().any(|&i| i >= n)
            || self.projectiles.iter().any(|p| p.src >= n)
            || self.creeps.iter().any(|c| c.poison_src >= n || c.last_hit.is_some_and(|i| i >= n));
        if bad_cell {
            return Err("the saved run points outside its map".into());
        }
        self.wave_towers = None;
        self.bal = bal;
        self.route = self.route_with(None).ok_or("the saved maze is blocked")?;
        self.rev += 1;
        Ok(())
    }

    // ---- Tower info ----

    pub fn def(&self, kind: Kind) -> &TowerDef {
        match kind {
            Kind::Gem(g) => &self.bal.gems[g],
            Kind::Special(s) => &self.bal.specials[s],
        }
    }

    pub fn color(&self, kind: Kind) -> Color {
        rgb(self.def(kind).color)
    }

    pub fn tower_name(&self, t: &Tower) -> String {
        match t.kind {
            Kind::Gem(g) => format!("{} {}", self.bal.tier_names[t.rank], self.bal.gems[g].name),
            Kind::Special(s) => format!("{} Lv {}", self.bal.specials[s].name, t.rank + 1),
        }
    }

    pub fn stats(&self, t: &Tower) -> Stats {
        let d = self.def(t.kind);
        let mult = match t.kind {
            Kind::Gem(_) => self.bal.tier_damage_mult[t.rank],
            Kind::Special(_) => self.bal.special_level_mult[t.rank],
        };
        let bounty = d.bounty * mult.sqrt();
        let mult = if let Some(e) = &self.expedition {
            let diamond = if e.relics.contains(&Relic::Diamond) { 1.3 } else { 1.0 };
            mult * diamond * if e.sharpened { 1.15 } else { 1.0 }
        } else { mult };
        let r = t.rank as f32;
        let scaled = |base: f32, per: f32| if base > 0.0 { base + per * r } else { 0.0 };
        Stats {
            damage: d.damage * mult,
            cooldown: d.cooldown,
            range: d.range + self.bal.range_per_rank * r,
            splash: scaled(d.splash, 0.15),
            slow: if d.slow > 0.0 && self.has_relic(Relic::Heart) {
                (scaled(d.slow, 0.07) + 0.15).min(0.8)
            } else { scaled(d.slow, 0.07).min(0.7) },
            poison: d.poison * mult,
            chain: scaled(d.chain, 1.0) as usize,
            crit: scaled(d.crit, 0.05).min(0.6),
            pierce: d.pierce,
            shred: scaled(d.shred, 1.0),
            aura: scaled(d.aura, 0.1),
            air_mult: d.air_mult,
            ground_only: d.ground_only,
            detect: d.detect,
            burn: d.burn * mult,
            bounty,
            road: d.road,
            growth: d.growth,
        }
    }

    /// Road cells within `range` of tower cell `i`.
    pub fn road_in_range(&self, i: usize, range: f32) -> usize {
        let c = self.center(i);
        self.route.iter().filter(|&&q| self.center(self.idx(q)).distance(c) <= range).count()
    }

    /// The damage multiplier tower `i` earns from where it stands (road in range) and what it
    /// has done (kills); 1.0 for most towers.
    pub fn earned_mult(&self, i: usize) -> f32 {
        let Some(t) = self.tower(i) else { return 1.0 };
        let s = self.stats(t);
        let mut m = 1.0;
        if s.road > 0.0 {
            m += s.road * self.road_in_range(i, s.range) as f32;
        }
        if s.growth > 0.0 {
            m += (s.growth * t.kills as f32).min(GROWTH_CAP);
        }
        m
    }

    /// Total aura damage bonus that tower `i` receives from other towers.
    pub fn aura_bonus(&self, i: usize) -> f32 {
        let p = self.center(i);
        let mut bonus = 0.0;
        for (j, o) in self.grid.iter().enumerate() {
            if let Occ::Tower(t) = o {
                if j != i && self.def(t.kind).aura > 0.0 && self.center(j).distance(p) <= AURA_RANGE {
                    bonus += self.stats(t).aura;
                }
            }
        }
        bonus
    }

    // ---- Paths ----

    /// Route through all waypoints, optionally pretending `extra` is also blocked.
    pub fn route_with(&self, extra: Option<usize>) -> Option<Vec<Cell>> {
        let w = self.w();
        let blocked = |x: i32, y: i32| {
            let i = (y * w + x) as usize;
            Some(i) == extra || !matches!(self.grid[i], Occ::Empty)
        };
        full_route(w, self.h(), &self.map.waypoints, &blocked)
    }

    /// The enemies' route with everything on the board and the planned cells built, if there is one.
    pub fn plan_route(&self, planned: &dyn Fn(usize) -> bool) -> Option<Vec<Cell>> {
        let w = self.w();
        let blocked = |x: i32, y: i32| {
            let i = (y * w + x) as usize;
            planned(i) || !matches!(self.grid[i], Occ::Empty)
        };
        full_route(w, self.h(), &self.map.waypoints, &blocked)
    }

    /// The enemies' route on the bare map (only fixed walls), in cells: the shortest the
    /// path can be. How much longer your maze makes it is the maze's worth.
    pub fn bare_route_len(&self) -> usize {
        let w = self.w();
        let blocked = |x: i32, y: i32| matches!(self.grid[(y * w + x) as usize], Occ::Wall);
        full_route(w, self.h(), &self.map.waypoints, &blocked).map_or(0, |r| r.len())
    }

    fn board_changed(&mut self) {
        // can_place keeps the route open; if it ever isn't, keep the last good route.
        match self.route_with(None) {
            Some(r) => self.route = r,
            None => eprintln!("board_changed: no route, keeping the previous one"),
        }
        self.rev += 1;
        self.update_room();
    }

    /// Sets a tower's targeting.
    pub fn set_target(&mut self, i: usize, target: Target) {
        if let Occ::Tower(t) = &mut self.grid[i] {
            if self.playback.is_some() { return; }
            t.target = target;
            self.log(Decision::Target(i, target));
        }
    }

    /// Selects the next (`dir` = 1) or previous (-1) tower: this round's new gems while
    /// choosing, otherwise every tower. Returns the new selection.
    pub fn cycle_selection(&mut self, dir: i32) -> Option<usize> {
        let list: Vec<usize> = if self.phase == Phase::Choose {
            self.placed.iter().copied().filter(|&i| self.tower(i).is_some()).collect()
        } else {
            (0..self.grid.len()).filter(|&i| matches!(self.grid[i], Occ::Tower(_))).collect()
        };
        if list.is_empty() {
            return None;
        }
        let n = list.len() as i32;
        let k = match self.selected.and_then(|s| list.iter().position(|&i| i == s)) {
            Some(a) => (a as i32 + dir).rem_euclid(n),
            None if dir > 0 => 0,
            None => n - 1,
        } as usize;
        self.selected = Some(list[k]);
        self.selected
    }

    /// Enemies of the current wave still to come.
    pub fn spawn_left(&self) -> u32 {
        self.spawn_left
    }

    /// Is there any cell left that can take a gem?
    pub fn any_placeable(&self) -> bool {
        (0..self.grid.len()).any(|i| matches!(self.grid[i], Occ::Empty) && self.can_place(self.cell_of(i)).is_ok())
    }

    /// Re-checks [`Game::no_room`]. A round that runs out of room part way goes straight to
    /// choosing from the gems already placed.
    fn update_room(&mut self) {
        self.no_room = self.phase == Phase::Build && !self.any_placeable();
        if self.no_room && !self.placed.is_empty() {
            self.no_room = false;
            self.phase = Phase::Choose;
            self.selected = None;
            self.flash("No room left: choose from the gems you placed");
        }
    }

    /// With no room for any gem this round: skip placing and start the wave.
    pub fn skip_round(&mut self) {
        if self.phase == Phase::Build && self.no_room && self.placed.is_empty() {
            if self.playback.is_some() { return; }
            self.log(Decision::Skip);
            self.no_room = false;
            // (With no room now there's none in the rounds before the wave either.)
            self.quiet = 0;
            self.end_round();
        }
    }

    // ---- Build phase ----

    pub fn can_place(&self, c: Cell) -> Result<(), &'static str> {
        if self.phase != Phase::Build {
            return Err("Not in build phase");
        }
        if !self.in_bounds(c) {
            return Err("Out of bounds");
        }
        if self.is_waypoint(c) {
            return Err("Can't build on a checkpoint");
        }
        let i = self.idx(c);
        if !matches!(self.grid[i], Occ::Empty) {
            return Err("Cell is occupied");
        }
        // Blocking a cell the route doesn't use can't cut it off.
        if self.route.contains(&c) && self.route_with(Some(i)).is_none() {
            return Err("That would block the path");
        }
        Ok(())
    }

    fn roll_tier(&mut self) -> usize {
        let odds = self.bal.luck_odds[self.luck.min(self.bal.luck_odds.len() - 1)].clone();
        let total: u32 = odds.iter().sum();
        let mut r = self.roll(total);
        for (t, &o) in odds.iter().enumerate() {
            if r < o {
                return t.min(self.bal.max_tier());
            }
            r -= o;
        }
        0
    }

    /// True, with a flash and an error sound, when a paused Race forbids building and spending.
    fn on_hold(&mut self) -> bool {
        if self.playback.is_some() { return true; }
        if self.hold {
            self.flash("Paused: the race clock is stopped");
            self.events.push(Event::Error);
        }
        self.hold
    }

    pub fn place(&mut self, c: Cell) {
        if self.on_hold() {
            return;
        }
        if let Err(e) = self.can_place(c) {
            self.flash(e);
            self.events.push(Event::Error);
            return;
        }
        let i = self.idx(c);
        self.log(Decision::Place(i, self.draft_pick));
        let (gem, tier) = if let Some(p) = self.puzzle {
            (p.gems[self.placed.len()], p.tier)
        } else if let Some(offers) = self.draft_offers() {
            let choice = offers[self.draft_pick];
            self.draft_pick = 0;
            choice
        } else {
            (self.roll(self.bal.gems.len() as u32) as usize, self.roll_tier())
        };
        self.grid[i] = Occ::Tower(Tower::new(Kind::Gem(gem), tier, true));
        self.placed.push(i);
        self.board_changed();
        let col = rgb(self.bal.gems[gem].color);
        self.ring(i, 0.9, col, 0.4);
        self.events.push(Event::Place { pos: self.center(i), gem });
        if self.placed.len() >= self.bal.gems_per_round {
            self.phase = Phase::Choose;
            self.selected = None;
        }
    }

    fn ring(&mut self, i: usize, r: f32, color: Color, life: f32) {
        let p = self.center(i);
        self.fx.push(Fx { kind: FxKind::Ring(p, r), color, t: 0.0, life });
    }

    /// Other fresh gems identical to `i` (same type and tier).
    pub fn combine_partners(&self, i: usize) -> Vec<usize> {
        let Some(t) = self.tower(i).filter(|t| t.fresh) else { return Vec::new() };
        self.placed
            .iter()
            .copied()
            .filter(|&j| j != i && self.tower(j).is_some_and(|o| o.fresh && o.kind == t.kind && o.rank == t.rank))
            .collect()
    }

    /// How many tiers keeping `i` with "combine" would add: +1 for a pair, +2 for four of a kind.
    pub fn combine_steps(&self, i: usize) -> usize {
        let Some(t) = self.tower(i) else { return 0 };
        let n = self.combine_partners(i).len();
        let max = self.bal.max_tier();
        if n >= 3 && t.rank + 2 <= max {
            2
        } else if n >= 1 && t.rank < max {
            1
        } else {
            0
        }
    }

    /// Keep the selected fresh gem (optionally upgrading it by combining identical ones).
    /// Every other fresh gem turns to rock and the wave begins.
    pub fn keep(&mut self, combine: bool) {
        if self.on_hold() {
            return;
        }
        let Some(sel) = self.selected else { return };
        if self.phase != Phase::Choose || !self.tower(sel).is_some_and(|t| t.fresh) {
            return;
        }
        let steps = if combine { self.combine_steps(sel) } else { 0 };
        if combine && steps == 0 {
            return;
        }
        let mut consumed = Vec::new();
        if steps > 0 && self.twin_ready() {
            consumed = self.combine_partners(sel);
            consumed.truncate((1 << steps) - 1);
        }
        if let Occ::Tower(t) = &mut self.grid[sel] {
            t.rank += steps;
            t.fresh = false;
        }
        if steps >= 2 {
            self.stats.four_kinds += 1;
        }
        self.log(Decision::Keep(sel, combine));
        self.finish_choose(sel, &consumed);
        let col = self.color(self.tower(sel).unwrap().kind);
        self.ring(sel, if steps > 0 { 2.0 } else { 1.2 }, col, 0.6);
        let pos = self.center(sel);
        self.events.push(if steps > 0 { Event::Combine { pos, color: col } } else { Event::Keep { pos, color: col } });
        if steps > 0 {
            let name = self.tower_name(self.tower(sel).unwrap());
            self.flash(format!("Combined into {name}!"));
        }
        self.end_round();
    }

    /// Retain the chosen gem and any Twin Prism bonus before turning leftovers to rock.
    fn finish_choose(&mut self, keep: usize, consumed: &[usize]) {
        if let Some(i) = self.twin_keep(keep, consumed)
            && let Occ::Tower(t) = &mut self.grid[i]
        {
            t.fresh = false;
        }
        for j in std::mem::take(&mut self.placed) {
            if j != keep && self.tower(j).is_some_and(|t| t.fresh) {
                self.grid[j] = Occ::Rock;
            }
        }
        self.board_changed();
    }

    // ---- Recipes ----

    /// What a tower counts as in recipes.
    pub fn ing_of(&self, t: &Tower) -> Ing {
        match t.kind {
            Kind::Gem(g) => Ing::Gem(g, t.rank),
            Kind::Special(s) => Ing::Special(s),
        }
    }

    /// All towers usable as recipe ingredients right now: (cell, ingredient, fresh).
    fn ingredient_pool(&self) -> Vec<(usize, Ing, bool)> {
        let fresh_ok = self.phase == Phase::Choose;
        self.grid
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                Occ::Tower(t) if fresh_ok || !t.fresh => Some((i, self.ing_of(t), t.fresh)),
                _ => None,
            })
            .collect()
    }

    /// Ingredient cells for recipe `r` with `sel` as one of them (sel first), if all are present.
    /// Prefers fresh gems (they'd become rocks anyway) over kept towers.
    pub fn recipe_ingredients(&self, r: usize, sel: usize) -> Option<Vec<usize>> {
        if !self.between_waves() {
            return None;
        }
        self.recipe_ingredients_in(&self.ingredient_pool(), r, sel)
    }

    /// [`Game::recipe_ingredients`] with the ingredient pool already gathered.
    fn recipe_ingredients_in(&self, pool: &[(usize, Ing, bool)], r: usize, sel: usize) -> Option<Vec<usize>> {
        let &(_, sel_ing, _) = pool.iter().find(|p| p.0 == sel)?;
        let recipe = &self.bal.recipes[r];
        let slot = recipe.iter().position(|&i| i == sel_ing)?;
        let mut used = vec![sel];
        for (k, &ing) in recipe.iter().enumerate() {
            if k == slot {
                continue;
            }
            let pick = |want_fresh: bool| pool.iter().find(|p| p.1 == ing && p.2 == want_fresh && !used.contains(&p.0)).map(|p| p.0);
            let found = pick(true).or_else(|| pick(false))?;
            used.push(found);
        }
        Some(used)
    }

    /// Recipes that use the selected tower, with ingredients if forgeable now.
    pub fn recipes_for(&self, sel: usize) -> Vec<(usize, Option<Vec<usize>>)> {
        let Some(t) = self.tower(sel) else { return Vec::new() };
        let ing = self.ing_of(t);
        let pool = if self.between_waves() { self.ingredient_pool() } else { Vec::new() };
        (0..self.bal.recipes.len())
            .filter(|&r| self.bal.recipes[r].contains(&ing))
            .map(|r| (r, self.recipe_ingredients_in(&pool, r, sel)))
            .collect()
    }

    /// Any recipe that can be forged right now: (recipe, ingredients).
    pub fn available_recipes(&self) -> Vec<(usize, Vec<usize>)> {
        if !self.between_waves() {
            return Vec::new();
        }
        let pool = self.ingredient_pool();
        let mut out = Vec::new();
        for r in 0..self.bal.recipes.len() {
            let first = self.bal.recipes[r][0];
            if let Some(ings) = pool.iter().filter(|p| p.1 == first).find_map(|p| self.recipe_ingredients_in(&pool, r, p.0)) {
                out.push((r, ings));
            }
        }
        out
    }

    /// The ingredients of `recipe` that `pool` can't supply; the ones it can are taken out of it.
    fn missing_from(pool: &mut Vec<Ing>, recipe: &[Ing]) -> Vec<Ing> {
        recipe
            .iter()
            .copied()
            .filter(|ing| match pool.iter().position(|o| o == ing) {
                Some(k) => {
                    pool.swap_remove(k);
                    false
                }
                None => true,
            })
            .collect()
    }

    /// Recipes where the player owns all but one ingredient: (recipe, missing ingredient).
    pub fn near_recipes(&self) -> Vec<(usize, Ing)> {
        let owned: Vec<Ing> = self.grid.iter().filter_map(|o| if let Occ::Tower(t) = o { Some(self.ing_of(t)) } else { None }).collect();
        let mut out = Vec::new();
        for (r, recipe) in self.bal.recipes.iter().enumerate() {
            let missing = Self::missing_from(&mut owned.clone(), recipe);
            if missing.len() == 1 {
                out.push((r, missing[0]));
            }
        }
        out
    }

    /// Whether the player currently owns this ingredient (for the recipe book).
    pub fn owns(&self, ing: Ing) -> bool {
        self.grid.iter().any(|o| matches!(o, Occ::Tower(t) if self.ing_of(t) == ing))
    }

    /// Display name of an ingredient ("Faceted Ruby", "Frostfire").
    pub fn ing_name(&self, ing: Ing) -> String {
        match ing {
            Ing::Gem(g, t) => format!("{} {}", self.bal.tier_names[t], self.bal.gems[g].name),
            Ing::Special(s) => self.bal.specials[s].name.clone(),
        }
    }

    /// Forge recipe `r` at the selected cell. If any fresh gem is used, this counts as the
    /// round's keep: leftover fresh gems turn to rock and the wave starts.
    /// A recipe that can be forged right now and the tower to forge it at: the selected
    /// tower's if it has one, else the first ready recipe's.
    pub fn ready_forge(&self) -> Option<(usize, usize)> {
        if let Some(sel) = self.selected
            && let Some((r, _)) = self.recipes_for(sel).into_iter().find(|(_, ings)| ings.is_some())
        {
            return Some((r, sel));
        }
        self.available_recipes().into_iter().next().map(|(r, ings)| (r, ings[0]))
    }

    pub fn forge(&mut self, r: usize, sel: usize) {
        if self.on_hold() {
            return;
        }
        let Some(ings) = self.recipe_ingredients(r, sel) else { return };
        self.log(Decision::Forge(r, sel));
        let used_fresh = ings.iter().any(|&i| self.tower(i).is_some_and(|t| t.fresh));
        for &i in &ings {
            if let Some(t) = self.tower(i) {
                self.stats.best_ingredient_damage = self.stats.best_ingredient_damage.max(t.damage_dealt);
            }
        }
        for &i in &ings[1..] {
            self.grid[i] = Occ::Rock;
            self.placed.retain(|&p| p != i);
        }
        self.grid[sel] = Occ::Tower(Tower::new(Kind::Special(r), 0, false));
        self.stats.forged += 1;
        self.placed.retain(|&p| p != sel);
        let col = rgb(self.bal.specials[r].color);
        self.ring(sel, 3.0, col, 0.9);
        self.events.push(Event::Forge { pos: self.center(sel), color: col });
        self.flash(format!("Forged {}!", self.bal.specials[r].name));
        if used_fresh {
            self.finish_choose(sel, &[]);
            self.end_round();
        } else {
            self.board_changed();
        }
    }

    // ---- Gold sinks ----

    fn spend(&mut self, cost: u32) {
        self.gold -= cost;
        if let Some(spent) = &mut self.stats.gold_spent {
            *spent += cost;
        }
    }

    pub fn luck_cost(&self) -> Option<u32> {
        if self.puzzle.is_some() { return None; }
        self.bal.luck_costs.get(self.luck).map(|&cost| if self.length == crate::data::BLITZ || self.expedition.is_some() { cost.div_ceil(2) } else { cost })
    }

    pub fn buy_luck(&mut self) {
        if self.on_hold() {
            return;
        }
        let Some(cost) = self.luck_cost() else { return };
        if self.gold < cost {
            self.flash("Not enough gold");
            self.events.push(Event::Error);
            return;
        }
        self.log(Decision::Luck);
        self.spend(cost);
        self.luck += 1;
        self.events.push(Event::Upgrade { pos: None, color: GOLD });
        self.flash(format!("Gem quality upgraded to level {}", self.luck + 1));
    }

    /// Refining: a gem placed in an earlier round goes up one quality where it stands.
    pub fn refine_cost(&self, i: usize) -> Option<u32> {
        let t = self.tower(i)?;
        match t.kind {
            Kind::Gem(_) if !t.fresh && !matches!(self.phase, Phase::GameOver | Phase::Victory) => self.bal.refine_costs.get(t.rank).copied(),
            _ => None,
        }
    }

    pub fn refine(&mut self, i: usize) {
        if self.on_hold() {
            return;
        }
        let Some(cost) = self.refine_cost(i) else { return };
        if self.gold < cost {
            self.flash("Not enough gold");
            self.events.push(Event::Error);
            return;
        }
        self.log(Decision::Refine(i));
        self.spend(cost);
        if let Occ::Tower(t) = &mut self.grid[i] {
            t.rank += 1;
            self.wave_towers = None;
        }
        self.stats.refined += 1;
        let col = self.color(self.tower(i).unwrap().kind);
        self.ring(i, 1.6, col, 0.5);
        self.events.push(Event::Upgrade { pos: Some(self.center(i)), color: col });
        let name = self.tower_name(self.tower(i).unwrap());
        self.flash(format!("Refined to {name}"));
    }

    /// Recutting: a gem placed in an earlier round goes down one quality, so it fits a recipe
    /// that needs a lower quality (at top gem quality, Rough gems no longer turn up).
    pub fn recut_cost(&self, i: usize) -> Option<u32> {
        let t = self.tower(i)?;
        match t.kind {
            Kind::Gem(_) if !t.fresh && t.rank > 0 && !matches!(self.phase, Phase::GameOver | Phase::Victory) => Some(self.bal.recut_cost),
            _ => None,
        }
    }

    pub fn recut(&mut self, i: usize) {
        if self.on_hold() {
            return;
        }
        let Some(cost) = self.recut_cost(i) else { return };
        if self.gold < cost {
            self.flash("Not enough gold");
            self.events.push(Event::Error);
            return;
        }
        self.log(Decision::Recut(i));
        self.spend(cost);
        if let Occ::Tower(t) = &mut self.grid[i] {
            t.rank -= 1;
            self.wave_towers = None;
        }
        self.stats.recut += 1;
        let col = self.color(self.tower(i).unwrap().kind);
        self.ring(i, 1.2, col, 0.4);
        self.events.push(Event::Upgrade { pos: Some(self.center(i)), color: col });
        let name = self.tower_name(self.tower(i).unwrap());
        let ready = self.available_recipes().into_iter().find(|(_, ings)| ings.contains(&i)).map(|(r, _)| self.bal.specials[r].name.clone());
        if ready.is_some() {
            self.stats.recut_ready += 1;
        }
        self.flash(match ready {
            Some(sp) => format!("Recut to {name}: {sp} is ready to forge!"),
            None => format!("Recut to {name}"),
        });
    }

    /// Recipes one ingredient short where recutting a gem you own would supply it:
    /// (recipe, the gem's cell, recuts needed). The gem picked is the one needing the fewest.
    pub fn recut_paths(&self) -> Vec<(usize, usize, usize)> {
        let owned: Vec<(usize, Ing)> = self.grid.iter().enumerate().filter_map(|(i, o)| if let Occ::Tower(t) = o { Some((i, self.ing_of(t))) } else { None }).collect();
        let mut out = Vec::new();
        for (r, missing) in self.near_recipes() {
            let Ing::Gem(gem, tier) = missing else { continue };
            let best = owned
                .iter()
                .filter(|(i, ing)| matches!(ing, Ing::Gem(g, rank) if *g == gem && *rank > tier) && self.recut_cost(*i).is_some())
                .filter(|(i, _)| {
                    // The rest of the recipe must still be there without this gem.
                    let mut pool: Vec<Ing> = owned.iter().filter(|(j, _)| j != i).map(|(_, ing)| *ing).collect();
                    let mut need = self.bal.recipes[r].clone();
                    if let Some(k) = need.iter().position(|n| *n == missing) {
                        need.swap_remove(k);
                    }
                    Self::missing_from(&mut pool, &need).is_empty()
                })
                .filter_map(|(i, ing)| if let Ing::Gem(_, rank) = ing { Some((*i, rank - tier)) } else { None })
                .min_by_key(|&(_, steps)| steps);
            if let Some((i, steps)) = best
                && self.recut_worth_it(r, missing, i)
            {
                out.push((r, i, steps));
            }
        }
        out
    }

    /// Is forging recipe `r` worth recutting the gem at `cut` for? Only if the special (with a
    /// quarter on top for its splash, slows, poison and the like) deals at least what its
    /// ingredients deal now, counting the recut gem at its present, higher quality. Early
    /// specials aren't worth a Brilliant gem.
    fn recut_worth_it(&self, r: usize, missing: Ing, cut: usize) -> bool {
        let gem_dps = |g: usize, tier: usize| {
            let d = &self.bal.gems[g];
            d.damage * self.bal.tier_damage_mult[tier] / d.cooldown.max(0.01)
        };
        let mut given_up = 0.0;
        for ing in &self.bal.recipes[r] {
            match *ing {
                Ing::Gem(g, tier) if *ing == missing => {
                    let rank = self.tower(cut).map_or(tier, |t| t.rank);
                    given_up += gem_dps(g, rank);
                }
                Ing::Gem(g, tier) => given_up += gem_dps(g, tier),
                // A special used as an ingredient: count it at its base.
                Ing::Special(sp) => given_up += self.bal.specials[sp].damage / self.bal.specials[sp].cooldown.max(0.01),
            }
        }
        let sp = &self.bal.specials[r];
        sp.damage / sp.cooldown.max(0.01) * 1.25 >= given_up
    }

    /// What upgrading the tower at `i` costs: refining a gem or levelling a special.
    pub fn upgrade_cost(&self, i: usize) -> Option<u32> {
        self.special_upgrade_cost(i).or_else(|| self.refine_cost(i))
    }

    /// Refines a gem or levels up a special, whichever the tower is.
    pub fn upgrade(&mut self, i: usize) {
        match self.tower(i).map(|t| t.kind) {
            Some(Kind::Special(_)) => self.upgrade_special(i),
            Some(Kind::Gem(_)) => self.refine(i),
            None => {}
        }
    }

    pub fn special_upgrade_cost(&self, i: usize) -> Option<u32> {
        let t = self.tower(i)?;
        match t.kind {
            Kind::Special(_) => self.bal.special_upgrade_costs.get(t.rank).copied(),
            Kind::Gem(_) => None,
        }
    }

    pub fn upgrade_special(&mut self, i: usize) {
        if self.on_hold() {
            return;
        }
        let Some(cost) = self.special_upgrade_cost(i) else { return };
        if self.gold < cost {
            self.flash("Not enough gold");
            self.events.push(Event::Error);
            return;
        }
        self.log(Decision::Upgrade(i));
        self.spend(cost);
        if let Occ::Tower(t) = &mut self.grid[i] {
            t.rank += 1;
            self.wave_towers = None;
        }
        let col = self.color(self.tower(i).unwrap().kind);
        self.ring(i, 2.0, col, 0.6);
        self.events.push(Event::Upgrade { pos: Some(self.center(i)), color: col });
        let name = self.tower_name(self.tower(i).unwrap());
        self.flash(format!("Upgraded to {name}"));
    }

    pub fn can_remove_rock(&self, i: usize) -> bool {
        self.is_rock(i) && self.between_waves() && self.gold >= self.rock_cost() && !self.has(Mutator::Bedrock)
    }

    pub fn remove_rock(&mut self, i: usize) {
        if self.on_hold() {
            return;
        }
        if !self.is_rock(i) || !self.between_waves() {
            return;
        }
        if self.has(Mutator::Bedrock) {
            self.flash("Bedrock: rocks can't be removed");
            self.events.push(Event::Error);
            return;
        }
        if self.gold < self.rock_cost() {
            self.flash("Not enough gold");
            self.events.push(Event::Error);
            return;
        }
        self.log(Decision::Remove(i));
        self.spend(self.rock_cost());
        if let Some(e) = &mut self.expedition { e.free_rock_used = true; }
        self.stats.rocks_removed += 1;
        self.grid[i] = Occ::Empty;
        self.selected = None;
        self.board_changed();
        self.ring(i, 1.0, GRAY, 0.4);
        self.events.push(Event::RockRemoved { pos: self.center(i) });
    }

    // ---- Waves ----

    /// The wave as shown: its lead kind's stats; for a mixed wave the name lists every kind, the
    /// count is the total and it flies if any part does.
    pub fn wave_info(&self, w: u32) -> WaveInfo {
        let parts = self.wave_parts(w);
        let mut info = self.kind_info_n(parts[0].0, w, parts[0].1);
        if parts.len() > 1 {
            let rest: Vec<WaveInfo> = parts[1..].iter().map(|&(k, c)| self.kind_info_n(k, w, c)).collect();
            for r in &rest {
                info.name = format!("{} + {}", info.name, r.name);
                info.count += r.count;
                info.air |= r.air;
                info.elite |= r.elite;
            }
        }
        info
    }

    /// Separate counts and stats for the enemies in a mixed wave, including mutators.
    pub fn mixed_groups(&self, w: u32) -> Option<Vec<WaveInfo>> {
        let parts = self.wave_parts(w);
        (parts.len() > 1).then(|| parts.into_iter().map(|(k, n)| self.kind_info_n(k, w, n)).collect())
    }

    /// First escalation on wave 25, then every five waves. Old saves retain
    /// their original spawn sequence, even if restored in the middle of a wave.
    pub fn pressure(&self, w: u32) -> u32 {
        if self.contest == Contest::LastStanding && self.run_seed.is_some() {
            w.saturating_add(1).saturating_sub(self.length) / 5
        } else {
            0
        }
    }

    /// The (kind, the wave's own count for it) parts of wave `w`, lead first: one part, with no count of its own, for a plain wave.
    fn wave_parts(&self, w: u32) -> Vec<(usize, Option<u32>)> {
        if let Some(pack) = self.expedition.as_ref().and_then(|e| e.pack_wave(w, &self.bal)) {
            return pack.into_iter().map(|(k,n)| (k, Some(n))).collect();
        }
        match self.bal.mix_for_wave(w, self.length) {
            Some(mix) => mix.iter().map(|&(k, c)| (k, Some(c))).collect(),
            None => {
                let lead = self.kind_for_wave(w);
                let level = self.pressure(w);
                let mut parts = vec![(lead, None)];
                if level > 0 {
                    // Rotate escorts through existing endless kinds, never add a second boss.
                    // A ground escort on a flying wave could take a full maze traversal.
                    let kinds = &self.bal.waves.kinds;
                    let pool = &self.bal.endless_kinds;
                    let escort = (0..pool.len()).map(|i| pool[(w as usize + i + 2) % pool.len()])
                        .find(|&kind| kind != lead && !kinds[kind].boss && (!kinds[lead].air || kinds[kind].air));
                    if let Some(kind) = escort {
                        parts.push((kind, Some(level.min(4))));
                    }
                }
                parts
            }
        }
    }

    /// The enemy kinds of 0-based wave `w` in this run, the leading one first.
    pub fn kinds_of_wave(&self, w: u32) -> Vec<usize> {
        self.wave_parts(w).into_iter().map(|p| p.0).collect()
    }

    /// Stats for an enemy of `kind` appearing in wave `w`.
    pub fn kind_info(&self, kind: usize, w: u32) -> WaveInfo {
        self.kind_info_n(kind, w, None)
    }

    /// [`Game::kind_info`] with the wave's own count for the kind (a mixed wave's part) in place of the kind's.
    fn kind_info_n(&self, kind: usize, w: u32, count: Option<u32>) -> WaveInfo {
        let wd = &self.bal.waves;
        let d = &self.bal.difficulties[self.diff];
        let k = &wd.kinds[kind];
        let fragile = if self.has(Mutator::Fragile) { 1.3 } else { 1.0 };
        let pressure = self.pressure(w) as f32;
        let w = self.bal.strength(w, self.length);
        let gold = (wd.base_gold + wd.gold_per_wave * w as f32) * if k.boss { BOSS_GOLD_MULT } else { 1.0 } * d.gold_mult * fragile;
        let horde = self.has(Mutator::Horde) && !k.boss;
        let mut count = count.unwrap_or(k.count);
        if horde {
            count = (count as f32 * 1.5).ceil() as u32;
        }
        if k.air && !k.boss && self.has(Mutator::DoubleFlyers) {
            count *= 2;
        }
        // Compress the difficulty curve without skipping the opening wave or doubling income.
        let w = if self.length == crate::data::BLITZ || self.expedition.is_some() { w + w.min(crate::data::BLITZ) / 2 } else { w };
        let hp = wd.base_hp * self.bal.hp_scale(self.diff, w) * k.hp_mult * (1.0 + pressure * 0.06) * if horde { 0.75 } else { 1.0 };
        let hp = hp * self.expedition.as_ref().map_or(1.0, |e| e.hp_scale(k.boss));
        let hp = hp * self.bal.rush(self.length).and_then(|r| r.health.get(self.diff)).copied().unwrap_or(1.0);
        WaveInfo {
            name: k.name.clone(),
            count,
            hp: (hp * if self.has(Mutator::HighStakes) { 1.15 } else { 1.0 }).round(),
            speed: wd.base_speed * k.speed_mult * (1.0 + pressure.min(5.0) * 0.02) * if self.has(Mutator::Haste) { 1.2 } else { 1.0 },
            armor: k.armor + (w / wd.armor_per_waves.max(1)) as f32 + if self.has(Mutator::Fortified) { 3.0 } else { 0.0 },
            gold: (gold * if horde { 0.7 } else { 1.0 }).round().max(1.0) as u32,
            air: k.air,
            boss: k.boss,
            elite: k.elite,
            desc: if k.boss { self.boss_plan().unwrap_or(&k.desc).to_owned() } else { k.desc.clone() },
        }
    }

    /// Runs the run's clock (see [`RunStats::clock`]); `step` does this, and race rivals
    /// call it while they build without stepping.
    pub fn tick_clock(&mut self, dt: f32) {
        match self.phase {
            Phase::Victory | Phase::GameOver => {}
            Phase::Build | Phase::Choose => {
                self.stats.clock += dt as f64;
                self.stats.build_time += dt as f64;
            }
            Phase::Wave => self.stats.clock += dt as f64,
        }
    }

    /// The round's gem is kept: on to the wave, or to the next round if there's no wave after
    /// this one.
    fn end_round(&mut self) {
        self.keep_page();
        self.gambled = false;
        if self.quiet == 0 {
            return self.start_wave();
        }
        self.quiet -= 1;
        self.phase = Phase::Build;
        self.selected = self.selected.filter(|&i| self.tower(i).is_some());
        self.update_room();
    }

    fn start_wave(&mut self) {
        self.phase = Phase::Wave;
        self.stats.wave_time = 0.0;
        self.powers_used = vec![false; Power::ALL.len()];
        self.light = false;
        self.hook_t = 0.0;
        self.escapes.clear();
        self.gate_warned = false;
        self.wave_towers = None;
        self.selected = self.selected.filter(|&i| self.tower(i).is_some());
        let info = self.wave_info(self.wave);
        self.spawn_left = info.count;
        self.spawn_t = 0.0;
        self.events.push(Event::WaveStart { boss: info.boss, name: info.name, number: self.wave + 1 });
    }

    /// Queued enemies in spawn order. The spawn counter is the only state a
    /// resumed game needs to reconstruct the remaining part of a mixed wave.
    fn pending_spawns(&self) -> impl Iterator<Item = usize> {
        let mut parts: Vec<_> = self.wave_parts(self.wave).into_iter()
            .map(|(k, count)| (k, self.kind_info_n(k, self.wave, count).count))
            .collect();
        let total: u32 = parts.iter().map(|p| p.1).sum();
        let mut next = 0;
        (0..total).map(move |_| {
            while parts[next].1 == 0 {
                next = (next + 1) % parts.len();
            }
            let kind = parts[next].0;
            parts[next].1 -= 1;
            next = (next + 1) % parts.len();
            kind
        }).skip(total.saturating_sub(self.spawn_left) as usize)
    }

    fn spawn(&mut self) -> usize {
        let kind = self.pending_spawns().next().unwrap_or_else(|| self.kind_for_wave(self.wave));
        let start = self.map.waypoints[0];
        self.spawn_creep(kind, vec2(start.0 as f32 + 0.5, start.1 as f32 + 0.5), 1, 0.0);
        kind
    }

    pub fn boss_cost(&self) -> i32 {
        if let Some(e) = &self.expedition && e.current() == Encounter::Boss {
            e.max_lives(&self.bal)
        } else { self.bal.difficulties[self.diff].boss_lives }
    }

    fn spawn_creep(&mut self, kind: usize, pos: Vec2, next: usize, traveled: f32) {
        let info = self.kind_info(kind, self.wave);
        let age = self.sim_range(0.0, 10.0);
        let k = &self.bal.waves.kinds[kind];
        let lives = if k.boss { self.boss_cost() } else { k.lives };
        self.creeps.push(Creep {
            id: self.next_id,
            kind,
            air: info.air,
            boss: info.boss,
            unslowable: k.unslowable,
            regen: k.regen,
            lives,
            pos,
            dir: vec2(1.0, 0.0),
            age,
            next,
            hp: info.hp,
            max_hp: info.hp,
            speed: info.speed,
            armor: info.armor,
            slow: 0.0,
            slow_t: 0.0,
            power_slow_t: 0.0,
            poison_dps: 0.0,
            poison_t: 0.0,
            poison_src: 0,
            shred: 0.0,
            shred_t: 0.0,
            gold: info.gold,
            traveled,
            last_hit: None,
            flash: 0.0,
            invisible: k.invisible,
            revealed: 0.0,
            heal: k.heal,
            shield: k.shield * info.hp,
            max_shield: k.shield * info.hp,
            since_hit: 0.0,
            sprint: k.sprint,
            immune: k.immune,
            revive: k.revive,
            blink: k.blink,
            blink_cd: 0.0,
            struck: false,
            summon_t: k.summon_every * 0.5,
            summoned: 0,
            rally: k.rally,
            hooked: 0.0,
            was_revealed: false,
        });
        self.next_id += 1;
        // A Skyhook still active catches newly arrived flyers too.
        if self.hook_t > 0.0
            && let Some(c) = self.creeps.last_mut()
            && c.air
        {
            c.hooked = self.hook_t;
            if c.can_slow() {
                c.power_slow_t = self.hook_t;
            }
        }
    }

    /// Sets how the race is ranked. Last One Standing is endless from the first wave: the
    /// run never ends in Victory, only when the lives run out.
    pub fn set_contest(&mut self, contest: Contest) {
        self.contest = contest;
        if contest == Contest::LastStanding {
            self.endless = true;
        }
    }

    /// After winning, keep playing endless waves.
    pub fn continue_endless(&mut self) {
        if self.phase == Phase::Victory && !self.exhibition() && self.expedition.is_none() {
            self.tape = None;
            self.endless = true;
            self.phase = Phase::Build;
            self.flash("Endless mode: how far can you go?");
            self.update_room();
        }
    }

    // ---- Simulation ----

    pub fn step(&mut self) {
        if self.playback.is_some() { self.play_tick(); }
        else { self.step_simulation(); }
    }

    fn step_simulation(&mut self) {
        let dt = STEP;
        for f in &mut self.fx {
            f.t += dt;
        }
        self.fx.retain(|f| f.t < f.life);
        if let Some((_, t)) = &mut self.message {
            *t -= dt;
            if *t <= 0.0 {
                self.message = None;
            }
        }
        self.tick_clock(dt);
        if self.phase != Phase::Wave {
            return;
        }
        self.stats.wave_time += dt;
        self.hook_t = (self.hook_t - dt).max(0.0);
        for c in &mut self.creeps {
            c.hooked = (c.hooked - dt).max(0.0);
        }

        // Spawning
        if self.spawn_left > 0 {
            self.spawn_t -= dt;
            if self.spawn_t <= 0.0 {
                let kind = self.spawn();
                self.spawn_left -= 1;
                self.spawn_t = self.bal.waves.spawn_interval / self.kind_info(kind, self.wave).speed * self.bal.waves.base_speed;
            }
        }

        if self.wave_towers.is_none() {
            self.wave_towers = Some(WaveTowers::new(self));
        }
        let sight = &self.wave_towers.as_ref().unwrap().sight;
        for c in &mut self.creeps {
            if c.invisible {
                let seen = self.light || sight.iter().any(|(p, r)| p.distance(c.pos) <= *r);
                c.was_revealed |= seen;
                c.revealed = if seen { REVEAL_LINGER } else { (c.revealed - dt).max(0.0) };
            }
        }

        // Menders heal their neighbours. Heals don't stack (a pack of menders heals no faster
        // than one), and enemies under fire or poisoned can't be healed: menders patch up
        // between your kill zones, not inside them.
        let healers: Vec<(u64, Vec2, f32)> = self.creeps.iter().filter(|c| c.heal > 0.0 && c.hp > 0.0).map(|c| (c.id, c.pos, c.heal)).collect();
        if !healers.is_empty() {
            for c in &mut self.creeps {
                if c.hp <= 0.0 || c.poison_t > 0.0 || c.since_hit < HEAL_DELAY {
                    continue;
                }
                let h = healers.iter().filter(|&&(id, p, _)| id != c.id && p.distance(c.pos) <= HEAL_RANGE).map(|h| h.2).fold(0.0, f32::max);
                c.hp = (c.hp + h * c.max_hp * dt).min(c.max_hp);
            }
        }

        // Burning ground.
        for patch in &mut self.patches {
            patch.t += dt;
        }
        self.patches.retain(|p| p.t < BURN_DURATION);
        let burns: Vec<(Vec2, f32, usize)> = self.patches.iter().map(|p| (p.pos, p.dps, p.src)).collect();
        for (pos, dps, src) in burns {
            for ci in 0..self.creeps.len() {
                let c = &self.creeps[ci];
                if !c.air && c.hp > 0.0 && c.pos.distance(pos) <= BURN_RADIUS {
                    self.damage_creep(ci, dps * dt, src, true);
                }
            }
        }

        if self.expedition.is_some() { self.boss_transition(); }

        // Rallying enemies (warlords) hurry their neighbours along.
        let rallies: Vec<(u64, Vec2, f32)> = self.creeps.iter().filter(|c| c.rally > 0.0 && c.hp > 0.0).map(|c| (c.id, c.pos, c.rally)).collect();

        // Creep movement, status effects, leaking
        let mut leaked = 0;
        let mut summons = Vec::new();
        let mut puffs = Vec::new();
        let kinds = &self.bal.waves.kinds;
        for c in &mut self.creeps {
            c.since_hit += dt;
            if let Some(sk) = kinds[c.kind].summon_kind
                && c.hp > 0.0
            {
                let k = &kinds[c.kind];
                if k.summon_every > 0.0 {
                    c.summon_t -= dt;
                    if c.summon_t <= 0.0 {
                        c.summon_t += k.summon_every;
                        summons.push((sk, k.summon_count, c.pos, c.next, c.traveled));
                    }
                }
                // A burst for each step of HP lost (not on death).
                if k.summon_steps > 1 {
                    let lost = (((1.0 - c.hp / c.max_hp) * k.summon_steps as f32).floor() as u32).min(k.summon_steps - 1);
                    while c.summoned < lost {
                        c.summoned += 1;
                        summons.push((sk, k.summon_count, c.pos, c.next, c.traveled));
                    }
                }
            }
            if c.max_shield > 0.0 && c.since_hit > SHIELD_DELAY {
                c.shield = (c.shield + c.max_shield * 0.25 * dt).min(c.max_shield);
            }
            if c.poison_t > 0.0 && c.hp > 0.0 {
                c.poison_t -= dt;
                let raw = c.poison_dps * dt;
                let d = raw.min(c.hp);
                self.stats.overkill += (raw - d) as f64;
                c.hp -= d;
                c.last_hit = Some(c.poison_src);
                self.stats.damage += d as f64;
                if let Occ::Tower(t) = &mut self.grid[c.poison_src] {
                    t.damage_dealt += d;
                }
            }
            c.flash = (c.flash - dt).max(0.0);
            if c.hp > 0.0 && c.regen > 0.0 && c.since_hit > REGEN_DELAY && c.poison_t <= 0.0 {
                c.hp = (c.hp + c.regen * c.max_hp * dt).min(c.max_hp);
            }
            c.power_slow_t = (c.power_slow_t - dt).max(0.0);
            if c.slow_t > 0.0 {
                c.slow_t -= dt;
                if c.slow_t <= 0.0 {
                    c.slow = 0.0;
                }
            }
            if c.shred_t > 0.0 {
                c.shred_t -= dt;
                if c.shred_t <= 0.0 {
                    c.shred = 0.0;
                }
            }
            // Killed by burn or poison this step: it dies below instead of walking on (and
            // maybe leaking).
            if c.hp <= 0.0 {
                continue;
            }
            // Flyers ignore the maze and go straight between checkpoints.
            let path: &[Cell] = if c.air { &self.map.waypoints } else { &self.route };
            c.age += dt;
            let sprint = if c.sprinting() { c.sprint } else { 1.0 };
            let rally = 1.0 + rallies.iter().filter(|&&(id, p, _)| id != c.id && p.distance(c.pos) <= RALLY_RANGE).map(|r| r.2).fold(0.0, f32::max);
            let mut budget = c.speed * sprint * rally * (1.0 - c.effective_slow()) * dt;
            // Blinkers vanish when struck and reappear further along.
            c.blink_cd -= dt;
            let struck = std::mem::take(&mut c.struck);
            if c.blink > 0.0 && c.blink_cd <= 0.0 && struck && c.hp > 0.0 {
                c.blink_cd = BLINK_COOLDOWN;
                budget += c.blink;
                puffs.push((c.pos, kinds[c.kind].color));
            }
            while budget > 0.0 && c.next < path.len() {
                let tc = path[c.next];
                let target = vec2(tc.0 as f32 + 0.5, tc.1 as f32 + 0.5);
                let d = target - c.pos;
                let len = d.length();
                if len > 1e-4 {
                    // Turn smoothly toward the direction of travel.
                    c.dir = (c.dir + (d / len - c.dir) * 0.25).normalize_or(d / len);
                }
                if len <= budget {
                    c.pos = target;
                    budget -= len;
                    c.traveled += len;
                    c.next += 1;
                } else {
                    c.pos += d / len * budget;
                    c.traveled += budget;
                    budget = 0.0;
                }
            }
            if c.next >= path.len() {
                let entry = match self.escapes.iter_mut().find(|e| e.kind == c.kind) {
                    Some(e) => e,
                    None => {
                        self.escapes.push(Escape { kind: c.kind, ..Default::default() });
                        self.escapes.last_mut().unwrap()
                    }
                };
                entry.count += 1;
                entry.lives += c.lives;
                entry.hp_fraction_sum += c.hp / c.max_hp;
                entry.unseen += u32::from(c.invisible && !c.was_revealed);
                entry.longest_unhit = entry.longest_unhit.max(c.since_hit);
                c.hp = f32::NEG_INFINITY; // mark for removal, no reward
                leaked += c.lives;
            } else if !self.gate_warned && c.hp > c.max_hp * 0.2 && (c.air || path.len() - c.next <= (c.speed * 5.0) as usize + 1) {
                // Check distance along the remaining route, not through nearby maze walls.
                let mut left = c.speed * 5.0;
                let mut from = c.pos;
                for &(x, y) in &path[c.next..] {
                    let to = vec2(x as f32 + 0.5, y as f32 + 0.5);
                    left -= from.distance(to);
                    if left < 0.0 { break; }
                    from = to;
                }
                if left >= 0.0 {
                    self.gate_warned = true;
                    self.events.push(Event::GateWarning);
                }
            }
        }
        for (pos, color) in puffs {
            self.events.push(Event::Puff { pos, color: rgb(color) });
        }
        for (kind, count, pos, next, traveled) in summons {
            for k in 0..count {
                let jitter = vec2(self.sim_range(-0.3, 0.3), self.sim_range(-0.3, 0.3));
                self.spawn_creep(kind, pos + jitter, next, traveled - 0.2 - k as f32 * 0.1);
            }
            self.events.push(Event::Puff { pos, color: rgb(self.bal.waves.kinds[kind].color) });
        }
        if leaked > 0 {
            self.lives -= leaked;
            self.stats.lives_lost += leaked;
            self.events.push(Event::Leak { lives: leaked });
            self.flash(format!("-{leaked} {}!", if leaked > 1 { "lives" } else { "life" }));
        }

        // Towers acquire targets and fire
        for &(i, bonus) in &self.wave_towers.as_ref().unwrap().shots {
            // The cooldown runs down every step and a shot adds a full cooldown to what's left,
            // so the part of a step it overshot carries over (resetting it would slow every
            // tower by up to a step per shot). An idle tower banks at most one step.
            let Occ::Tower(t) = &mut self.grid[i] else { continue };
            t.cooldown = (t.cooldown - dt).max(-dt);
            t.flash = (t.flash - dt * 5.0).max(0.0);
            if t.cooldown > 0.0 {
                continue;
            }
            let t = self.tower(i).unwrap();
            let tp = self.center(i);
            let s = self.stats(t);
            let mode = t.target;
            let in_range = self.creeps.iter().filter(|cr| cr.hp > 0.0 && cr.visible() && !(cr.air && s.ground_only) && cr.pos.distance(tp) <= s.range);
            // Ties (e.g. equal HP) go to the enemy furthest along.
            let target = match mode {
                Target::First => in_range.max_by(|a, b| a.traveled.total_cmp(&b.traveled)),
                Target::Last => in_range.min_by(|a, b| a.traveled.total_cmp(&b.traveled)),
                Target::Strongest => in_range.max_by(|a, b| a.hp.total_cmp(&b.hp).then(a.traveled.total_cmp(&b.traveled))),
                Target::Weakest => in_range.min_by(|a, b| a.hp.total_cmp(&b.hp).then(b.traveled.total_cmp(&a.traveled))),
            };
            if let Some(cr) = target {
                let size = 0.12 + 0.03 * t.rank as f32 + if matches!(t.kind, Kind::Special(_)) { 0.06 } else { 0.0 };
                self.projectiles.push(Projectile {
                    pos: tp,
                    vel: Vec2::ZERO,
                    target: cr.id,
                    src: i,
                    damage: s.damage * (1.0 + bonus) * self.earned_mult(i),
                    color: self.color(t.kind),
                    size,
                });
                if let Occ::Tower(t) = &mut self.grid[i] {
                    t.cooldown += s.cooldown;
                    t.flash = 1.0;
                }
                self.events.push(Event::Shot { src: i });
            }
        }

        // Projectiles
        let mut hits = Vec::new();
        self.projectiles.retain_mut(|p| {
            let Some(c) = self.creeps.iter().find(|c| c.id == p.target && c.hp > 0.0) else {
                return false;
            };
            let d = c.pos - p.pos;
            let step = PROJECTILE_SPEED * dt;
            if d.length() <= step + 0.15 {
                hits.push((p.target, p.src, p.damage));
                false
            } else {
                p.vel = d.normalize() * PROJECTILE_SPEED;
                p.pos += d.normalize() * step;
                true
            }
        });
        for (target, src, dmg) in hits {
            self.resolve_hit(target, src, dmg);
        }

        // Deaths
        let mut gained = 0;
        let mut kills = Vec::new();
        let mut splits = Vec::new();
        let kinds = &self.bal.waves.kinds;
        let mut risen = Vec::new();
        self.creeps.retain_mut(|c| {
            if c.hp > 0.0 {
                return true;
            }
            // Revenants rise once (an escaped enemy is just gone).
            if c.hp > f32::NEG_INFINITY && c.revive > 0.0 {
                c.hp = c.max_hp * c.revive;
                c.revive = 0.0;
                c.poison_t = 0.0;
                c.flash = 0.0;
                risen.push((c.pos, kinds[c.kind].color));
                return true;
            }
            if c.hp > f32::NEG_INFINITY {
                gained += c.gold;
                kills.push((c.pos, c.gold, c.last_hit, rgb(kinds[c.kind].color), c.boss, c.kind));
                if let Some(sk) = kinds[c.kind].split_kind {
                    splits.push((sk, kinds[c.kind].split_count, c.pos, c.next, c.traveled));
                }
            }
            false
        });
        for (pos, color) in risen {
            self.events.push(Event::Puff { pos, color: rgb(color) });
            self.fx.push(Fx { kind: FxKind::Text(pos, "RISES".into()), color: rgb(color), t: 0.0, life: 0.8 });
        }
        for (kind, count, pos, next, traveled) in splits {
            for k in 0..count {
                let jitter = vec2(self.sim_range(-0.3, 0.3), self.sim_range(-0.3, 0.3));
                // Slight stagger so they don't all share one spot on the path.
                self.spawn_creep(kind, pos + jitter, next, traveled - k as f32 * 0.05);
            }
            let col = rgb(self.bal.waves.kinds[kind].color);
            self.fx.push(Fx { kind: FxKind::Ring(pos, 1.5), color: col, t: 0.0, life: 0.5 });
        }
        if self.puzzle.is_none() { self.gold += gained; }
        for (pos, gold, src, color, boss, kind) in kills {
            self.total_kills += 1;
            let bounty = src.and_then(|s| self.tower(s)).map_or(0.0, |t| self.stats(t).bounty).round() as u32;
            if self.puzzle.is_none() { self.gold += bounty; }
            let gold = gold + bounty;
            self.events.push(Event::Death { pos, color, boss, kind });
            if let Some(Occ::Tower(t)) = src.map(|s| &mut self.grid[s]) {
                t.kills += 1;
            }
            if self.puzzle.is_some() { continue; }
            self.fx.push(Fx {
                kind: FxKind::Text(pos, format!("+{gold}")),
                color: Color::from_rgba(255, 215, 90, 255),
                t: 0.0,
                life: 0.8,
            });
        }

        if self.lives <= 0 {
            self.lives = 0;
            self.finish_split();
            self.record_battle_wave();
            self.phase = Phase::GameOver;
            self.events.push(Event::Defeat);
            return;
        }

        // Wave cleared
        if self.spawn_left == 0 && self.creeps.is_empty() {
            self.projectiles.clear();
            self.patches.clear();
            self.wave_towers = None;
            self.finish_split();
            let bonus = self.expedition_income();
            if self.puzzle.is_none() { self.gold += bonus; }
            self.record_battle_wave();
            self.wave += 1;
            if self.puzzle.is_some() || (self.wave == self.length && !self.endless) {
                self.stats.finish.get_or_insert(self.stats.clock);
                self.phase = Phase::Victory;
                self.events.push(if self.in_camp() { Event::WaveClear } else { Event::Victory });
            } else {
                self.events.push(Event::WaveClear);
                self.phase = Phase::Build;
                self.quiet = self.bal.rush(self.length).filter(|_| !self.endless).map_or(0, |r| r.between);
                self.flash(format!("Wave cleared! +{bonus} gold"));
                self.update_room();
            }
            for o in &mut self.grid {
                if let Occ::Tower(t) = o {
                    t.cooldown = 0.0;
                }
            }
        }
    }

    fn damage_creep(&mut self, ci: usize, dmg: f32, src: usize, pierce: bool) {
        let dmg = if self.creeps[ci].boss && self.has_relic(Relic::Eye) { dmg * 1.6 } else { dmg };
        let c = &mut self.creeps[ci];
        if c.hp <= 0.0 {
            return;
        }
        let armor = c.armor - c.shred;
        let mult = if pierce {
            1.0
        } else if armor >= 0.0 {
            1.0 - (0.06 * armor) / (1.0 + 0.06 * armor)
        } else {
            2.0 - 0.94f32.powf(-armor)
        };
        // Skyhooked flyers take extra damage.
        let d = dmg * mult * if c.hooked > 0.0 { HOOK_DAMAGE } else { 1.0 };
        // Credit only health and shield actually removed, including the lethal hit.
        let absorbed = d.min(c.shield);
        let health = (d - absorbed).min(c.hp);
        c.shield -= absorbed;
        c.hp -= health;
        self.stats.overkill += (d - absorbed - health) as f64;
        let d = absorbed + health;
        c.since_hit = 0.0;
        c.struck = true;
        c.flash = 0.08;
        c.last_hit = Some(src);
        self.stats.damage += d as f64;
        if let Occ::Tower(t) = &mut self.grid[src] {
            t.damage_dealt += d;
        }
    }

    fn apply_slow(&mut self, ci: usize, slow: f32) {
        let c = &mut self.creeps[ci];
        if c.unslowable || c.immune {
            return;
        }
        c.slow = c.slow.max(slow);
        c.slow_t = SLOW_DURATION;
    }

    fn resolve_hit(&mut self, target: u64, src: usize, dmg: f32) {
        let Some(ci) = self.creeps.iter().position(|c| c.id == target) else { return };
        let Some(t) = self.tower(src) else { return };
        let s = self.stats(t);
        let color = self.color(t.kind);
        let pos = self.creeps[ci].pos;
        let air = self.creeps[ci].air;
        let mut d = dmg * if air { s.air_mult } else { 1.0 };
        self.events.push(Event::Impact { pos, src });

        if s.crit > 0.0 && self.sim_range(0.0, 1.0) < s.crit {
            d *= CRIT_MULT;
            self.events.push(Event::Crit { pos, color });
            self.fx.push(Fx { kind: FxKind::Text(pos, "CRIT".into()), color, t: 0.0, life: 0.5 });
        }
        self.damage_creep(ci, d, src, s.pierce);

        if s.slow > 0.0 {
            self.apply_slow(ci, s.slow);
        }
        let immune = self.creeps[ci].immune;
        if s.poison > 0.0 && !immune {
            let c = &mut self.creeps[ci];
            if s.poison >= c.poison_dps || c.poison_t <= 0.0 {
                c.poison_dps = s.poison;
                c.poison_src = src;
            }
            c.poison_t = POISON_DURATION;
        }
        if s.shred > 0.0 && !immune {
            let c = &mut self.creeps[ci];
            c.shred = c.shred.max(s.shred);
            c.shred_t = SHRED_DURATION;
        }
        let hittable = |c: &Creep| c.hp > 0.0 && c.visible() && !(c.air && s.ground_only);
        if s.burn > 0.0 && !air {
            match self.patches.iter_mut().find(|p| p.src == src && p.pos.distance(pos) < 0.6) {
                Some(p) => {
                    p.t = 0.0;
                    p.dps = p.dps.max(s.burn);
                }
                None => self.patches.push(Patch { pos, dps: s.burn, t: 0.0, src }),
            }
        }
        if s.splash > 0.0 {
            for j in 0..self.creeps.len() {
                if j != ci && hittable(&self.creeps[j]) && self.creeps[j].pos.distance(pos) <= s.splash {
                    self.damage_creep(j, d * SPLASH_FRACTION, src, s.pierce);
                    if s.slow > 0.0 {
                        self.apply_slow(j, s.slow);
                    }
                }
            }
            self.fx.push(Fx { kind: FxKind::Ring(pos, s.splash), color, t: 0.0, life: 0.3 });
            self.events.push(Event::Splash { pos, color, radius: s.splash });
        }
        if s.chain > 0 {
            self.events.push(Event::Chain);
            let mut hit = vec![ci];
            let mut last = pos;
            let mut cd = d;
            for _ in 0..s.chain {
                cd *= 0.75;
                let next = (0..self.creeps.len())
                    .filter(|j| !hit.contains(j) && hittable(&self.creeps[*j]))
                    .map(|j| (j, self.creeps[j].pos.distance(last)))
                    .filter(|(_, dist)| *dist <= CHAIN_RANGE)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((j, _)) = next else { break };
                let np = self.creeps[j].pos;
                self.fx.push(Fx { kind: FxKind::Beam(last, np), color, t: 0.0, life: 0.15 });
                self.damage_creep(j, cd, src, s.pierce);
                if s.slow > 0.0 {
                    self.apply_slow(j, s.slow);
                }
                hit.push(j);
                last = np;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests that seed the global RNG take turns.
    static SEEDED: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn wave_towers_follow_mid_wave_upgrades_and_recuts() {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(9));
        let detector = g.bal.gems.iter().position(|d| d.detect).unwrap();
        let aura = g.bal.specials.iter().position(|d| d.aura > 0.0).unwrap();
        g.grid[0] = Occ::Tower(Tower::new(Kind::Gem(detector), 0, false));
        g.grid[1] = Occ::Tower(Tower::new(Kind::Special(aura), 0, false));
        g.gold = 10_000;
        g.start_wave();
        g.step();
        let sight = |g: &Game| g.wave_towers.as_ref().unwrap().sight[0].1;
        let bonus = |g: &Game| g.wave_towers.as_ref().unwrap().shots[0].1;
        let (range, boost) = (sight(&g), bonus(&g));
        g.refine(0);
        g.step();
        assert!(sight(&g) > range);
        g.recut(0);
        g.step();
        assert_eq!(sight(&g), range);
        g.upgrade_special(1);
        g.step();
        assert!(bonus(&g) > boost);
        assert_eq!(bonus(&g), g.aura_bonus(0));
        assert_eq!(g.wave_towers.as_ref().unwrap().shots[1].1, 0.0);
        assert!(g.sim_copy().wave_towers.is_none());
    }

    #[test]
    fn mixed_advice_follows_lives_lost_instead_of_the_wave_label() {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 50, vec![], Some(9));
        // Three ground Guardians cost more than the two Flyers on wave 46.
        let forecast = |g: &Game| g.forecast(45, 1, None).pop().unwrap();
        let f = forecast(&g);
        assert_eq!((f.lives, f.escaped, f.gap), (5, 5, Some(Gap::Damage)));
        assert!(!g.bal.waves.kinds[f.costliest.unwrap()].air);
        g.mutators.push(Mutator::DoubleFlyers);
        let f = forecast(&g);
        assert_eq!((f.lives, f.escaped, f.gap), (7, 7, Some(Gap::AirReach { reach: 0.0 })));
        assert!(g.bal.waves.kinds[f.costliest.unwrap()].air);
        let groups = g.mixed_groups(45).unwrap();
        assert_eq!((groups[0].count, groups[1].count), (3, 4));
        g.mutators.clear();
        let f = g.forecast(49, 1, None).pop().unwrap();
        assert_eq!((f.lives, f.escaped), (8, 4));
        assert!(g.bal.waves.kinds[f.costliest.unwrap()].boss);
    }

    #[test]
    fn ordinary_towers_contribute_to_detection_coverage() {
        let mut g = Game::new(Balance::load().0, MapDef::load_all().0.remove(0), 0);
        let i = (0..g.grid.len()).find(|&i| g.can_place(g.cell_of(i)).is_ok() && g.road_in_range(i, SEE_NEAR) > 0).unwrap();
        g.grid[i] = Occ::Tower(Tower::new(Kind::Gem(0), 0, true));
        assert_eq!(g.detect_cover(false), 0.0);
        g.grid[i] = Occ::Tower(Tower::new(Kind::Gem(0), 0, false));
        assert_eq!(g.detect_cover(false), g.road_in_range(i, SEE_NEAR) as f32 / g.route.len() as f32);
    }

    #[test]
    fn forecast_limit_does_not_invent_escapes() {
        let mut g = Game::new(Balance::load().0, MapDef::load_all().0.remove(0), 0);
        g.bal.waves.base_speed = 0.001;
        let f = g.forecast(0, 1, None).pop().unwrap();
        assert!(f.timed_out && !f.safe());
        assert_eq!((f.lives, f.escaped, f.gap), (0, 0, None));
    }

    #[test]
    fn one_gate_warning_and_a_report_until_the_next_wave() {
        let mut g = Game::new(Balance::load().0, MapDef::load_all().0.remove(0), 0);
        g.start_wave();
        let lives = g.lives;
        let count = g.wave_info(0).count;
        let mut warnings = 0;
        for _ in 0..20000 {
            g.step();
            for event in g.events.drain(..) {
                if matches!(event, Event::GateWarning) {
                    assert_eq!(g.lives, lives);
                    warnings += 1;
                }
            }
            if g.phase != Phase::Wave {
                break;
            }
        }
        assert_eq!(warnings, 1);
        assert_eq!(g.escapes.len(), 1);
        let e = &g.escapes[0];
        assert_eq!((e.count, e.lives), (count, lives - g.lives));
        assert_eq!(e.hp_fraction_sum, count as f32);
        g.start_wave();
        assert!(g.escapes.is_empty() && !g.gate_warned);
    }

    /// Each targeting mode picks the right enemy in range.
    #[test]
    fn targeting() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal, map, 0);
        // A tower on the first free cell next to the route, enemies on the route near it.
        let ti = (0..g.grid.len()).find(|&i| g.can_place(g.cell_of(i)).is_ok()).unwrap();
        g.grid[ti] = Occ::Tower(Tower::new(Kind::Gem(0), 2, false));
        let tp = g.center(ti);
        g.phase = Phase::Wave;
        for (hp, traveled) in [(50.0, 3.0), (80.0, 1.0), (20.0, 2.0)] {
            g.spawn_creep(0, tp + vec2(0.4, 0.0), 1, traveled);
            let c = g.creeps.last_mut().unwrap();
            c.hp = hp;
            c.max_hp = 100.0;
            c.speed = 0.0;
        }
        let ids: Vec<u64> = g.creeps.iter().map(|c| c.id).collect();
        for (mode, want) in [(Target::First, ids[0]), (Target::Last, ids[1]), (Target::Strongest, ids[1]), (Target::Weakest, ids[2])] {
            g.projectiles.clear();
            g.set_target(ti, mode);
            if let Occ::Tower(t) = &mut g.grid[ti] {
                t.cooldown = 0.0;
            }
            g.step();
            let shot = g.projectiles.iter().find(|p| p.src == ti).map(|p| p.target);
            assert_eq!(shot, Some(want), "{mode:?}");
        }
    }

    /// A board with no room left: a round in progress goes to choosing; with nothing placed
    /// the round can be skipped.
    #[test]
    fn full_board() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal, map, 0);
        // Fill every cell that can take a wall with rock, keeping the route open.
        for i in 0..g.grid.len() {
            if g.can_place(g.cell_of(i)).is_ok() {
                g.grid[i] = Occ::Rock;
                g.route = g.route_with(None).unwrap();
            }
        }
        g.board_changed();
        assert!(g.no_room && g.phase == Phase::Build);
        g.skip_round();
        assert_eq!(g.phase, Phase::Wave);

        // Room for exactly one gem: placing it moves on to choosing.
        let (bal, _) = Balance::load();
        let mut g = Game::new(bal, MapDef::load_all().0.swap_remove(0), 0);
        let mut last = None;
        for i in 0..g.grid.len() {
            if g.can_place(g.cell_of(i)).is_ok() {
                if let Some(j) = last {
                    g.grid[j] = Occ::Rock;
                    g.route = g.route_with(None).unwrap();
                }
                last = Some(i);
            }
        }
        g.board_changed();
        assert!(!g.no_room);
        let c = g.cell_of(last.unwrap());
        g.place(c);
        assert_eq!(g.phase, Phase::Choose);
        assert_eq!(g.placed.len(), 1);
    }

    /// A run saved mid-wave and loaded again plays on exactly like the original.
    #[test]
    fn save_and_resume() {
        let _turn = SEEDED.lock().unwrap_or_else(|e| e.into_inner());
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::with_options(bal.clone(), map, 0, 20, Vec::new(), Some(42));
        // Play with the bot until a few waves in and mid-wave.
        while !(g.wave >= 3 && g.phase == Phase::Wave && g.creeps.len() > 2) {
            if g.phase == Phase::Wave {
                g.step();
            } else {
                crate::bot::act(&mut g);
            }
            g.events.clear();
        }
        let text = serde_json::to_string(&g).unwrap();
        let mut h: Game = serde_json::from_str(&text).unwrap();
        h.rebind(bal).unwrap();
        // The simulation is deterministic apart from the global RNG (crits etc.): seed both alike.
        for _ in 0..600 {
            rand::srand(7);
            g.step();
            rand::srand(7);
            h.step();
        }
        assert_eq!((g.lives, g.gold, g.creeps.len(), g.wave), (h.lives, h.gold, h.creeps.len(), h.wave));
        // The gem rolls continue from the same point too.
        assert_eq!(g.roll(1000), h.roll(1000));
    }

    /// A loaded run whose cell indexes point outside its map is refused, not played.
    #[test]
    fn rebind_rejects_bad_indexes() {
        let _turn = SEEDED.lock().unwrap_or_else(|e| e.into_inner());
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::with_options(bal.clone(), map, 0, 20, Vec::new(), Some(42));
        g.selected = Some(g.grid.len());
        assert!(g.rebind(bal.clone()).is_err());
        g.selected = None;
        g.placed.push(usize::MAX);
        assert!(g.rebind(bal.clone()).is_err());
        g.placed.clear();
        assert!(g.rebind(bal).is_ok());
    }

    /// Greedy bot: each gem goes where it lengthens the route most; forges any recipe it
    /// can, otherwise keeps the strongest gem. Spends gold on quality, then specials.
    fn play(seed: u64) -> (u32, i32, usize) {
        rand::srand(seed);
        let (bal, _) = Balance::load();
        let diff = std::env::var("DIFF").ok().and_then(|d| d.parse().ok()).unwrap_or(0);
        let map_idx = std::env::var("MAP").ok().and_then(|d| d.parse().ok()).unwrap_or(0);
        let map = MapDef::load_all().0.swap_remove(map_idx);
        let length = std::env::var("LEN").ok().and_then(|d| d.parse().ok()).unwrap_or(bal.wave_count());
        let mut g = Game::with_options(bal, map, diff, length, Vec::new(), None);
        let mut forged = 0;
        let trace = std::env::var("TRACE").is_ok();
        let endless = std::env::var("ENDLESS").is_ok();
        while !matches!(g.phase, Phase::GameOver | Phase::Victory) || (endless && g.phase == Phase::Victory) {
            g.events.clear();
            if g.phase == Phase::Victory {
                g.continue_endless();
            }
            if g.phase == Phase::Build && g.placed.is_empty() && trace {
                print!("{}:{} ", g.wave + 1, g.lives);
            }
            if g.phase == Phase::Choose && !g.available_recipes().is_empty() {
                forged += 1;
            }
            if !crate::bot::act(&mut g) {
                assert!(g.phase != Phase::Build, "no valid placement");
                g.step();
            }
        }
        if trace {
            println!();
        }
        (g.wave, g.lives, forged)
    }

    /// Long-game traits: revenants rise once, the Mushroom King bursts out Sporelings as it
    /// loses HP (three bursts at most), blinkers jump ahead when struck.
    #[test]
    fn long_game_traits() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let kind = |n: &str| bal.waves.kinds.iter().position(|k| k.name == n).unwrap();
        let mut g = Game::with_options(bal.clone(), map, 0, 40, Vec::new(), Some(7));
        g.phase = Phase::Wave;
        g.spawn_left = 0;
        let at = g.creeps.len();
        let start = vec2(g.map.waypoints[0].0 as f32 + 0.5, g.map.waypoints[0].1 as f32 + 0.5);

        // Revenant: killed once, rises with half its HP; killed again, gone.
        g.spawn_creep(kind("Revenants"), start, 1, 0.0);
        let id = g.creeps[at].id;
        g.creeps[at].hp = 0.0;
        g.step();
        let c = g.creeps.iter().find(|c| c.id == id).expect("revenant rises");
        assert!((c.hp - c.max_hp * 0.5).abs() < 1.0, "rises at half HP");
        g.creeps.iter_mut().find(|c| c.id == id).unwrap().hp = 0.0;
        g.step();
        assert!(g.creeps.iter().all(|c| c.id != id), "only once");

        // Mushroom King: four Sporelings per quarter lost, at most three bursts.
        // (The empty board above cleared the wave.)
        g.phase = Phase::Wave;
        g.creeps.clear();
        g.spawn_creep(kind("Mushroom King"), start, 1, 0.0);
        g.creeps[0].hp = g.creeps[0].max_hp * 0.05;
        g.step();
        let spores = g.creeps.iter().filter(|c| c.kind == kind("Sporelings")).count();
        assert_eq!(spores, 12);

        // Ninja: struck, it covers its blink distance at once.
        g.creeps.clear();
        g.spawn_creep(kind("Ninjas"), start, 1, 0.0);
        g.step();
        let before = g.creeps[0].traveled;
        assert!(before < 0.2, "no blink on spawn");
        g.creeps[0].struck = true;
        g.step();
        assert!(g.creeps[0].traveled - before > 2.4, "blinked {}", g.creeps[0].traveled - before);
    }

    /// A recipe short of a low-quality gem: recutting a higher one of the right type supplies
    /// it, and `recut_paths` finds that gem.
    #[test]
    fn recut_completes_a_recipe() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal.clone(), map, 0);
        // A gem-only recipe that needs a Rough gem.
        let (r, low) = (0..bal.recipes.len())
            .find_map(|r| {
                let all_gems = bal.recipes[r].iter().all(|i| matches!(i, Ing::Gem(..)));
                let low = bal.recipes[r].iter().position(|i| matches!(i, Ing::Gem(_, 0)));
                all_gems.then_some(low).flatten().map(|k| (r, k))
            })
            .expect("a recipe needing a Rough gem");
        let free: Vec<usize> = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty)).take(bal.recipes[r].len()).collect();
        let mut at = 0;
        for (k, ing) in bal.recipes[r].iter().enumerate() {
            let Ing::Gem(gem, tier) = *ing else { unreachable!() };
            // The Rough one is owned a quality too high.
            let rank = if k == low { tier + 1 } else { tier };
            g.grid[free[k]] = Occ::Tower(Tower::new(Kind::Gem(gem), rank, false));
            if k == low {
                at = free[k];
            }
        }
        assert!(g.available_recipes().iter().all(|(x, _)| *x != r));
        assert_eq!(g.recut_paths(), vec![(r, at, 1)]);
        // Brilliant instead: a far stronger gem than an early special is worth. Not suggested
        // (still possible by hand).
        if let Occ::Tower(t) = &mut g.grid[at] {
            t.rank = 3;
        }
        assert!(g.recut_paths().is_empty(), "not worth a Brilliant gem");
        if let Occ::Tower(t) = &mut g.grid[at] {
            t.rank = 1;
        }
        g.gold = 100;
        g.recut(at);
        assert_eq!(g.gold, 100 - bal.recut_cost);
        assert!(g.available_recipes().iter().any(|(x, _)| *x == r), "ready after two recuts");
        assert!(g.recut_paths().iter().all(|p| p.0 != r));
        assert_eq!(g.recut_cost(at), None, "Rough is as low as it goes");
    }

    /// Refining raises a placed gem one quality for gold (not this round's new gems, not past
    /// the top); specials go on to Mastery levels 4 and 5, each dearer and adding less.
    #[test]
    fn refine_and_mastery() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal.clone(), map, 0);
        let free: Vec<usize> = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty)).take(3).collect();
        g.grid[free[0]] = Occ::Tower(Tower::new(Kind::Gem(0), 0, false));
        g.grid[free[1]] = Occ::Tower(Tower::new(Kind::Gem(0), 0, true));
        g.grid[free[2]] = Occ::Tower(Tower::new(Kind::Special(0), 0, false));
        assert_eq!(g.refine_cost(free[1]), None, "this round's new gems can't be refined");
        g.gold = 10_000;
        for want in 1..=bal.max_tier() {
            let cost = g.refine_cost(free[0]).expect("refinable");
            let before = g.gold;
            g.upgrade(free[0]);
            assert_eq!(g.tower(free[0]).unwrap().rank, want);
            assert_eq!(g.gold, before - cost);
        }
        assert_eq!(g.refine_cost(free[0]), None, "top quality");
        assert_eq!(g.stats.refined, bal.max_tier() as u32);
        let mut costs = Vec::new();
        while let Some(c) = g.upgrade_cost(free[2]) {
            costs.push(c);
            g.upgrade(free[2]);
        }
        assert_eq!(g.tower(free[2]).unwrap().rank, 4, "five levels");
        assert!(costs.windows(2).all(|w| w[1] > w[0]), "each level dearer: {costs:?}");
        let m = &bal.special_level_mult;
        let gains: Vec<f32> = m.windows(2).map(|w| w[1] / w[0]).collect();
        assert!(gains[2] < gains[1] && gains[3] < gains[2], "mastery adds less each level: {gains:?}");
    }

    #[test]
    fn paused_race_blocks_spending() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal, map, 0);
        let free: Vec<usize> = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty)).take(3).collect();
        g.grid[free[0]] = Occ::Tower(Tower::new(Kind::Gem(0), 1, false));
        g.grid[free[1]] = Occ::Tower(Tower::new(Kind::Special(0), 0, false));
        g.grid[free[2]] = Occ::Rock;
        g.gold = 10_000;
        g.hold = true;
        g.upgrade(free[0]);
        g.recut(free[0]);
        g.upgrade(free[1]);
        g.remove_rock(free[2]);
        g.buy_luck();
        assert_eq!(g.gold, 10_000, "nothing spent while the race clock is stopped");
        assert_eq!(g.tower(free[0]).unwrap().rank, 1);
        assert_eq!(g.tower(free[1]).unwrap().rank, 0);
        assert!(g.is_rock(free[2]));
        g.hold = false;
        g.upgrade(free[0]);
        assert_eq!(g.tower(free[0]).unwrap().rank, 2, "spending works again once unpaused");
    }

    #[test]
    fn road_and_kills_raise_damage() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal.clone(), map, 0);
        let sp = |n: &str| bal.specials.iter().position(|s| s.name == n).unwrap();
        // Wayfinder: beside the road it earns 5% per road cell in range; far from it, nothing.
        let near = (0..g.grid.len()).find(|&i| matches!(g.grid[i], Occ::Empty) && g.road_in_range(i, 4.5) >= 5).unwrap();
        g.grid[near] = Occ::Tower(Tower::new(Kind::Special(sp("Wayfinder")), 0, false));
        let cells = g.road_in_range(near, g.stats(g.tower(near).unwrap()).range);
        assert!((g.earned_mult(near) - (1.0 + 0.05 * cells as f32)).abs() < 1e-4);
        // Bloodstone: +1% per kill, capped at +150%.
        let other = (0..g.grid.len()).find(|&i| matches!(g.grid[i], Occ::Empty)).unwrap();
        let mut t = Tower::new(Kind::Special(sp("Bloodstone")), 0, false);
        t.kills = 40;
        g.grid[other] = Occ::Tower(t);
        assert!((g.earned_mult(other) - 1.4).abs() < 1e-4);
        if let Occ::Tower(t) = &mut g.grid[other] {
            t.kills = 1000;
        }
        assert!((g.earned_mult(other) - (1.0 + GROWTH_CAP)).abs() < 1e-4);
        // Ordinary towers earn nothing.
        let gem = (0..g.grid.len()).find(|&i| matches!(g.grid[i], Occ::Empty)).unwrap();
        g.grid[gem] = Occ::Tower(Tower::new(Kind::Gem(0), 2, false));
        assert_eq!(g.earned_mult(gem), 1.0);
    }

    #[test]
    fn blitz_progression_and_save() {
        let bal = Balance::load().0;
        let map = MapDef::load_all().0.remove(0);
        let make = |len| Game::with_options(bal.clone(), map.clone(), 0, len, vec![], Some(9));
        let classic = make(20);
        let mut blitz = make(10);
        assert_eq!((bal.wave_count(), classic.luck, classic.gold), (20, 0, bal.start_gold));
        assert_eq!((blitz.luck, blitz.gold), (1, bal.start_gold + 40));
        assert_eq!(blitz.wave_info(0).hp, classic.wave_info(0).hp);
        assert!(blitz.wave_info(4).boss && blitz.wave_info(9).boss);
        assert_eq!(blitz.wave_info(9).name, "Hydra");
        assert_eq!(blitz.luck_cost(), Some(18));
        blitz.buy_luck();
        let mut saved: Game = serde_json::from_str(&serde_json::to_string(&blitz).unwrap()).unwrap();
        saved.rebind(bal).unwrap();
        assert_eq!((saved.length, saved.luck, saved.gold, saved.stats.gold_spent), (10, 2, 22, Some(18)));
        assert_eq!(saved.wave_info(9).hp, blitz.wave_info(9).hp);
        let old: RunStats = serde_json::from_str("{}").unwrap();
        assert_eq!(old.gold_spent, None);
    }

    /// Boss Rush: rounds to build in first, then every boss once, each stronger than the last.
    #[test]
    fn boss_rush_builds_then_fights() {
        use crate::data::RUSH;
        let bal = Balance::load().0;
        let map = MapDef::load_all().0.remove(0);
        let rush = bal.rush(RUSH).unwrap().clone();
        let mut g = Game::with_options(bal.clone(), map, 0, RUSH, vec![], Some(9));
        assert_eq!((g.length, g.gold, g.quiet), (RUSH, bal.start_gold + rush.gold, rush.prelude));
        let mut all: Vec<usize> = (0..RUSH).map(|w| g.kind_for_wave(w)).collect();
        assert!((0..RUSH).all(|w| g.wave_info(w).boss));
        all.sort_unstable();
        let every: Vec<usize> = (0..bal.waves.kinds.len()).filter(|&k| bal.waves.kinds[k].boss).collect();
        assert_eq!(all, every, "each boss once");
        // The first boss is as strong as on that wave of a normal run.
        let classic = Game::with_options(bal.clone(), g.map.clone(), 0, 20, vec![], Some(9));
        assert_eq!(g.wave_info(0).hp, classic.kind_info(g.kind_for_wave(0), rush.strength[0] - 1).hp);
        // Nightmare is eased a little, and still harder than Hard.
        let hp = |diff| Game::with_options(bal.clone(), g.map.clone(), diff, RUSH, vec![], Some(5)).wave_info(6).hp;
        assert!(hp(0) < hp(1) && hp(1) < hp(2));
        let (mut rounds, mut waves) = (0, 0);
        let mut was = g.phase;
        while !matches!(g.phase, Phase::GameOver | Phase::Victory) && waves < 2 {
            if !crate::bot::act(&mut g) { g.step(); }
            g.events.clear();
            if was == Phase::Choose && g.phase != Phase::Choose {
                rounds += 1;
                // Saved in the middle of the rounds: the ones left come back.
                if rounds == 3 {
                    let quiet = g.quiet;
                    g = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
                    g.rebind(bal.clone()).unwrap();
                    assert_eq!((g.quiet, g.wave, quiet), (rush.prelude - 3, 0, rush.prelude - 3));
                }
            }
            if g.phase == Phase::Wave && was != Phase::Wave {
                waves += 1;
                assert_eq!(rounds, (rush.prelude + 1) + (waves - 1) * (rush.between + 1));
            }
            was = g.phase;
        }
        assert_eq!(waves, 2);
        // Past the last boss: one round a wave, and enemies go on growing.
        g.phase = Phase::Victory;
        g.wave = RUSH;
        g.quiet = 0;
        g.continue_endless();
        assert_eq!((g.phase, g.quiet), (Phase::Build, 0));
        assert!((RUSH..RUSH + 40).all(|w| bal.strength(w + 1, RUSH) == bal.strength(w, RUSH) + 1));
        assert!(bal.strength(RUSH, RUSH) > bal.strength(RUSH - 1, RUSH));
    }

    #[test]
    fn run_lengths() {
        let (bal, _) = Balance::load();
        // The first 20 waves keep the classic curve on every difficulty; later waves grow slower.
        for d in 0..bal.difficulties.len() {
            let g = bal.difficulties[d].hp_growth;
            for w in 0..=20 {
                let want = g.powi(w as i32);
                assert!((bal.hp_scale(d, w) - want).abs() <= want * 1e-4, "diff {d} wave {w}");
            }
            let late = bal.hp_scale(d, 40) / bal.hp_scale(d, 39);
            assert!(late < g, "diff {d}: late growth {late} should be below {g}");
        }
        // Each length ends on a boss; longer runs share the classic opening.
        for &len in &bal.waves.lengths {
            assert!(bal.waves.kinds[bal.kind_for_wave(len - 1, len)].boss, "{len}-wave run should end on a boss");
            if len == crate::data::BLITZ {
                assert!(bal.waves.kinds[bal.kind_for_wave(4, len)].boss);
                assert_eq!(bal.kind_for_wave(len, len), bal.endless_kinds[0]);
                continue;
            }
            for w in 0..20 {
                assert_eq!(bal.kind_for_wave(w, len), bal.kind_for_wave(w, 20));
            }
        }
        // Endless picks up after the run's own last wave.
        assert_eq!(bal.kind_for_wave(40, 40), bal.endless_kinds[0]);
        assert_eq!(bal.kind_for_wave(20, 20), bal.endless_kinds[0]);
        assert_eq!(bal.kind_for_wave(50, 50), bal.endless_kinds[0]);
    }

    /// No wave of any length, however far past the run's end, can index out of range.
    #[test]
    fn kind_for_wave_never_underflows() {
        let (bal, _) = Balance::load();
        for len in 1..=60 {
            for w in 0..300 {
                let _ = bal.kind_for_wave(w, len);
                let _ = bal.mix_for_wave(w, len);
            }
        }
    }

    /// Waves 41 to 50 of a 50-wave run mix kinds (bosses at 45 and 50); no other run has any.
    #[test]
    fn late_waves_mix_kinds() {
        let (bal, _) = Balance::load();
        for len in [20, 30, 40] {
            assert!((0..len + 20).all(|w| bal.mix_for_wave(w, len).is_none()), "{len}-wave run has a mixed wave");
        }
        assert!((0..40).all(|w| bal.mix_for_wave(w, 50).is_none()));
        assert!((50..80).all(|w| bal.mix_for_wave(w, 50).is_none()));
        for w in 40..50 {
            let mix = bal.mix_for_wave(w, 50).expect("late waves are mixed");
            assert!(mix.len() > 1, "wave {} is one kind", w + 1);
            assert_eq!(bal.kind_for_wave(w, 50), mix[0].0);
            assert_eq!(bal.waves.kinds[mix[0].0].boss, w == 44 || w == 49, "boss only at 45 and 50 (wave {})", w + 1);
        }
        // The game deals every part out: the right total, each kind its own count.
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::with_options(bal.clone(), map, 0, 50, Vec::new(), None);
        g.wave = 40;
        let mix = bal.mix_for_wave(40, 50).unwrap().to_vec();
        g.start_wave();
        assert_eq!(g.spawn_left, mix.iter().map(|p| p.1).sum::<u32>());
        let mut seen = vec![0u32; bal.waves.kinds.len()];
        while g.spawn_left > 0 {
            let kind = g.spawn();
            seen[kind] += 1;
            g.spawn_left -= 1;
        }
        for &(k, c) in &mix {
            assert_eq!(seen[k], c, "{}", bal.waves.kinds[k].name);
        }
    }

    /// Last One Standing is endless from the start: clearing the last wave doesn't end the
    /// run in Victory, while the other contests still do.
    #[test]
    fn last_standing_has_no_victory() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        for (contest, victory) in [(Contest::LastStanding, false), (Contest::Showdown, true), (Contest::Race, true)] {
            let mut g = Game::with_options(bal.clone(), map.clone(), 0, 20, Vec::new(), Some(1));
            g.set_contest(contest);
            g.wave = 19;
            g.phase = Phase::Wave;
            g.spawn_left = 0;
            g.step();
            assert_eq!(g.phase == Phase::Victory, victory, "{contest:?}");
            assert_eq!(g.wave, 20);
        }
    }

    #[test]
    fn seeded_rolls_match() {
        // Two players on the same daily seed get the same gems, whatever else the global RNG does.
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let gems = |noise: u64| {
            rand::srand(noise);
            let mut g = Game::with_options(bal.clone(), map.clone(), 1, 20, vec![Mutator::Haste], Some(20_000));
            let mut out = Vec::new();
            for x in 5..10 {
                g.place((x, 8));
                let t = g.tower(g.idx((x, 8))).unwrap();
                out.push((t.kind, t.rank));
                let _ = rand::gen_range(0u32, 100);
            }
            out
        };
        assert_eq!(gems(1), gems(999));
    }

    #[test]
    fn maps_round_trip() {
        // Saving and re-reading produces the same maps (writes to a temp dir).
        let (maps, _) = MapDef::load_all();
        let dir = std::env::temp_dir().join(format!("facet-maps-{}", std::process::id()));
        MapDef::save_all_in(&dir, &maps).unwrap();
        let text = std::fs::read_to_string(dir.join("maps.json")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let again: Vec<MapDef> = serde_json::from_str(&text).unwrap();
        assert!(again == maps);
        for m in &maps {
            assert!(m.problem().is_none(), "{}: {:?}", m.name, m.problem());
        }
    }

    #[test]
    fn maps_are_valid() {
        let (maps, err) = MapDef::load_all();
        assert!(err.is_none(), "{err:?}");
        for m in maps {
            for &(x, y) in &m.waypoints {
                assert!(x >= 0 && y >= 0 && x < m.w && y < m.h, "{}: waypoint ({x},{y}) out of bounds", m.name);
                assert!(!m.is_wall(x, y), "{}: waypoint ({x},{y}) is inside a wall", m.name);
            }
            let (bal, _) = Balance::load();
            let name = m.name.clone();
            let g = Game::new(bal, m, 0);
            println!("{name}: route length {}", g.route.len());
        }
    }

    #[test]
    fn bot_runs() {
        let _turn = SEEDED.lock().unwrap_or_else(|e| e.into_inner());
        for seed in 1..=6 {
            let (w, l, f) = play(seed);
            println!("seed {seed}: reached wave {} with {l} lives, forged {f}", w + 1);
        }
    }
}
