//! Sound: recorded CC0 effects (Kenney) and music from `assets/`, plus a few
//! synthesized effects (shots, zaps, gongs, fanfares) that are generated at startup.

use std::f32::consts::TAU;

use std::collections::HashMap;

use bevy::audio::{AudioSinkPlayback, ChannelCount, Decodable, PlaybackMode, Sample, SampleRate, Source, Volume};
use bevy::prelude::*;
use facet_core::game::{Event, Game, Phase};
use crate::view::{Attack, attack_style};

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

fn wav(samples: &[f32]) -> Vec<u8> {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
    let norm = if peak > 0.95 { 0.95 / peak } else { 1.0 };
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&(((s * norm).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

// ---------- Music ----------

/// An ambient loop: soft pad chords, a plucked crystal arpeggio and a sine bass.

// ---------- Player ----------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Sfx {
    Place(usize),
    Keep,
    Combine,
    Forge,
    ForgeBell,
    Shot(Attack),
    GateWarning,
    Boom,
    Zap,
    Crit,
    Death,
    BossDeath,
    BossThud,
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
    sounds: HashMap<Sfx, Vec<Handle<AudioSource>>>,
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
    queue: Vec<(Sfx, f32)>,
    now: f32,
    pick: u32,
    /// Where each in-game track left off, so coming back to it carries on rather than
    /// replaying its opening (seconds; wrapped by the track's length).
    left_off: HashMap<String, f32>,
    /// Track lengths, read from the files once loaded.
    lengths: HashMap<String, f32>,
    /// Picks where a track first starts; seeded from the clock so runs differ.
    music_rng: u32,
}

const MUSIC_VOLUME: f32 = 0.42;
const THEMES: [&str; 5] = ["meadow", "autumn", "ash", "marsh", "snow"];

fn source(samples: &[f32]) -> AudioSource {
    AudioSource { bytes: wav(samples).into() }
}

impl Audio {
    pub fn load(assets: &mut Assets<AudioSource>, server: &AssetServer, gem_count: usize, music_on: bool, sfx_on: bool) -> Audio {
        let mut sounds: HashMap<Sfx, Vec<Handle<AudioSource>>> = HashMap::new();
        let mut synth = |id: Sfx, samples: Vec<f32>| {
            sounds.entry(id).or_default().push(assets.add(source(&samples)));
        };
        synth(
            Sfx::Forge,
            add(
                notes(&[(69.0, 0.0), (76.0, 0.08), (81.0, 0.16), (85.0, 0.24), (88.0, 0.32), (93.0, 0.40)], 1.2, 3.5),
                noise(1.0, 3.0, 0.9).into_iter().map(|s| s * 0.08).collect(),
            ),
        );
        synth(Sfx::Shot(Attack::Orb), sweep(1400.0, 700.0, 0.06, 30.0, tri));
        synth(Sfx::Shot(Attack::Fire), sweep(460.0, 110.0, 0.09, 26.0, tri));
        synth(Sfx::Shot(Attack::Frost), bell(1580.0, 0.1, 28.0));
        synth(Sfx::Shot(Attack::Poison), sweep(350.0, 720.0, 0.07, 35.0, sine));
        synth(Sfx::Shot(Attack::Spark), sweep(2050.0, 500.0, 0.045, 42.0, tri));
        synth(Sfx::Shot(Attack::Lance), sweep(1090.0, 1760.0, 0.06, 32.0, sine));
        synth(Sfx::Shot(Attack::Shard), bell(950.0, 0.09, 34.0));
        synth(Sfx::GateWarning, notes(&[(69.0, 0.0), (76.0, 0.16)], 0.35, 10.0));
        synth(Sfx::Zap, sweep(2200.0, 400.0, 0.12, 12.0, square));
        synth(Sfx::BossDeath, add(noise(1.2, 3.5, 0.08), sweep(120.0, 30.0, 1.2, 2.5, sine)));
        synth(Sfx::WaveStart, add(bell(midi(45.0), 1.6, 2.2), bell(midi(57.0), 1.6, 2.6)));
        {
            let mut drums = vec![0.0; len(1.6)];
            for (k, at) in [0.0, 0.32, 0.64].iter().enumerate() {
                let hit = add(sweep(90.0 - k as f32 * 10.0, 40.0, 0.5, 6.0, sine), noise(0.15, 25.0, 0.2));
                mix(&mut drums, &hit, *at, 1.0, false);
            }
            synth(Sfx::BossWave, drums);
        }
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

        let mut rec = |id: Sfx, files: &[&str]| {
            for f in files {
                sounds.entry(id).or_default().push(server.load(format!("sfx/{f}.ogg")));
            }
        };
        let glass = ["impactGlass_light_000", "impactGlass_light_001", "impactGlass_light_002", "impactGlass_light_003", "impactGlass_light_004"];
        for g in 0..gem_count {
            rec(Sfx::Place(g), &[glass[g % glass.len()]]);
        }
        rec(Sfx::Keep, &["confirmation_001", "glass_001"]);
        rec(Sfx::Combine, &["impactGlass_heavy_000", "impactGlass_heavy_001"]);
        rec(Sfx::ForgeBell, &["impactBell_heavy_000"]);
        rec(Sfx::Boom, &["impactMining_000", "impactMining_002"]);
        rec(Sfx::Crit, &["impactMetal_light_000", "impactMetal_light_001"]);
        rec(Sfx::Death, &["impactSoft_medium_000", "impactSoft_medium_001", "impactSoft_medium_002", "impactSoft_medium_003"]);
        rec(Sfx::BossThud, &["impactPlate_heavy_000"]);
        rec(Sfx::Leak, &["error_006"]);
        rec(Sfx::WaveClear, &["confirmation_002"]);
        rec(Sfx::Coins, &["handleCoins", "handleCoins2"]);
        rec(Sfx::Upgrade, &["impactBell_heavy_001", "impactBell_heavy_002"]);
        rec(Sfx::Error, &["error_001"]);
        rec(Sfx::Rock, &["impactMining_001"]);
        rec(Sfx::Click, &["click_002"]);

        let _ = server;
        Audio {
            sounds,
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
            now: 0.0,
            pick: 0,
            left_off: HashMap::new(),
            lengths: HashMap::new(),
            music_rng: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1),
        }
    }

    fn play(&mut self, id: Sfx, volume: f32, min_gap: f32) {
        if !self.sfx_on {
            return;
        }
        let group = if matches!(id, Sfx::Shot(_)) { Sfx::Shot(Attack::Orb) } else { id };
        if let Some(&t) = self.last.get(&group)
            && self.now - t < min_gap
        {
            return;
        }
        self.last.insert(group, self.now);
        self.queue.push((id, volume));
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

    pub fn event(&mut self, e: &Event, game: &Game) {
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
                // Share the original rate limit across all attack sounds.
                if let Some(tower) = game.tower(*src) {
                    self.play(Sfx::Shot(attack_style(game.def(tower.kind))), 0.08, 0.07);
                }
            }
            Event::Splash { .. } => self.play(Sfx::Boom, 0.3, 0.12),
            Event::Chain => self.play(Sfx::Zap, 0.12, 0.1),
            Event::Crit { .. } => self.play(Sfx::Crit, 0.35, 0.1),
            Event::Death { boss: false, .. } => self.play(Sfx::Death, 0.4, 0.06),
            Event::Death { boss: true, .. } => {
                self.play(Sfx::BossDeath, 0.8, 0.0);
                self.play(Sfx::BossThud, 0.9, 0.0);
            }
            Event::Leak { .. } => self.play(Sfx::Leak, 0.6, 0.15),
            Event::WaveStart { boss: false, .. } => self.play(Sfx::WaveStart, 0.45, 0.0),
            Event::WaveStart { boss: true, .. } => self.play(Sfx::BossWave, 0.85, 0.0),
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
            Event::Puff { .. } => self.play(Sfx::Zap, 0.25, 0.2),
            Event::Impact { .. } => {}
            Event::Power { power, .. } => self.play(Sfx::Power(*power), 0.9, 0.0),
        }
    }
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
    sim: Res<crate::Sim>,
    mut audio: ResMut<Audio>,
    mut sinks: Query<&mut AudioSink>,
) {
    let audio = &mut *audio;
    audio.now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.1);
    let queue = std::mem::take(&mut audio.queue);
    for (id, vol) in queue {
        if let Some(list) = audio.sounds.get(&id)
            && !list.is_empty()
        {
            audio.pick = audio.pick.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let h = list[(audio.pick >> 8) as usize % list.len()].clone();
            commands.spawn((AudioPlayer(h), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(vol * audio.sfx_gain * 1.25), ..default() }));
        }
    }

    // Music: fade the old track out while the new one fades in.
    let audio_music_gain = audio.music_gain * 1.25;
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
}
