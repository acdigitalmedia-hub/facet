//! Sound: which effect goes with what happens, how loud and from where, and the music. The
//! effects play through `desk.rs`. They are CC0 recordings in `sfx/cut/`, made by
//! `scripts/cut_sounds.py`.


use std::collections::HashMap;

use bevy::audio::{AudioSinkPlayback, ChannelCount, Decodable, PlaybackMode, Sample, SampleRate, Source, Volume};
use bevy::prelude::*;
use facet_core::data::TowerDef;
use facet_core::game::{Event, Game, Phase, Power};
use facet_core::trophy::Tier;
use crate::desk::{self, Cue, Desk, Rank, Take};
use crate::shots::{Attack, attack};

// ---------- Player ----------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Sfx {
    Place,
    Keep,
    Combine,
    Forge,
    /// A gem's shot and hit, by its place in `GEMS`.
    GemShot(usize),
    GemHit(usize),
    /// A special tower's own sound, by its place in `SPECIALS`, over its gem's shot.
    Special(usize),
    /// Lightning running on to the next enemy.
    Leap,
    GateWarning,
    Boom,
    Crit,
    Leak,
    WaveStart,
    BossWave,
    WaveClear,
    Victory,
    Defeat,
    Coins,
    Upgrade,
    Error,
    Rock,
    Click,
    /// An emergency power.
    Power(Power),
    /// Race: your place went up / down; a rival ran out of lives.
    RankUp,
    RankDown,
    RivalOut,
    /// Achievement unlocked, by tier: a pop, a chime, a fanfare.
    Achievement(Tier),
    /// An enemy going down, by its body, and what an elite adds to it.
    Die(Body),
    Elite,
    Split,
    ShieldHit,
    ShieldBreak,
    Reveal,
    Sprint,
    Puff,
    /// A boss's call, by its place in `BOSSES`, and any boss's fall.
    BossCall(usize),
    BossFall,
    /// Something in the surroundings of a theme (index into `THEMES`).
    World(usize),
}

/// What music should be playing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Mood {
    Title,
    Editor,
    Build(String),
    /// A regular wave (0-based number).
    Wave(u32),
    Boss,
    /// The last wave of the run, boss or not.
    Final,
    /// The run is over.
    End { won: bool },
}

/// The orchestral soundtrack is in `music/`, the one before it in `music/classic/`, under the same names.
fn track_file(name: &str, classic: bool) -> String {
    format!("music/{}{name}.ogg", if classic { "classic/" } else { "" })
}

/// Victory and defeat stings, and their length in seconds in the orchestral and the classic
/// soundtrack. The results music waits until the sting has nearly rung out.
const STINGS: [(&str, [f32; 2]); 2] = [("victory_sting", [8.1, 8.4]), ("defeat_sting", [9.9, 9.8])];

impl Mood {
    /// The track file for this mood in the chosen soundtrack.
    fn track(&self, classic: bool) -> String {
        let name = match self {
            Mood::Title => "title",
            Mood::Editor => "editor",
            // (The classic soundtrack is older than two of the places.)
            Mood::Build(theme) => {
                let theme = match theme.as_str() {
                    "desert" if classic => "ash",
                    "cavern" if classic => "snow",
                    t => t,
                };
                return track_file(&format!("build_{theme}"), classic);
            }
            // Long runs: from wave 21 the late theme takes every other wave.
            Mood::Wave(n) if *n >= 20 && n % 2 == 0 => "wave_late",
            Mood::Wave(n) if n % 2 == 0 => "wave1",
            Mood::Wave(_) => "wave2",
            Mood::Boss => "boss",
            Mood::Final => "final_wave",
            Mood::End { won: true } => "victory",
            Mood::End { won: false } => "defeat",
        };
        track_file(name, classic)
    }
}

/// A music track that loops by itself and can seek. Bevy's own looping buffers the track,
/// which can't seek, and with the Symphonia decoder plays nothing at all (rodio 0.22).
#[derive(Asset, TypePath, Clone)]
pub struct Music(AudioSource);

impl Music {
    pub fn new(src: AudioSource) -> Music {
        Music(src)
    }
}

pub struct MusicLoop {
    src: AudioSource,
    dec: <AudioSource as Decodable>::Decoder,
}

impl Decodable for Music {
    type Decoder = MusicLoop;

    fn decoder(&self) -> MusicLoop {
        MusicLoop { src: self.0.clone(), dec: self.0.decoder() }
    }
}

impl Iterator for MusicLoop {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        // At the end, start again from the top (a fresh decoder: no gap, nothing buffered).
        self.dec.next().or_else(|| {
            self.dec = self.src.decoder();
            self.dec.next()
        })
    }
}

impl Source for MusicLoop {
    fn current_span_len(&self) -> Option<usize> {
        // One unbroken stream: the format never changes between passes.
        None
    }
    fn channels(&self) -> ChannelCount {
        self.dec.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.dec.sample_rate()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
    fn try_seek(&mut self, pos: std::time::Duration) -> Result<(), rodio::source::SeekError> {
        self.dec.try_seek(pos)
    }
}

struct Playing {
    track: String,
    /// Spawned once the file has loaded.
    entity: Option<Entity>,
    vol: f32,
    /// Where in the track to seek once it starts (seconds; negative, a fraction of its
    /// length), if not from the top. Kept until its first pass ends and it loops.
    seek: Option<f32>,
    /// The track's position when `since` was taken; it has played on from there.
    from: f32,
    since: Option<f32>,
}

impl Playing {
    /// Seconds into the track (before wrapping round the loop).
    fn at(&self, now: f32) -> f32 {
        self.from + self.since.map_or(0.0, |s| now - s)
    }
}

#[derive(Resource)]
pub struct Audio {
    desk: Desk,
    /// The desk's one stream, once it runs.
    stream: Option<Handle<Desk>>,
    sounds: HashMap<Sfx, Vec<Take>>,
    /// The recordings, on their way from the disk.
    reading: Option<std::thread::JoinHandle<HashMap<Sfx, Vec<Take>>>>,
    tracks: HashMap<String, Handle<AudioSource>>,
    /// Loaded tracks, wrapped to loop.
    music: HashMap<String, Handle<Music>>,
    pub music_on: bool,
    pub sfx_on: bool,
    /// Play the original soundtrack instead of the new one.
    pub classic: bool,
    /// A victory/defeat sting to start (index into `STINGS`), and when the music may resume.
    sting: Option<usize>,
    hold_until: f32,
    /// Volume multipliers from the settings (0..1).
    pub music_gain: f32,
    pub sfx_gain: f32,
    pub world_gain: f32,
    current: Option<Playing>,
    fading: Vec<Playing>,
    /// Last play time per sound, to avoid machine-gun stacking.
    last: HashMap<Sfx, f32>,
    /// Sounds requested this frame (played by `flush`).
    queue: Vec<Wanted>,
    /// How many sounds of the fight may still start now; grows with time, up to `BURST`.
    budget: f32,
    /// When each sound of the fight was last heard.
    heard: HashMap<Sfx, f32>,
    /// The take each sound played last.
    before: HashMap<Sfx, usize>,
    now: f32,
    /// Game speed: the faster, the less of the fight is heard.
    pub speed: u32,
    /// The music dips until then.
    dip_until: f32,
    dip: f32,
    /// Its own dice: sounds never touch the game's random numbers.
    pick: u32,
    /// Where each in-game track left off, so coming back to it carries on rather than
    /// replaying its opening (seconds; wrapped by the track's length).
    left_off: HashMap<String, f32>,
    /// Track lengths, read from the files once loaded.
    lengths: HashMap<String, f32>,
    /// The enemies on the board last listened to, and which board that was.
    seen: HashMap<u64, Seen>,
    board: Option<usize>,
    /// Where a tower hit last.
    last_hit: Option<(f32, f32)>,
    /// Picks where a track first starts; seeded from the clock so runs differ.
    music_rng: u32,
}

const MUSIC_VOLUME: f32 = 0.42;
/// How loud the gems' shots and hits are.
const SHOT: f32 = 0.17;
const HIT: f32 = 0.25;
/// And the special towers' own sounds.
const OWN: f32 = 0.26;
/// And what happens to the enemies.
const FALL: f32 = 0.30;
/// How many sounds of the fight start in a second at most, and how many at once. More than this
/// is one long hiss, in which no tower can be told from another.
const BUSY: f32 = 13.0;
const BURST: f32 = 3.0;
/// The distance from which sounds are as loud as they are meant.
const USUAL: f32 = 32.0;
/// The music under a warning or a big moment (4 dB down).
const DIP: f32 = 0.63;
pub const THEMES: [&str; 7] = ["meadow", "autumn", "ash", "marsh", "snow", "desert", "cavern"];

/// The gems, by name: each has its shot and hit in `sfx/cut/`.
const GEMS: [&str; 6] = ["ruby", "sapphire", "emerald", "topaz", "amethyst", "diamond"];
const RUBY: usize = 0;
const SAPPHIRE: usize = 1;
const EMERALD: usize = 2;
const TOPAZ: usize = 3;
const AMETHYST: usize = 4;
const DIAMOND: usize = 5;

/// The special towers: name, the gem heard under its own sound, and the gem it hits like.
const SPECIALS: [(&str, usize, usize); 17] = [
    ("frostfire", RUBY, SAPPHIRE),
    ("venom_spire", EMERALD, EMERALD),
    ("sky_lance", AMETHYST, TOPAZ),
    ("stormheart", TOPAZ, TOPAZ),
    ("prism", DIAMOND, DIAMOND),
    ("obsidian_eye", AMETHYST, AMETHYST),
    ("sunshard", RUBY, RUBY),
    ("ember_crown", RUBY, RUBY),
    ("glacier_arc", SAPPHIRE, TOPAZ),
    ("gilded_idol", DIAMOND, DIAMOND),
    ("inferno", RUBY, RUBY),
    ("tempest", TOPAZ, SAPPHIRE),
    ("philosophers_stone", DIAMOND, DIAMOND),
    ("all_seeing_eye", AMETHYST, AMETHYST),
    ("wayfinder", EMERALD, DIAMOND),
    ("bloodstone", RUBY, AMETHYST),
    ("skyreaver", AMETHYST, SAPPHIRE),
];

/// A tower's name as its sound files have it.
fn slug(name: &str) -> String {
    name.to_lowercase().replace('\'', "").replace([' ', '-'], "_")
}

/// What a tower sounds like: its own sound if it is a special one, its gem's shot and its gem's
/// hit. One this file does not know (a changed `balance.json`) sounds like the gem it shoots like.
fn voice(def: &TowerDef) -> (Option<usize>, usize, usize) {
    let name = slug(&def.name);
    if let Some(g) = GEMS.iter().position(|n| *n == name) {
        return (None, g, g);
    }
    if let Some(s) = SPECIALS.iter().position(|s| s.0 == name) {
        return (Some(s), SPECIALS[s].1, SPECIALS[s].2);
    }
    let g = match attack(def) {
        Attack::Fire => RUBY,
        Attack::Frost => SAPPHIRE,
        Attack::Poison | Attack::Orb => EMERALD,
        Attack::Spark => TOPAZ,
        Attack::Lance => AMETHYST,
        Attack::Shard => DIAMOND,
    };
    (None, g, g)
}

/// The other cut sounds.
const SINGLES: [(Sfx, &str); 37] = [
    (Sfx::Leap, "leap"),
    (Sfx::Crit, "crit"),
    (Sfx::Elite, "elite"),
    (Sfx::Split, "split"),
    (Sfx::ShieldHit, "shield_hit"),
    (Sfx::ShieldBreak, "shield_break"),
    (Sfx::Reveal, "reveal"),
    (Sfx::Sprint, "sprint"),
    (Sfx::Puff, "puff"),
    (Sfx::BossWave, "boss_wave"),
    (Sfx::BossFall, "boss_fall"),
    (Sfx::Place, "place"),
    (Sfx::Keep, "keep"),
    (Sfx::Combine, "combine"),
    (Sfx::Forge, "forge"),
    (Sfx::Upgrade, "upgrade"),
    (Sfx::Coins, "coins"),
    (Sfx::Rock, "rock"),
    (Sfx::Error, "error"),
    (Sfx::Click, "click"),
    (Sfx::Boom, "boom"),
    (Sfx::WaveStart, "wave_start"),
    (Sfx::WaveClear, "wave_clear"),
    (Sfx::Leak, "leak"),
    (Sfx::GateWarning, "gate"),
    (Sfx::Power(Power::Starfall), "power_starfall"),
    (Sfx::Power(Power::Frost), "power_frost"),
    (Sfx::Power(Power::Light), "power_light"),
    (Sfx::Power(Power::Skyhook), "power_skyhook"),
    (Sfx::Victory, "victory"),
    (Sfx::Defeat, "defeat"),
    (Sfx::RankUp, "rank_up"),
    (Sfx::RankDown, "rank_down"),
    (Sfx::RivalOut, "rival_out"),
    (Sfx::Achievement(Tier::Easy), "achievement_easy"),
    (Sfx::Achievement(Tier::Medium), "achievement_medium"),
    (Sfx::Achievement(Tier::Hard), "achievement_hard"),
];

/// What an enemy is made of, which is how it sounds going down.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Body {
    Soft,
    Shell,
    Slime,
    Bone,
    Wood,
    Wings,
    Armor,
}

const BODIES: [(Body, &str); 7] = [
    (Body::Soft, "die_soft"),
    (Body::Shell, "die_shell"),
    (Body::Slime, "die_slime"),
    (Body::Bone, "die_bone"),
    (Body::Wood, "die_wood"),
    (Body::Wings, "die_wings"),
    (Body::Armor, "die_armor"),
];

/// The bosses, by look: each has a call of its own.
const BOSSES: [&str; 7] = ["golem", "wraith", "hydra", "leviathan", "mushking", "dragon", "warlord"];

/// A boss's place in `BOSSES`.
fn boss(k: &facet_core::data::WaveKind) -> Option<usize> {
    BOSSES.iter().position(|b| k.boss && *b == k.look)
}

/// The body under a look, as its model shows it.
fn body(look: &str) -> Body {
    match look {
        "armored" | "gremlin" => Body::Armor,
        "swarm" | "bat" | "drake" => Body::Wings,
        "hydraling" | "brood" => Body::Shell,
        "shade" | "revenant" | "phantom" => Body::Bone,
        "mender" | "warded" => Body::Wood,
        "slime" | "slimelet" => Body::Slime,
        _ => Body::Soft,
    }
}

/// What an enemy was like the last time we looked.
struct Seen {
    shield: f32,
    sprinting: bool,
    hidden: bool,
}

/// A sound asked for this frame.
struct Wanted {
    id: Sfx,
    gain: f32,
    pitch: f32,
    /// Where on the board, if it has a place.
    at: Option<Vec3>,
    /// Seconds until it starts.
    wait: f32,
}

impl Sfx {
    fn rank(self) -> Rank {
        match self {
            Sfx::GemShot(_) | Sfx::GemHit(_) | Sfx::Special(_) | Sfx::Leap | Sfx::Boom | Sfx::Crit | Sfx::Die(_) | Sfx::Elite | Sfx::Split | Sfx::ShieldHit | Sfx::ShieldBreak | Sfx::Reveal | Sfx::Sprint | Sfx::Puff => Rank::Fight,
            Sfx::World(_) => Rank::World,
            Sfx::BossWave | Sfx::BossCall(_) | Sfx::BossFall => Rank::Boss,
            Sfx::Leak | Sfx::GateWarning | Sfx::Defeat => Rank::Warning,
            _ => Rank::You,
        }
    }

    /// For how long the music dips under it, in seconds.
    fn dips(self) -> f32 {
        match self {
            Sfx::Leak | Sfx::GateWarning => 1.0,
            Sfx::BossWave => 3.0,
            Sfx::BossFall | Sfx::Forge | Sfx::Power(_) => 1.8,
            _ => 0.0,
        }
    }
}

impl Audio {
    pub fn load(assets: &str, music_on: bool, sfx_on: bool) -> Audio {
        let mut files: Vec<(Sfx, String)> = vec![];
        for (g, name) in GEMS.iter().enumerate() {
            files.extend(cut(assets, Sfx::GemShot(g), &format!("{name}_shot")));
            files.extend(cut(assets, Sfx::GemHit(g), &format!("{name}_hit")));
        }
        for (k, (name, ..)) in SPECIALS.iter().enumerate() {
            files.extend(cut(assets, Sfx::Special(k), name));
        }
        for (k, theme) in THEMES.iter().enumerate() {
            files.extend(cut(assets, Sfx::World(k), &format!("world_{theme}")));
        }
        for (body, name) in BODIES {
            files.extend(cut(assets, Sfx::Die(body), name));
        }
        for (k, look) in BOSSES.iter().enumerate() {
            files.extend(cut(assets, Sfx::BossCall(k), &format!("boss_{look}")));
        }
        for (id, name) in SINGLES {
            files.extend(cut(assets, id, name));
        }
        // Read beside the game's start: nothing waits for it.
        let dir = std::path::Path::new(assets).join("sfx");
        let reading = std::thread::spawn(move || {
            let mut sounds: HashMap<Sfx, Vec<Take>> = HashMap::new();
            for (id, f) in files {
                match std::fs::read(dir.join(format!("{f}.ogg"))) {
                    Ok(bytes) => sounds.entry(id).or_default().push(desk::read(bytes)),
                    Err(e) => warn!("sound {f}: {e}"),
                }
            }
            sounds
        });

        Audio {
            desk: Desk::default(),
            stream: None,
            sounds: HashMap::new(),
            reading: Some(reading),
            tracks: HashMap::new(),
            music: HashMap::new(),
            music_on,
            sfx_on,
            classic: false,
            sting: None,
            hold_until: 0.0,
            music_gain: 0.8,
            world_gain: 1.0,
            sfx_gain: 0.8,
            current: None,
            fading: Vec::new(),
            last: HashMap::new(),
            queue: Vec::new(),
            budget: BURST,
            heard: HashMap::new(),
            before: HashMap::new(),
            now: 0.0,
            speed: 1,
            dip_until: 0.0,
            dip: 1.0,
            pick: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1),
            left_off: HashMap::new(),
            lengths: HashMap::new(),
            last_hit: None,
            seen: HashMap::new(),
            board: None,
            music_rng: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1),
        }
    }

    fn play(&mut self, id: Sfx, volume: f32, min_gap: f32) {
        self.place(id, volume, min_gap, None, 1.0);
    }

    /// What to play of all that was asked for: everything but the fight, and of that no more than
    /// there is room for, first what has not been heard for longest.
    fn choose(&mut self, dt: f32) -> Vec<Wanted> {
        self.budget = (self.budget + dt * BUSY).min(BURST);
        let (mut fight, mut all): (Vec<_>, Vec<_>) = std::mem::take(&mut self.queue).into_iter().partition(|w| w.id.rank() == Rank::Fight);
        let since = |w: &Wanted| self.heard.get(&w.id).copied().unwrap_or(f32::MIN);
        fight.sort_by(|a, b| since(a).total_cmp(&since(b)));
        for w in fight {
            if self.budget < 1.0 {
                break;
            }
            self.budget -= 1.0;
            self.heard.insert(w.id, self.now);
            all.push(w);
        }
        all
    }

    /// Plays a sound that has a place on the board.
    fn place(&mut self, id: Sfx, gain: f32, min_gap: f32, at: Option<Vec3>, pitch: f32) {
        if !self.sfx_on {
            return;
        }
        // Fast forward: first a thinner fight, then only what matters.
        let fight = id.rank() == Rank::Fight;
        if fight && self.speed >= 16 {
            return;
        }
        let min_gap = if fight && self.speed >= 4 { min_gap * 2.0 } else { min_gap };
        if let Some(&t) = self.last.get(&id)
            && self.now - t < min_gap
        {
            return;
        }
        self.last.insert(id, self.now);
        if id.dips() > 0.0 {
            self.dip_until = self.dip_until.max(self.now + id.dips());
        }
        self.queue.push(Wanted { id, gain, pitch, at, wait: 0.0 });
    }

    /// The unlock sound for an achievement of this tier.
    pub fn achievement(&mut self, tier: Tier) {
        self.play(Sfx::Achievement(tier), if tier == Tier::Hard { 0.85 } else { 0.7 }, 0.4);
    }

    /// Race: your place changed.
    pub fn rank(&mut self, up: bool) {
        self.play(if up { Sfx::RankUp } else { Sfx::RankDown }, 0.55, 0.5);
    }

    /// Race: a rival is out.
    pub fn rival_out(&mut self) {
        self.play(Sfx::RivalOut, 0.6, 0.3);
    }

    /// A short victory fanfare (Last One Standing won).
    pub fn fanfare(&mut self) {
        self.play(Sfx::Victory, 0.8, 0.0);
    }

    /// How loud the surroundings are just now: they dip together with the music.
    pub fn world_level(&self) -> f32 {
        self.world_gain * 1.25 * self.dip
    }

    /// A single sound of the surroundings of this theme.
    pub fn world(&mut self, theme: usize, gain: f32, at: Vec3) {
        self.place(Sfx::World(theme), gain, 0.0, Some(at), 1.0);
    }

    /// A number from 0 to 1 from the sounds' own dice.
    pub fn chance(&mut self) -> f32 {
        self.pick = self.pick.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.pick >> 8) % 1000) as f32 / 1000.0
    }

    pub fn click(&mut self) {
        self.play(Sfx::Click, 0.5, 0.03);
    }

    /// Listens to what happens to enemies without an event: shields struck and broken, hidden
    /// ones seen, sprints. `board` is the rival being watched, if any.
    pub fn watch(&mut self, game: &Game, board: Option<usize>) {
        if self.board != board || self.speed >= 16 || !self.sfx_on {
            self.seen.clear();
            self.board = board;
            if self.speed >= 16 || !self.sfx_on {
                return;
            }
        }
        let mut before = std::mem::take(&mut self.seen);
        for c in &game.creeps {
            let now = Seen { shield: c.shield, sprinting: c.sprinting(), hidden: c.invisible && c.revealed <= 0.0 };
            if let Some(was) = before.remove(&c.id) {
                let at = Some(Vec3::new(c.pos.x, 0.4, c.pos.y));
                if was.shield > 0.0 && now.shield <= 0.0 {
                    self.place(Sfx::ShieldBreak, FALL, 0.1, at, 1.0);
                } else if now.shield < was.shield {
                    self.place(Sfx::ShieldHit, FALL, 0.12, at, 1.0);
                }
                if was.hidden && !now.hidden {
                    self.place(Sfx::Reveal, FALL, 0.5, at, 1.0);
                }
                if now.sprinting && !was.sprinting {
                    self.place(Sfx::Sprint, FALL, 0.3, at, 1.0);
                }
            }
            self.seen.insert(c.id, now);
        }
    }

    pub fn event(&mut self, e: &Event, game: &Game) {
        let spot = |p: &facet_core::game::GVec2| Some(Vec3::new(p.x, 0.4, p.y));
        // A tower's voice, and its pitch and level: the better the gem, the fuller and lower.
        let voiced = |src: usize| {
            let t = game.tower(src)?;
            Some((voice(game.def(t.kind)), 1.07 - 0.045 * t.rank as f32, 0.85 + 0.09 * t.rank as f32))
        };
        match e {
            // (Each gem a little higher than the one before.)
            Event::Place { gem, pos } => self.place(Sfx::Place, 0.6, 0.0, spot(pos), 0.9 + 0.05 * *gem as f32),
            Event::Keep { pos, .. } => self.place(Sfx::Keep, 0.6, 0.0, spot(pos), 1.0),
            Event::Combine { pos, .. } => self.place(Sfx::Combine, 0.7, 0.0, spot(pos), 1.0),
            Event::Forge { .. } => self.play(Sfx::Forge, 0.7, 0.0),
            Event::Upgrade { pos: None, .. } => self.play(Sfx::Coins, 0.55, 0.0),
            Event::Upgrade { pos: Some(pos), .. } => self.place(Sfx::Upgrade, 0.6, 0.0, spot(pos), 1.0),
            Event::GateWarning => self.play(Sfx::GateWarning, 0.95, 1.0),
            Event::Shot { src } => {
                if let Some(((own, gem, _), pitch, full)) = voiced(*src) {
                    let at = spot(&game.center(*src));
                    let under = if own.is_some() { 0.6 } else { 1.0 };
                    self.place(Sfx::GemShot(gem), SHOT * full * under, 0.07, at, pitch);
                    if let Some(own) = own {
                        self.place(Sfx::Special(own), OWN * full, 0.2, at, 1.0 + (pitch - 1.0) * 0.4);
                    }
                }
            }
            // (The hit comes first, and is all there is to hear.)
            Event::Splash { pos, .. } if self.last_hit == Some((pos.x, pos.y)) => {}
            Event::Splash { pos, .. } => self.place(Sfx::Boom, FALL, 0.12, spot(pos), 1.0),
            Event::Chain => self.place(Sfx::Leap, HIT, 0.1, self.last_hit.map(|(x, y)| Vec3::new(x, 0.4, y)), 1.0),
            Event::Crit { pos, .. } => self.place(Sfx::Crit, HIT, 0.12, spot(pos), 1.0),
            Event::Death { boss: false, pos, kind, .. } => {
                let Some(k) = game.bal.waves.kinds.get(*kind) else { return };
                // The smaller, the higher.
                let pitch = (1.0 + (0.33 - k.size) * 1.4).clamp(0.85, 1.2);
                self.place(Sfx::Die(body(&k.look)), FALL, 0.06, spot(pos), pitch);
                if k.elite {
                    self.place(Sfx::Elite, FALL, 0.2, spot(pos), 1.0);
                }
                if k.split_count > 0 {
                    self.place(Sfx::Split, FALL, 0.1, spot(pos), pitch);
                }
            }
            Event::Death { boss: true, pos, kind, .. } => {
                self.place(Sfx::BossFall, 0.8, 0.0, spot(pos), 1.0);
                // Its call once more, lower, as it goes down.
                if let Some(b) = game.bal.waves.kinds.get(*kind).and_then(boss) {
                    self.place(Sfx::BossCall(b), 0.5, 0.0, spot(pos), 0.75);
                }
            }
            Event::Leak { .. } => self.play(Sfx::Leak, 0.8, 0.15),
            Event::WaveStart { boss: false, .. } => self.play(Sfx::WaveStart, 0.45, 0.0),
            Event::WaveStart { boss: true, name, .. } => {
                self.play(Sfx::BossWave, 0.75, 0.0);
                // A mixed wave is named after all that is in it.
                if let Some(b) = game.bal.waves.kinds.iter().filter(|k| name.contains(&k.name)).find_map(boss) {
                    self.play(Sfx::BossCall(b), 0.75, 0.0);
                    if let Some(w) = self.queue.last_mut().filter(|w| w.id == Sfx::BossCall(b)) {
                        w.wait = 1.7;
                    }
                }
            }
            Event::WaveClear => self.play(Sfx::WaveClear, 0.6, 0.0),
            Event::Victory | Event::Defeat => {
                let won = matches!(e, Event::Victory);
                if self.music_on {
                    self.sting = Some(if won { 0 } else { 1 });
                } else {
                    self.play(if won { Sfx::Victory } else { Sfx::Defeat }, 0.8, 0.0);
                }
            }
            Event::Error => self.play(Sfx::Error, 0.5, 0.15),
            Event::RockRemoved { pos } => self.place(Sfx::Rock, 0.6, 0.0, spot(pos), 1.0),
            Event::Puff { pos, .. } => self.place(Sfx::Puff, FALL, 0.15, spot(pos), 1.0),
            Event::Impact { pos, src } => {
                let v = voiced(*src);
                self.last_hit = v.map(|_| (pos.x, pos.y));
                if let Some(((_, _, gem), pitch, full)) = v {
                    self.place(Sfx::GemHit(gem), HIT * full, 0.06, spot(pos), pitch);
                }
            }
            Event::Power { power, pos } => self.place(Sfx::Power(*power), 0.85, 0.0, pos.as_ref().and_then(spot), 1.0),
        }
    }
}

/// All takes of a cut sound: `name_1`, `name_2` and so on.
fn cut(assets: &str, id: Sfx, name: &str) -> Vec<(Sfx, String)> {
    let dir = std::path::Path::new(assets).join("sfx/cut");
    (1..).map(|n| format!("{name}_{n}")).take_while(|f| dir.join(format!("{f}.ogg")).is_file()).map(|f| (id, format!("cut/{f}"))).collect()
}

/// How far to the side something on the board is heard, and how loud: as on screen, softer from
/// further away than the usual view and beside the picture.
fn placed(at: Vec3, cam: Option<(&Camera, &GlobalTransform)>) -> (f32, f32) {
    let Some((cam, eye)) = cam else { return (0.0, 1.0) };
    let far = eye.translation().distance(at);
    let Some(spot) = cam.world_to_ndc(eye, at) else { return (0.0, 0.5) };
    // (Behind the camera, left and right swap.)
    let side = if (0.0..=1.0).contains(&spot.z) { spot.x } else { -spot.x.signum() };
    let off = (spot.x.abs().max(spot.y.abs()) - 1.0).clamp(0.0, 1.0);
    ((side * 0.6).clamp(-0.7, 0.7), (USUAL / far.max(1.0)).powf(0.8).clamp(0.4, 1.35) * (1.0 - 0.5 * off))
}

/// The music that fits the current screen and game state.
fn mood(sim: &crate::Sim) -> Mood {
    let g = &sim.game;
    let t = g.map.theme.as_str();
    let theme = if THEMES.contains(&t) { t.to_string() } else { "meadow".into() };
    match sim.screen {
        crate::Screen::Title => Mood::Title,
        crate::Screen::Editor => Mood::Editor,
        crate::Screen::Playing => {
            let boss = g.creeps.iter().any(|c| c.boss) || g.wave_info(g.wave).boss;
            match g.phase {
                Phase::Wave if !g.endless && g.wave + 1 == g.length => Mood::Final,
                Phase::Wave if boss => Mood::Boss,
                Phase::Wave => Mood::Wave(g.wave),
                Phase::Victory if g.in_camp() => Mood::Build(theme),
                Phase::Victory if !sim.rivals.is_empty() && !facet_core::race::settle(g, &sim.rivals).is_some_and(|(won, _)| won) => Mood::Build(theme),
                Phase::Victory => Mood::End { won: true },
                Phase::GameOver => Mood::End { won: false },
                _ => Mood::Build(theme),
            }
        }
    }
}

/// The length of an Ogg Vorbis file in seconds, from its headers: the last page's sample
/// count over the sample rate (the decoder doesn't report it for these files).
fn ogg_length(bytes: &[u8]) -> Option<f32> {
    let id = bytes.windows(7).position(|w| w == b"\x01vorbis")?;
    let rate = u32::from_le_bytes(bytes.get(id + 12..id + 16)?.try_into().ok()?);
    let last = bytes.windows(4).rposition(|w| w == b"OggS")?;
    let samples = u64::from_le_bytes(bytes.get(last + 6..last + 14)?.try_into().ok()?);
    (rate > 0 && samples > 0 && samples < u64::MAX / 2).then(|| samples as f32 / rate as f32)
}

/// Plays queued sounds and crossfades the music to fit the game.
pub fn flush(
    mut commands: Commands,
    time: Res<Time>,
    server: Res<AssetServer>,
    sources: Res<Assets<AudioSource>>,
    mut loops: ResMut<Assets<Music>>,
    mut desks: ResMut<Assets<Desk>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    sim: Res<crate::Sim>,
    mut audio: ResMut<Audio>,
    mut sinks: Query<&mut AudioSink>,
) {
    let audio = &mut *audio;
    audio.now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.1);
    if audio.reading.as_ref().is_some_and(|r| r.is_finished())
        && let Some(Ok(read)) = audio.reading.take().map(|r| r.join())
    {
        for (id, takes) in read {
            audio.sounds.entry(id).or_default().extend(takes);
        }
    }
    if audio.stream.is_none() {
        let h = desks.add(audio.desk.clone());
        commands.spawn((AudioPlayer(h.clone()), PlaybackSettings::ONCE));
        audio.stream = Some(h);
    }
    let cam = cams.iter().next();
    for w in audio.choose(dt) {
        let mut roll = || {
            audio.pick = audio.pick.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (audio.pick >> 8) as usize
        };
        let (a, b, c) = (roll(), roll() % 1000, roll() % 1000);
        let Some(list) = audio.sounds.get(&w.id).filter(|l| !l.is_empty()) else { continue };
        // Any take but the last one.
        let n = match audio.before.get(&w.id) {
            Some(&last) if list.len() > 1 => (last + 1 + a % (list.len() - 1)) % list.len(),
            _ => a % list.len(),
        };
        audio.before.insert(w.id, n);
        let (pan, near) = w.at.map_or((0.0, 1.0), |at| placed(at, cam));
        // What is heard often is never quite the same.
        let (pitch, level) = if w.id.rank() <= Rank::Fight { (0.965 + 0.07 * b as f32 / 1000.0, 0.85 + 0.3 * c as f32 / 1000.0) } else { (1.0, 1.0) };
        audio.desk.play(Cue { take: list[n].clone(), gain: w.gain * near * level * 1.25 * if w.id.rank() == Rank::World { audio.world_gain } else { audio.sfx_gain }, pitch: w.pitch * pitch, pan, rank: w.id.rank(), wait: w.wait });
    }

    // Music: fade the old track out while the new one fades in.
    let goal = if audio.now < audio.dip_until { DIP } else { 1.0 };
    // (Down quickly, back gently.)
    audio.dip += (goal - audio.dip) * (dt * if goal < audio.dip { 12.0 } else { 2.5 }).min(1.0);
    let audio_music_gain = audio.music_gain * 1.25 * audio.dip;
    // A victory/defeat sting plays alone; the results music comes in as it rings out.
    if let Some(k) = audio.sting.take() {
        let (name, secs) = STINGS[k];
        let h: Handle<AudioSource> = server.load(track_file(name, audio.classic));
        let volume = Volume::Linear(MUSIC_VOLUME * audio_music_gain * 1.1);
        commands.spawn((AudioPlayer(h), PlaybackSettings { mode: PlaybackMode::Despawn, volume, ..default() }));
        audio.hold_until = audio.now + secs[audio.classic as usize] - 2.0;
    }
    let held = audio.now < audio.hold_until;
    let want = if audio.music_on && !held { Some(mood(&sim).track(audio.classic)) } else { None };
    if held && let Some(cur) = &mut audio.current {
        // Clear the way for the sting quickly.
        cur.vol = cur.vol.min(0.35);
    }
    if audio.current.as_ref().map(|p| &p.track) != want.as_ref() {
        let now = audio.now;
        if let Some(old) = audio.current.take() {
            // Remember where it got to (if it got going at all).
            if old.since.is_some() {
                audio.left_off.insert(old.track.clone(), old.at(now));
            }
            audio.fading.push(old);
        }
        if let Some(track) = want {
            // Tracks load the first time they're wanted.
            audio.tracks.entry(track.clone()).or_insert_with(|| server.load(track.clone()));
            // In a run, a track carries on where it left off; the first time, it starts
            // somewhere in its first three quarters. The title, the editor and the results
            // music play from the top, as written.
            let in_run = sim.screen == crate::Screen::Playing && !matches!(mood(&sim), Mood::End { .. });
            let seek = in_run.then(|| match audio.left_off.get(&track) {
                Some(&t) => t,
                None => {
                    audio.music_rng = audio.music_rng.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    // A fraction of the length, applied once the length is known.
                    -(((audio.music_rng >> 8) % 1000) as f32 / 1000.0 * 0.75)
                }
            });
            audio.current = Some(Playing { track, entity: None, vol: 0.0, seek, from: 0.0, since: None });
        }
    }
    let audio = &mut *audio;
    if let Some(cur) = &mut audio.current {
        if cur.entity.is_none()
            && let Some(src) = audio.tracks.get(&cur.track).and_then(|h| sources.get(h))
        {
            let h = audio.music.entry(cur.track.clone()).or_insert_with(|| loops.add(Music(src.clone()))).clone();
            audio.lengths.entry(cur.track.clone()).or_insert_with(|| ogg_length(&src.bytes).unwrap_or(0.0));
            cur.entity = Some(commands.spawn((AudioPlayer(h), PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::Linear(0.0), ..default() })).id());
        }
        if let Some(e) = cur.entity
            && let Ok(mut sink) = sinks.get_mut(e)
        {
            if cur.since.is_none() {
                // The sink is playing (still silent): seek, then fade in from there.
                let len = audio.lengths.get(&cur.track).copied().unwrap_or(0.0);
                cur.from = 0.0;
                if let Some(t) = cur.seek.take()
                    && len > 10.0
                {
                    // Negative: a fraction of the length (a first start); else wrap round the loop.
                    let t = if t < 0.0 { -t * len } else { t.rem_euclid(len) };
                    // Not right at the very end, where it would only loop back.
                    if t < len - 4.0 && sink.try_seek(std::time::Duration::from_secs_f32(t)).is_ok() {
                        cur.from = t;
                    }
                }
                cur.since = Some(audio.now);
            }
            cur.vol = (cur.vol + dt / 1.5).min(1.0);
            sink.set_volume(Volume::Linear(cur.vol * MUSIC_VOLUME * audio_music_gain));
        }
    }
    audio.fading.retain_mut(|p| {
        p.vol -= dt / 1.2;
        let Some(e) = p.entity else { return false };
        if p.vol <= 0.0 {
            commands.entity(e).despawn();
            return false;
        }
        if let Ok(mut sink) = sinks.get_mut(e) {
            sink.set_volume(Volume::Linear(p.vol * MUSIC_VOLUME * audio_music_gain));
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every track a mood can ask for exists, in both soundtracks, and none lies there unused.
    #[test]
    fn music_files_exist() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut moods = vec![Mood::Title, Mood::Editor, Mood::Boss, Mood::Final, Mood::End { won: true }, Mood::End { won: false }];
        moods.extend(THEMES.iter().map(|t| Mood::Build(t.to_string())));
        moods.extend([0, 1, 20, 21].map(Mood::Wave));
        for classic in [false, true] {
            let mut want: Vec<String> = moods.iter().map(|m| m.track(classic)).chain(STINGS.iter().map(|s| track_file(s.0, classic))).collect();
            want.sort();
            want.dedup();
            let dir = if classic { "music/classic" } else { "music" };
            let mut have: Vec<String> = std::fs::read_dir(assets.join(dir)).unwrap().map(|e| format!("{dir}/{}", e.unwrap().file_name().to_string_lossy())).filter(|f| f.ends_with(".ogg")).collect();
            have.sort();
            assert_eq!(want, have);
            for (name, secs) in STINGS {
                let len = ogg_length(&std::fs::read(assets.join(track_file(name, classic))).unwrap()).unwrap();
                assert!((len - secs[classic as usize]).abs() < 0.1, "{name} (classic {classic}) lasts {len} s");
            }
        }
    }

    /// Every music file decodes from start to finish, as long as its header says it is.
    #[test]
    fn music_decodes_fully() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/music");
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().chain(std::fs::read_dir(dir.join("classic")).unwrap()).map(|e| e.unwrap().path()).collect();
        files.retain(|p| p.extension().is_some_and(|e| e == "ogg"));
        files.sort();
        for p in files {
            let bytes = std::fs::read(&p).unwrap();
            let len = ogg_length(&bytes).unwrap();
            let src = AudioSource { bytes: bytes.into() };
            let d = src.decoder();
            let (rate, ch) = (d.sample_rate().get() as f32, d.channels().get() as f32);
            let n = d.count() as f32;
            let secs = n / rate / ch;
            eprintln!("{} header {len:.1}s decoded {secs:.1}s", p.display());
            assert!((secs - len).abs() < 0.5, "{} decodes {secs:.1}s of {len:.1}s", p.display());
        }
    }

    /// The looping source loops (and plays at all: Bevy's own loop was silent with Symphonia)
    /// and can seek.
    #[test]
    fn music_loops_and_seeks() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/music/victory_sting.ogg");
        let m = Music(AudioSource { bytes: std::fs::read(&p).unwrap().into() });
        let mut d = m.decoder();
        let per_sec = d.sample_rate().get() as usize * d.channels().get() as usize;
        // The sting is 8.1 s: 20 s of it is two loops and more.
        let v: Vec<f32> = d.by_ref().take(per_sec * 20).collect();
        assert_eq!(v.len(), per_sec * 20);
        assert!(v[per_sec * 9..per_sec * 10].iter().any(|x| x.abs() > 0.01), "silent after looping");
        assert!(d.try_seek(std::time::Duration::from_secs(2)).is_ok());
    }

    /// Every tower has sounds, with takes enough, that start at once and don't clip.
    #[test]
    fn cut_sounds_are_ready_to_play() {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        // (What sounds all the time needs several takes; the rest is rare, or once a run.)
        let mut names: Vec<(String, usize)> = GEMS.iter().flat_map(|g| [(format!("{g}_shot"), 4), (format!("{g}_hit"), 4)]).collect();
        names.extend(SPECIALS.iter().map(|s| (s.0.to_string(), 4)));
        names.extend(THEMES.iter().map(|t| (format!("world_{t}"), 5)));
        names.extend(BODIES.iter().map(|b| (b.1.to_string(), 4)));
        names.extend(BOSSES.iter().map(|b| (format!("boss_{b}"), 2)));
        names.extend(SINGLES.iter().map(|s| (s.1.to_string(), if s.0.rank() == Rank::Fight || matches!(s.0, Sfx::Click | Sfx::Place) { 4 } else { 1 })));
        for (name, need) in names {
            let takes = cut(assets, Sfx::Click, &name);
            assert!(takes.len() >= need, "{name}: {} takes", takes.len());
            for (_, f) in takes {
                let x = desk::read(std::fs::read(format!("{assets}/sfx/{f}.ogg")).unwrap());
                let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                let start = x.iter().position(|s| s.abs() > peak * 0.1).unwrap() as f32 / desk::RATE as f32;
                let secs = x.len() as f32 / desk::RATE as f32;
                assert!((0.15..0.97).contains(&peak) && (start < 0.006 || name.starts_with("world")) && (0.03..4.5).contains(&secs), "{f}: peak {peak}, starts at {start} s, lasts {secs} s");
            }
        }
    }

    /// Every kind of map has its surroundings, long enough not to be recognised, whose end meets
    /// their beginning.
    #[test]
    fn surroundings_loop() {
        for t in THEMES {
            let x = desk::read(std::fs::read(format!("{}/assets/sfx/world/{t}.ogg", env!("CARGO_MANIFEST_DIR"))).unwrap());
            assert!(x.len() > 30 * desk::RATE as usize, "{t}: {} s", x.len() / desk::RATE as usize);
            let loud = |x: &[f32]| (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
            let step = (x[0] - x[x.len() - 1]).abs();
            assert!(loud(&x) > 0.01 && step < loud(&x) * 2.0, "{t}: steps by {step} where it loops, loudness {}", loud(&x));
            // As loud before the seam as after it.
            let part = desk::RATE as usize / 5;
            let seam = loud(&x[..part]) / loud(&x[x.len() - part..]);
            assert!((0.4..2.5).contains(&seam), "{t}: {seam} times as loud after the seam");
        }
    }

    /// The orchestral tracks loop without a step or a sudden change of loudness.
    #[test]
    fn orchestral_music_loops_cleanly() {
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/music")).unwrap() {
            let p = f.unwrap().path();
            let name = p.to_string_lossy().to_string();
            if !name.ends_with(".ogg") || name.contains("sting") {
                continue;
            }
            let src = AudioSource { bytes: std::fs::read(&p).unwrap().into() };
            let x: Vec<f32> = src.decoder().collect();
            let loud = |x: &[f32]| (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
            let step = (x[0] - x[x.len() - 2]).abs().max((x[1] - x[x.len() - 1]).abs());
            assert!(step < loud(&x), "{name}: steps by {step} where it loops");
            let part = 44100;
            let seam = loud(&x[..part]) / loud(&x[x.len() - part..]);
            assert!((0.33..3.0).contains(&seam), "{name}: {seam} times as loud after the seam");
        }
    }

    /// No two special towers sound alike, and none is left without its own sound.
    #[test]
    fn every_tower_has_a_voice() {
        let (bal, _) = facet_core::data::Balance::load();
        let own: Vec<_> = bal.specials.iter().map(|d| voice(d).0.unwrap_or_else(|| panic!("{} has no sound", d.name))).collect();
        assert_eq!(own.iter().collect::<std::collections::HashSet<_>>().len(), bal.specials.len());
        assert_eq!(bal.gems.iter().map(|d| voice(d).1).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }

    /// Fast forward leaves out the fight but not the warnings.
    #[test]
    fn fast_forward_keeps_what_matters() {
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), true, true);
        audio.now = 10.0;
        audio.speed = 32;
        audio.place(Sfx::GemShot(0), 1.0, 0.0, None, 1.0);
        audio.play(Sfx::Leak, 1.0, 0.0);
        assert_eq!(audio.queue.iter().map(|w| w.id).collect::<Vec<_>>(), [Sfx::Leak]);
        assert!(audio.dip_until > audio.now);
    }

    /// However many towers fire, the fight stays countable, every kind gets its turn, and what
    /// matters is never left out.
    #[test]
    fn a_big_fight_stays_countable() {
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), true, true);
        let mut heard: HashMap<Sfx, usize> = HashMap::new();
        for k in 0..600 {
            audio.now = 1.0 + k as f32 / 60.0;
            for s in 0..SPECIALS.len() {
                audio.place(Sfx::Special(s), 1.0, 0.0, None, 1.0);
            }
            if k % 60 == 0 {
                audio.play(Sfx::Leak, 1.0, 0.0);
            }
            for w in audio.choose(1.0 / 60.0) {
                *heard.entry(w.id).or_default() += 1;
            }
        }
        assert_eq!(heard.remove(&Sfx::Leak), Some(10));
        let all: usize = heard.values().sum();
        assert!((100..=140).contains(&all), "{all} in ten seconds");
        assert!(heard.len() == SPECIALS.len() && heard.values().all(|n| *n >= 5), "{heard:?}");
    }

    /// Every boss has a call of its own, and shields, sprints and hidden enemies are heard once
    /// each when it happens.
    #[test]
    fn enemies_are_heard() {
        let (bal, _) = facet_core::data::Balance::load();
        let calls: Vec<_> = bal.waves.kinds.iter().filter(|k| k.boss).map(|k| boss(k).unwrap_or_else(|| panic!("{} has no call", k.name))).collect();
        assert_eq!(calls.iter().collect::<std::collections::HashSet<_>>().len(), calls.len());

        let mut g = Game::new(bal, facet_core::data::MapDef::load_all().0.remove(0), 0);
        while g.creeps.is_empty() {
            if !facet_core::bot::act_as(&mut g, facet_core::bot::Skill::Amateur, 0) {
                g.step();
            }
        }
        g.creeps.truncate(1);
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), true, true);
        audio.now = 10.0;
        let mut hear = |g: &Game| {
            audio.now += 1.0;
            audio.watch(g, None);
            std::mem::take(&mut audio.queue).iter().map(|w| w.id).collect::<Vec<_>>()
        };
        (g.creeps[0].shield, g.creeps[0].max_shield, g.creeps[0].invisible, g.creeps[0].revealed) = (10.0, 10.0, true, 0.0);
        assert_eq!(hear(&g), []);
        g.creeps[0].shield = 4.0;
        assert_eq!(hear(&g), [Sfx::ShieldHit]);
        g.creeps[0].shield = 0.0;
        g.creeps[0].revealed = 1.0;
        assert_eq!(hear(&g), [Sfx::ShieldBreak, Sfx::Reveal]);
        assert_eq!(hear(&g), []);
    }
}
