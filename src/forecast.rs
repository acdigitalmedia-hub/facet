//! Wave forecasts for the side panel and the reminders: the next few waves played against
//! your board on a background thread (see `facet_core::game::Forecast`), refreshed whenever
//! the board, your towers or the gem you'd keep change.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use facet_core::game::{Forecast, Game, Occ, Phase};

/// Waves forecast ahead (the next wave and the four listed after it).
pub const AHEAD: u32 = 5;

#[derive(Default)]
pub struct Forecaster {
    /// What the shown forecasts were made from.
    key: u64,
    /// The latest finished forecasts.
    pub done: Vec<Forecast>,
    /// A forecast being made: its key and the channel it arrives on.
    job: Option<(u64, Mutex<Receiver<Vec<Forecast>>>)>,
    /// The key the board has now (refreshed each frame).
    want: u64,
}

/// Everything a forecast depends on: wave, towers (kind, quality/level, targeting), walls and
/// the gem being kept.
fn key(g: &Game, keep: Option<usize>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (g.wave, g.endless, g.length, g.diff, keep, g.map.name.as_str()).hash(&mut h);
    for (i, o) in g.grid.iter().enumerate() {
        match o {
            Occ::Tower(t) => (i, 1u8, t.kind, t.rank, t.target, t.fresh).hash(&mut h),
            Occ::Rock => (i, 2u8).hash(&mut h),
            _ => {}
        }
    }
    h.finish()
}

/// The fresh gem the player would keep right now: the one selected while choosing.
fn keep_of(g: &Game) -> Option<usize> {
    if g.phase == Phase::Choose { g.selected.filter(|i| g.placed.contains(i)) } else { None }
}

impl Forecaster {
    /// Call every frame. Starts a new forecast when the board changed between waves, and
    /// picks up a finished one.
    pub fn update(&mut self, g: &Game) {
        use std::sync::mpsc::TryRecvError;
        let got = self.job.as_ref().map(|(k, rx)| (*k, rx.lock().map_or(Err(TryRecvError::Disconnected), |r| r.try_recv())));
        match got {
            Some((k, Ok(f))) => {
                self.key = k;
                self.done = f;
                self.job = None;
            }
            // The worker died: don't retry this board, keep what was shown.
            Some((k, Err(TryRecvError::Disconnected))) => {
                self.key = k;
                self.job = None;
            }
            _ => {}
        }
        if !matches!(g.phase, Phase::Build | Phase::Choose) {
            return;
        }
        let keep = keep_of(g);
        self.want = key(g, keep);
        if self.job.is_none() && self.want != self.key {
            let copy = g.sim_copy();
            let (tx, rx) = channel();
            let from = g.wave;
            std::thread::spawn(move || {
                let _ = tx.send(copy.forecast(from, AHEAD, keep));
            });
            self.job = Some((self.want, Mutex::new(rx)));
        }
    }

    /// Forgets everything (a new run started).
    pub fn reset(&mut self) {
        *self = Forecaster::default();
    }

    /// The forecast for wave `w` (0-based), if one is on hand for this run. `fresh` is false
    /// while a newer one is being made (the board changed since).
    pub fn get(&self, w: u32) -> Option<(&Forecast, bool)> {
        self.done.iter().find(|f| f.wave == w).map(|f| (f, self.key == self.want))
    }
}
