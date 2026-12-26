//! Sound: which effect goes with what happens, how loud and from where, and the music. The
//! effects play through `desk.rs`. They are CC0 recordings: `sfx/cut/` is made by
//! `scripts/cut_sounds.py`, the rest is Kenney's; some older ones are still generated at startup.

use std::f32::consts::TAU;

use std::collections::HashMap;

use bevy::audio::{AudioSinkPlayback, ChannelCount, Decodable, PlaybackMode, Sample, SampleRate, Source, Volume};
use bevy::prelude::*;
use facet_core::data::TowerDef;
use facet_core::game::{Event, Game, Phase};
use crate::desk::{self, Cue, Desk, Rank, Take};
use crate::shots::{Attack, attack};

const RATE: u32 = 22050;

// ---------- Synthesis helpers ----------

fn len(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

fn t_of(i: usize) -> f32 {
    i as f32 / RATE as f32
}

fn midi(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// Mixes `src` into `dst` starting at `at` seconds, scaled by `gain`, wrapping around
/// if `wrap` (used for seamless music loops).
fn mix(dst: &mut [f32], src: &[f32], at: f32, gain: f32, wrap: bool) {
    let start = len(at);
    let n = dst.len();
    for (k, s) in src.iter().enumerate() {
        let i = start + k;
        if i < n {
            dst[i] += s * gain;
        } else if wrap {
            dst[i % n] += s * gain;
        }
    }
}

/// A decaying sine "bell" with a couple of inharmonic partials: the basic crystal sound.
fn bell(freq: f32, secs: f32, decay: f32) -> Vec<f32> {
    (0..len(secs))
        .map(|i| {
            let t = t_of(i);
            let env = (-t * decay).exp() * (t * 400.0).min(1.0);
            env * ((TAU * freq * t).sin() * 0.6 + (TAU * freq * 2.76 * t).sin() * 0.25 + (TAU * freq * 5.4 * t).sin() * 0.1)
        })
        .collect()
}

/// A pitch sweep with a given waveform shape.
fn sweep(f0: f32, f1: f32, secs: f32, decay: f32, shape: fn(f32) -> f32) -> Vec<f32> {
    let n = len(secs);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = t_of(i);
            let k = i as f32 / n as f32;
            let f = f0 * (f1 / f0).powf(k);
            phase += f / RATE as f32;
            let env = (-t * decay).exp() * (t * 600.0).min(1.0) * (1.0 - k).min(1.0);
            env * shape(phase)
        })
        .collect()
}

fn sine(p: f32) -> f32 {
    (TAU * p).sin()
}
fn tri(p: f32) -> f32 {
    4.0 * (p - (p + 0.5).floor()).abs() - 1.0
}
fn square(p: f32) -> f32 {
    if p.fract() < 0.5 { 0.6 } else { -0.6 }
}

/// Low-passed noise burst.
fn noise(secs: f32, decay: f32, smooth: f32) -> Vec<f32> {
    let mut y = 0.0f32;
    (0..len(secs))
        .map(|i| {
            let t = t_of(i);
            let x = facet_core::rng::gen_range(-1.0f32, 1.0);
            y += (x - y) * smooth;
            y * (-t * decay).exp() * 2.0
        })
        .collect()
}

fn add(a: Vec<f32>, b: Vec<f32>) -> Vec<f32> {
    let n = a.len().max(b.len());
    (0..n).map(|i| a.get(i).unwrap_or(&0.0) + b.get(i).unwrap_or(&0.0)).collect()
}

fn notes(seq: &[(f32, f32)], note_len: f32, decay: f32) -> Vec<f32> {
    let total = seq.iter().map(|s| s.1).fold(0.0, f32::max) + note_len;
    let mut out = vec![0.0; len(total)];
    for &(n, at) in seq {
        mix(&mut out, &bell(midi(n), note_len, decay), at, 0.5, false);
    }
    out
}

// ---------- Music ----------

// ---------- Player ----------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Sfx {
    Place(usize),
    Keep,
    Combine,
    Forge,
    ForgeBell,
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
    Power(facet_core::game::Power),
    /// Race: your place went up / down; a rival ran out of lives.
    RankUp,
    RankDown,
    RivalOut,
    /// Achievement unlocked, by tier: a pop, a chime, a fanfare.
    Achievement(facet_core::trophy::Tier),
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
    /// The last wave of the run (`boss` if it has one).
    Final { wave: u32, boss: bool },
    /// The run is over; the theme is the map's, for the classic soundtrack.
    End { won: bool, theme: String },
}

/// Victory/defeat stings in the new soundtrack: file and length in seconds. The results music
/// waits until the sting has nearly rung out.
const STINGS: [(&str, f32); 2] = [("victory_sting", 8.4), ("defeat_sting", 9.8)];

impl Mood {
    /// The track file (without folder or extension) for this mood in the chosen soundtrack.
    /// The classic soundtrack has fewer tracks and plays what it always did.
    fn track(&self, classic: bool) -> String {
        let wave = |n: u32| if n % 2 == 0 { "wave1" } else { "wave2" };
        let name = match (self, classic) {
            (Mood::Title, _) | (Mood::Editor, true) => "title".into(),
            (Mood::Editor, false) => "editor".into(),
            (Mood::Build(theme), _) | (Mood::End { theme, .. }, true) => format!("build_{theme}"),
            // Long runs: from wave 21 the late theme takes every other wave.
            (Mood::Wave(n), false) if *n >= 20 && n % 2 == 0 => "wave_late".into(),
            (Mood::Wave(n), _) => wave(*n).into(),
            (Mood::Boss, _) | (Mood::Final { boss: true, .. }, true) => "boss".into(),
            (Mood::Final { wave: n, .. }, true) => wave(*n).into(),
            (Mood::Final { .. }, false) => "final_wave".into(),
            (Mood::End { won, .. }, false) => if *won { "victory" } else { "defeat" }.into(),
        };
        if classic { format!("music/{name}.ogg") } else { format!("music/new/{name}.ogg") }
    }
}

/// A music track that loops by itself and can seek. Bevy's own looping buffers the track,
/// which can't seek, and with the Symphonia decoder plays nothing at all (rodio 0.22).
#[derive(Asset, TypePath, Clone)]
pub struct Music(AudioSource);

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
const THEMES: [&str; 5] = ["meadow", "autumn", "ash", "marsh", "snow"];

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
const SINGLES: [(Sfx, &str); 11] = [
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
    pub fn load(assets: &str, gem_count: usize, music_on: bool, sfx_on: bool) -> Audio {
        let mut sounds: HashMap<Sfx, Vec<Take>> = HashMap::new();
        let mut synth = |id: Sfx, samples: Vec<f32>| {
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let level = if peak > 0.95 { 0.95 / peak } else { 1.0 };
            let samples: Vec<f32> = samples.iter().map(|s| s * level).collect();
            sounds.entry(id).or_default().push(desk::take(&samples, RATE));
        };
        synth(
            Sfx::Forge,
            add(
                notes(&[(69.0, 0.0), (76.0, 0.08), (81.0, 0.16), (85.0, 0.24), (88.0, 0.32), (93.0, 0.40)], 1.2, 3.5),
                noise(1.0, 3.0, 0.9).into_iter().map(|s| s * 0.08).collect(),
            ),
        );
        synth(Sfx::GateWarning, notes(&[(69.0, 0.0), (76.0, 0.16)], 0.35, 10.0));
        synth(Sfx::WaveStart, add(bell(midi(45.0), 1.6, 2.2), bell(midi(57.0), 1.6, 2.6)));
        synth(
            Sfx::Victory,
            notes(&[(69.0, 0.0), (73.0, 0.15), (76.0, 0.3), (81.0, 0.45), (85.0, 0.6), (88.0, 0.75), (93.0, 0.9)], 1.8, 2.5),
        );
        synth(Sfx::Defeat, notes(&[(69.0, 0.0), (65.0, 0.3), (62.0, 0.6), (57.0, 0.9)], 1.6, 2.5));
        {
            use facet_core::game::Power;
            // Starfall: a falling whistle, then the impact.
            let mut star = vec![0.0; len(1.6)];
            mix(&mut star, &sweep(2400.0, 500.0, 0.55, 1.5, tri).into_iter().map(|s| s * 0.35).collect::<Vec<_>>(), 0.0, 1.0, false);
            mix(&mut star, &add(noise(1.0, 3.5, 0.1), sweep(110.0, 35.0, 1.0, 2.8, sine)), 0.5, 1.0, false);
            synth(Sfx::Power(Power::Starfall), star);
            // Frost: a crackle of high glassy notes.
            synth(Sfx::Power(Power::Frost), add(notes(&[(96.0, 0.0), (100.0, 0.04), (103.0, 0.08), (108.0, 0.12), (103.0, 0.2)], 1.0, 4.5), noise(0.6, 6.0, 0.9).into_iter().map(|s| s * 0.12).collect()));
            // Revealing Light: a bright chord swelling.
            synth(Sfx::Power(Power::Light), notes(&[(76.0, 0.0), (80.0, 0.05), (83.0, 0.1), (88.0, 0.15), (92.0, 0.25)], 1.8, 1.8));
            // Skyhook: a whoosh pulling down, and a thud.
            synth(Sfx::Power(Power::Skyhook), add(sweep(900.0, 120.0, 0.6, 2.0, square).into_iter().map(|s| s * 0.4).collect(), sweep(90.0, 40.0, 0.5, 6.0, sine)));
        }
        synth(Sfx::RankUp, notes(&[(76.0, 0.0), (83.0, 0.08)], 0.7, 5.0));
        synth(Sfx::RankDown, notes(&[(71.0, 0.0), (64.0, 0.1)], 0.7, 5.0));
        synth(Sfx::RivalOut, add(sweep(160.0, 50.0, 0.7, 4.0, sine), notes(&[(57.0, 0.05), (52.0, 0.25)], 1.0, 3.0)));
        {
            use facet_core::trophy::Tier;
            // A soft "pop" under every unlock.
            let pop = || add(sweep(220.0, 90.0, 0.18, 14.0, sine), noise(0.05, 60.0, 0.5).into_iter().map(|s| s * 0.3).collect());
            synth(Sfx::Achievement(Tier::Easy), add(pop(), notes(&[(79.0, 0.03), (84.0, 0.12)], 1.1, 4.0)));
            let mut medium = add(pop(), notes(&[(76.0, 0.03), (79.0, 0.10), (84.0, 0.17), (88.0, 0.26)], 1.4, 3.2));
            mix(&mut medium, &bell(midi(96.0), 1.2, 3.0), 0.3, 0.18, false);
            synth(Sfx::Achievement(Tier::Medium), medium);
            // Rare: a swell, a quick run up, and a ringing chord with sparkles on top.
            let mut rare = vec![0.0; len(3.2)];
            mix(&mut rare, &sweep(70.0, 140.0, 0.5, 2.0, sine), 0.0, 0.6, false);
            mix(&mut rare, &pop(), 0.0, 1.0, false);
            mix(&mut rare, &notes(&[(72.0, 0.0), (76.0, 0.06), (79.0, 0.12), (84.0, 0.18), (88.0, 0.24), (91.0, 0.30)], 1.0, 4.0), 0.05, 0.9, false);
            for (n, at) in [(84.0, 0.42), (88.0, 0.42), (91.0, 0.42), (96.0, 0.42)] {
                mix(&mut rare, &bell(midi(n), 2.6, 1.6), at, 0.32, false);
            }
            for (k, n) in [100.0, 103.0, 98.0, 105.0, 101.0].iter().enumerate() {
                mix(&mut rare, &bell(midi(*n), 0.6, 7.0), 0.55 + k as f32 * 0.11, 0.12, false);
            }
            mix(&mut rare, &noise(1.6, 2.2, 0.95).into_iter().map(|s| s * 0.05).collect::<Vec<_>>(), 0.4, 1.0, false);
            synth(Sfx::Achievement(Tier::Hard), rare);
        }

        let mut files: Vec<(Sfx, String)> = vec![];
        let mut rec = |id: Sfx, names: &[&str]| files.extend(names.iter().map(|f| (id, f.to_string())));
        let glass = ["impactGlass_light_000", "impactGlass_light_001", "impactGlass_light_002", "impactGlass_light_003", "impactGlass_light_004"];
        for g in 0..gem_count {
            rec(Sfx::Place(g), &[glass[g % glass.len()]]);
        }
        rec(Sfx::Keep, &["confirmation_001", "glass_001"]);
        rec(Sfx::Combine, &["impactGlass_heavy_000", "impactGlass_heavy_001"]);
        rec(Sfx::ForgeBell, &["impactBell_heavy_000"]);
        rec(Sfx::Boom, &["impactMining_000", "impactMining_002"]);
        rec(Sfx::Leak, &["error_006"]);
        rec(Sfx::WaveClear, &["confirmation_002"]);
        rec(Sfx::Coins, &["handleCoins", "handleCoins2"]);
        rec(Sfx::Upgrade, &["impactBell_heavy_001", "impactBell_heavy_002"]);
        rec(Sfx::Error, &["error_001"]);
        rec(Sfx::Rock, &["impactMining_001"]);
        rec(Sfx::Click, &["click_002"]);

        for (g, name) in GEMS.iter().enumerate() {
            files.extend(cut(assets, Sfx::GemShot(g), &format!("{name}_shot")));
            files.extend(cut(assets, Sfx::GemHit(g), &format!("{name}_hit")));
        }
        for (k, (name, ..)) in SPECIALS.iter().enumerate() {
            files.extend(cut(assets, Sfx::Special(k), name));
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
            sounds,
            reading: Some(reading),
            tracks: HashMap::new(),
            music: HashMap::new(),
            music_on,
            sfx_on,
            classic: false,
            sting: None,
            hold_until: 0.0,
            music_gain: 0.8,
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
            pick: 1,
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
    pub fn achievement(&mut self, tier: facet_core::trophy::Tier) {
        self.play(Sfx::Achievement(tier), if tier == facet_core::trophy::Tier::Hard { 0.85 } else { 0.7 }, 0.4);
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

    pub fn click(&mut self) {
        self.play(Sfx::Click, 0.35, 0.03);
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
            Event::Place { gem, .. } => self.play(Sfx::Place(*gem), 0.7, 0.0),
            Event::Keep { .. } => self.play(Sfx::Keep, 0.6, 0.0),
            Event::Combine { .. } => self.play(Sfx::Combine, 0.8, 0.0),
            Event::Forge { .. } => {
                self.play(Sfx::Forge, 0.7, 0.0);
                self.play(Sfx::ForgeBell, 0.7, 0.0);
            }
            Event::Upgrade { pos: None, .. } => self.play(Sfx::Coins, 0.7, 0.0),
            Event::Upgrade { .. } => self.play(Sfx::Upgrade, 0.7, 0.0),
            Event::GateWarning => self.play(Sfx::GateWarning, 0.55, 1.0),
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
            Event::Splash { pos, .. } => self.place(Sfx::Boom, 0.3, 0.12, spot(pos), 1.0),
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
            Event::Leak { .. } => self.play(Sfx::Leak, 0.6, 0.15),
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
                if self.music_on && !self.classic {
                    self.sting = Some(if won { 0 } else { 1 });
                } else {
                    self.play(if won { Sfx::Victory } else { Sfx::Defeat }, 0.8, 0.0);
                }
            }
            Event::Error => self.play(Sfx::Error, 0.5, 0.15),
            Event::RockRemoved { .. } => self.play(Sfx::Rock, 0.7, 0.0),
            Event::Puff { pos, .. } => self.place(Sfx::Puff, FALL, 0.15, spot(pos), 1.0),
            Event::Impact { pos, src } => {
                let v = voiced(*src);
                self.last_hit = v.map(|_| (pos.x, pos.y));
                if let Some(((_, _, gem), pitch, full)) = v {
                    self.place(Sfx::GemHit(gem), HIT * full, 0.06, spot(pos), pitch);
                }
            }
            Event::Power { power, .. } => self.play(Sfx::Power(*power), 0.9, 0.0),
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
                Phase::Wave if !g.endless && g.wave + 1 == g.length => Mood::Final { wave: g.wave, boss },
                Phase::Wave if boss => Mood::Boss,
                Phase::Wave => Mood::Wave(g.wave),
                Phase::Victory if g.in_camp() => Mood::Build(theme),
                Phase::Victory if !sim.rivals.is_empty() && !facet_core::race::settle(g, &sim.rivals).is_some_and(|(won, _)| won) => Mood::Build(theme),
                Phase::Victory => Mood::End { won: true, theme },
                Phase::GameOver => Mood::End { won: false, theme },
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
        let (pitch, level) = if w.id.rank() == Rank::Fight { (0.965 + 0.07 * b as f32 / 1000.0, 0.85 + 0.3 * c as f32 / 1000.0) } else { (1.0, 1.0) };
        audio.desk.play(Cue { take: list[n].clone(), gain: w.gain * near * level * audio.sfx_gain * 1.25, pitch: w.pitch * pitch, pan, rank: w.id.rank(), wait: w.wait });
    }

    // Music: fade the old track out while the new one fades in.
    let goal = if audio.now < audio.dip_until { DIP } else { 1.0 };
    // (Down quickly, back gently.)
    audio.dip += (goal - audio.dip) * (dt * if goal < audio.dip { 12.0 } else { 2.5 }).min(1.0);
    let audio_music_gain = audio.music_gain * 1.25 * audio.dip;
    // A victory/defeat sting plays alone; the results music comes in as it rings out.
    if let Some(k) = audio.sting.take() {
        let (name, secs) = STINGS[k];
        let h: Handle<AudioSource> = server.load(format!("music/new/{name}.ogg"));
        let volume = Volume::Linear(MUSIC_VOLUME * audio_music_gain * 1.1);
        commands.spawn((AudioPlayer(h), PlaybackSettings { mode: PlaybackMode::Despawn, volume, ..default() }));
        audio.hold_until = audio.now + secs - 2.0;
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

    /// Every track a mood can ask for exists, in both soundtracks.
    #[test]
    fn music_files_exist() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut moods = vec![Mood::Title, Mood::Editor, Mood::Boss];
        for t in THEMES {
            moods.push(Mood::Build(t.into()));
            moods.push(Mood::End { won: true, theme: t.into() });
            moods.push(Mood::End { won: false, theme: t.into() });
        }
        for n in [0, 1, 20, 21] {
            moods.push(Mood::Wave(n));
            moods.push(Mood::Final { wave: n, boss: n % 2 == 0 });
        }
        for m in &moods {
            for classic in [false, true] {
                let p = m.track(classic);
                assert!(assets.join(&p).is_file(), "{m:?} (classic {classic}) wants missing {p}");
            }
        }
        for (name, _) in STINGS {
            assert!(assets.join(format!("music/new/{name}.ogg")).is_file());
        }
    }

    /// Every music file decodes from start to finish, as long as its header says it is.
    #[test]
    fn music_decodes_fully() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/music");
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().chain(std::fs::read_dir(dir.join("new")).unwrap()).map(|e| e.unwrap().path()).collect();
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
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/music/new/victory_sting.ogg");
        let m = Music(AudioSource { bytes: std::fs::read(&p).unwrap().into() });
        let mut d = m.decoder();
        let per_sec = d.sample_rate().get() as usize * d.channels().get() as usize;
        // The sting is 8.4 s: 20 s of it is two loops and more.
        let v: Vec<f32> = d.by_ref().take(per_sec * 20).collect();
        assert_eq!(v.len(), per_sec * 20);
        assert!(v[per_sec * 9..per_sec * 10].iter().any(|x| x.abs() > 0.01), "silent after looping");
        assert!(d.try_seek(std::time::Duration::from_secs(2)).is_ok());
    }

    /// Every tower has sounds, with takes enough, that start at once and don't clip.
    #[test]
    fn cut_sounds_are_ready_to_play() {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        let mut names: Vec<String> = GEMS.iter().flat_map(|g| [format!("{g}_shot"), format!("{g}_hit")]).collect();
        names.extend(SPECIALS.iter().map(|s| s.0.to_string()));
        names.extend(BODIES.iter().map(|b| b.1.to_string()));
        names.extend(SINGLES.iter().map(|s| s.1.to_string()));
        names.extend(BOSSES.iter().map(|b| format!("boss_{b}")));
        for name in names {
            let takes = cut(assets, Sfx::Click, &name);
            // (A boss comes every ten waves; the rest is heard all the time.)
            assert!(takes.len() >= if name.starts_with("boss_") { 2 } else { 4 }, "{name}: {} takes", takes.len());
            for (_, f) in takes {
                let x = desk::read(std::fs::read(format!("{assets}/sfx/{f}.ogg")).unwrap());
                let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                let start = x.iter().position(|s| s.abs() > peak * 0.1).unwrap() as f32 / desk::RATE as f32;
                let secs = x.len() as f32 / desk::RATE as f32;
                assert!((0.2..0.97).contains(&peak) && start < 0.006 && (0.03..4.5).contains(&secs), "{f}: peak {peak}, starts at {start} s, lasts {secs} s");
            }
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
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), 6, true, true);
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
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), 6, true, true);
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
        let mut audio = Audio::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"), 6, true, true);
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
