//! The mixing desk: every sound effect plays through one stream that never ends. Here each sound
//! gets its place, pitch and level, the least important make way when too many play at once, and
//! a limiter keeps the sum from clipping.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

pub const RATE: u32 = 48_000;
/// At most this many sounds at once.
const VOICES: usize = 24;
/// The desk works through this many moments at a time (under 3 ms).
const BLOCK: usize = 128;
/// No louder than this: the music, up to about a third of full, and the surroundings are added to it.
const CEILING: f32 = 0.58;

/// A recording in memory: one channel at `RATE`.
pub type Take = Arc<[f32]>;

/// What wins when too much plays at once, least first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rank {
    World,
    Fight,
    Boss,
    You,
    Warning,
}

/// A sound to play now.
#[derive(Clone)]
pub struct Cue {
    pub take: Take,
    pub gain: f32,
    /// 1 as recorded; higher is higher and shorter.
    pub pitch: f32,
    /// -1 left to 1 right.
    pub pan: f32,
    pub rank: Rank,
    /// Seconds until it starts.
    pub wait: f32,
}

/// The desk. Clones share the same tray of waiting sounds.
#[derive(Asset, TypePath, Clone, Default)]
pub struct Desk {
    tray: Arc<Mutex<Vec<Cue>>>,
}

impl Desk {
    pub fn play(&self, cue: Cue) {
        if let Ok(mut tray) = self.tray.lock()
            // (Without a sound device nothing ever empties it.)
            && tray.len() < 64
        {
            tray.push(cue);
        }
    }
}

impl Decodable for Desk {
    type Decoder = Mix;

    fn decoder(&self) -> Mix {
        Mix { tray: self.tray.clone(), voices: vec![], block: [0.0; BLOCK * 2], next: BLOCK * 2, held: 1.0 }
    }
}

struct Voice {
    cue: Cue,
    at: f64,
    left: f32,
    right: f32,
    /// Making way: how much of it is left.
    leaving: Option<f32>,
}

pub struct Mix {
    tray: Arc<Mutex<Vec<Cue>>>,
    voices: Vec<Voice>,
    block: [f32; BLOCK * 2],
    next: usize,
    /// The limiter's level, 1 when it does nothing.
    held: f32,
}

impl Mix {
    fn add(&mut self, cue: Cue) {
        let playing = |v: &&mut Voice| v.leaving.is_none();
        if self.voices.iter_mut().filter(playing).count() >= VOICES {
            // The least important makes way, of those the one that has played longest.
            let Some(least) = self.voices.iter_mut().filter(playing).min_by(|a, b| a.cue.rank.cmp(&b.cue.rank).then(b.at.total_cmp(&a.at))) else { return };
            if least.cue.rank > cue.rank {
                return;
            }
            least.leaving = Some(1.0);
        }
        // The busier the fight, the quieter each blow, so that many towers are a spread, not a roar.
        let crowd = self.voices.iter().filter(|v| v.cue.rank == Rank::Fight && v.leaving.is_none()).count() as f32;
        let gain = cue.gain * if cue.rank == Rank::Fight { (3.0 / crowd.max(3.0)).powf(0.4) } else { 1.0 };
        // Equal power: as loud at the side as in the middle.
        let turn = (cue.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        self.voices.push(Voice { left: gain * turn.cos() * std::f32::consts::SQRT_2, right: gain * turn.sin() * std::f32::consts::SQRT_2, at: -(cue.wait * RATE as f32 * cue.pitch) as f64, cue, leaving: None });
    }

    fn mix(&mut self) {
        // (If the game is just adding sounds, they wait for the next block.)
        let new = self.tray.try_lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default();
        for cue in new {
            self.add(cue);
        }
        self.block = [0.0; BLOCK * 2];
        for v in &mut self.voices {
            let take = &v.cue.take;
            for out in self.block.chunks_exact_mut(2) {
                if v.at < 0.0 {
                    v.at += v.cue.pitch as f64;
                    continue;
                }
                let i = v.at as usize;
                if i + 1 >= take.len() {
                    v.leaving = Some(0.0);
                    break;
                }
                let part = (v.at - i as f64) as f32;
                let mut x = take[i] + (take[i + 1] - take[i]) * part;
                if let Some(left) = &mut v.leaving {
                    x *= *left;
                    *left = (*left - 1.0 / 400.0).max(0.0);
                }
                out[0] += x * v.left;
                out[1] += x * v.right;
                v.at += v.cue.pitch as f64;
            }
        }
        self.voices.retain(|v| v.leaving != Some(0.0));
        // The limiter turns down at once and comes back slowly.
        let peak = self.block.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let want = if peak > CEILING { CEILING / peak } else { 1.0 };
        let from = self.held.min(want);
        let to = if want < 1.0 { from } else { from + (1.0 - from) * (BLOCK as f32 / RATE as f32 / 0.15) };
        for (k, out) in self.block.chunks_exact_mut(2).enumerate() {
            // Glides into a lower level over the first few moments, to not click.
            let ease = (k as f32 / 24.0).min(1.0);
            let level = if self.held > from { self.held + (from - self.held) * ease } else { from + (to - from) * k as f32 / BLOCK as f32 };
            for x in out {
                *x = (*x * level).clamp(-0.63, 0.63);
            }
        }
        self.held = to;
    }
}

impl Iterator for Mix {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.next >= self.block.len() {
            self.mix();
            self.next = 0;
        }
        self.next += 1;
        Some(self.block[self.next - 1])
    }
}

impl Source for Mix {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A sound file as a take: decoded, one channel, at the desk's rate.
pub fn read(bytes: Vec<u8>) -> Take {
    let d = AudioSource { bytes: bytes.into() }.decoder();
    let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get());
    let all: Vec<f32> = d.collect();
    let one: Vec<f32> = all.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    take(&one, rate)
}

/// Samples of any rate as a take.
pub fn take(x: &[f32], rate: u32) -> Take {
    if rate == RATE || x.len() < 2 {
        return x.into();
    }
    let step = rate as f64 / RATE as f64;
    (0..((x.len() - 1) as f64 / step) as usize)
        .map(|k| {
            let at = k as f64 * step;
            let i = at as usize;
            x[i] + (x[(i + 1).min(x.len() - 1)] - x[i]) * (at - i as f64) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(rank: Rank, gain: f32, pan: f32) -> Cue {
        // (A square wave: the hardest thing for a limiter.)
        Cue { take: (0..RATE as usize).map(|i| if i / 50 % 2 == 0 { 1.0 } else { -1.0 }).collect(), gain, pitch: 1.0, pan, rank, wait: 0.0 }
    }

    /// The loudest on each side over the next `secs`.
    fn hear(mix: &mut Mix, secs: f32) -> [f32; 2] {
        let mut top = [0.0f32; 2];
        for k in 0..(secs * RATE as f32) as usize * 2 {
            top[k % 2] = top[k % 2].max(mix.next().unwrap().abs());
        }
        top
    }

    /// Silence without sounds; a sound on the left is heard on the left; it ends.
    #[test]
    fn sounds_have_a_place_and_an_end() {
        let desk = Desk::default();
        let mut mix = desk.decoder();
        assert_eq!(hear(&mut mix, 0.1), [0.0, 0.0]);
        desk.play(cue(Rank::You, 0.3, -0.8));
        let [l, r] = hear(&mut mix, 0.5);
        assert!(l > 0.3 && r < l * 0.3, "{l} {r}");
        hear(&mut mix, 0.6);
        assert_eq!(hear(&mut mix, 0.1), [0.0, 0.0]);
        assert!(mix.voices.is_empty());
    }

    /// However much plays, it neither clips nor drowns a warning.
    #[test]
    fn a_crowd_makes_way_for_a_warning() {
        let desk = Desk::default();
        let mut mix = desk.decoder();
        for _ in 0..60 {
            desk.play(cue(Rank::Fight, 0.9, 0.0));
        }
        let [l, _] = hear(&mut mix, 0.05);
        assert!(l <= 0.68, "{l}");
        // Once settled the limiter holds it at the ceiling.
        assert!(hear(&mut mix, 0.05)[0] <= CEILING + 0.01);
        assert_eq!(mix.voices.len(), VOICES);
        desk.play(cue(Rank::Warning, 0.5, 0.0));
        hear(&mut mix, 0.05);
        assert_eq!(mix.voices.iter().filter(|v| v.cue.rank == Rank::Warning).count(), 1);
        for _ in 0..60 {
            desk.play(cue(Rank::Fight, 0.9, 0.0));
        }
        hear(&mut mix, 0.05);
        assert_eq!(mix.voices.iter().filter(|v| v.cue.rank == Rank::Warning).count(), 1);
    }
}
