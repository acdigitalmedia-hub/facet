//! Wave forecasts for the side panel and the reminders: the next few waves played against
//! your board on a background thread (see `facet_core::game::Forecast`), refreshed whenever
//! the board, your towers or the gem you'd keep change.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

use crate::ui::{ForgeOpt, all_options, apply_forge_option, option_ok};
use facet_core::game::{Forecast, GVec2, Game, Occ, Phase};

/// Waves forecast ahead (the next wave and the four listed after it).
pub const AHEAD: u32 = 5;

enum ResultPart {
    Wave(Forecast),
    Choice(usize, ForgeOpt, Forecast),
}

struct Job {
    rx: Mutex<Receiver<ResultPart>>,
    cancel: Arc<AtomicBool>,
}

/// Last stretch outside tower range on the route that cost the most lives.
/// This is geometric coverage. A tower in range may still be on cooldown.
pub(crate) struct LastGap {
    pub points: Vec<GVec2>,
    pub air: bool,
    pub label: String,
    rev: u64,
}

fn last_gap(g: &Game) -> Option<LastGap> {
    if g.phase != Phase::Build || !g.placed.is_empty() {
        return None;
    }
    let e = g.escapes.iter().max_by_key(|e| e.lives)?;
    let kind = &g.bal.waves.kinds[e.kind];
    let air = kind.air;
    let towers: Vec<_> = g.grid.iter().enumerate().filter_map(|(i, _)| {
        let s = g.stats(g.tower(i)?);
        Some((g.center(i), s.range, !air || !s.ground_only, s.sight_range()))
    }).collect();
    let covered = |p: &GVec2| {
        let mut seen = !kind.invisible;
        let mut reachable = false;
        for &(center, range, hits, sight) in &towers {
            let d = center.distance(*p);
            seen |= d <= sight;
            reachable |= hits && d <= range;
            if seen && reachable { return true; }
        }
        false
    };
    let route = if air { g.flight_line() } else { g.route.iter().map(|&c| g.center(g.idx(c))).collect() };
    let points = route.rsplit(covered).find(|part| part.len() >= 2)?.to_vec();
    let label = format!("Orange marks the last gap in coverage for {}.", kind.name);
    Some(LastGap { points, air, label, rev: g.rev })
}

#[derive(Default)]
pub struct Forecaster {
    /// What the shown forecasts were made from.
    key: Option<u64>,
    /// The latest finished forecasts.
    done: Vec<Forecast>,
    choices: Vec<(usize, ForgeOpt, Forecast)>,
    gap: Option<LastGap>,
    /// One worker at a time, including while an obsolete wave is finishing.
    job: Option<Job>,
    /// The key the board has now (refreshed each frame).
    want: u64,
}

/// Everything a forecast depends on: wave, towers (kind, quality/level, targeting), walls and
/// the gem being kept.
fn key(g: &Game, keep: Option<usize>, at: Option<usize>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (g.wave, g.endless, g.length, g.diff, keep, at, g.map.name.as_str()).hash(&mut h);
    g.mutators.hash(&mut h);
    if at.is_some() { g.gold.hash(&mut h); }
    for (i, o) in g.grid.iter().enumerate() {
        match o {
            Occ::Tower(t) => (i, 1u8, t.kind, t.rank, t.target, t.fresh, t.kills).hash(&mut h),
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
    pub fn update(&mut self, g: &Game, menu: Option<usize>) {
        use std::sync::mpsc::TryRecvError;
        if !matches!(g.phase, Phase::Build | Phase::Choose) {
            if let Some(job) = &self.job {
                self.key = None;
                job.cancel.store(true, Ordering::Relaxed);
            }
            return;
        }
        let keep = keep_of(g);
        let at = menu.or(keep);
        self.want = key(g, keep, at);
        // At most one simulation worker. Drop obsolete results before showing a verdict.
        while let Some(job) = &mut self.job {
            if self.key != Some(self.want) {
                self.key = None;
                job.cancel.store(true, Ordering::Relaxed);
            }
            match job.rx.get_mut().unwrap().try_recv() {
                Ok(part) if !job.cancel.load(Ordering::Relaxed) => match part {
                    ResultPart::Wave(f) => self.done.push(f),
                    ResultPart::Choice(i, action, f) => self.choices.push((i, action, f)),
                },
                Ok(_) => (),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.job = None,
            }
        }
        if self.job.is_some() || Some(self.want) == self.key {
            return;
        }
        self.key = Some(self.want);
        self.gap = last_gap(g);
        self.choices.clear();
        self.done.clear();
        let copy = g.sim_copy();
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job { rx: Mutex::new(rx), cancel: cancel.clone() });
        std::thread::spawn(move || {
            // Show the next wave first. Use the actual action on a disposable board so a
            // forge consumes exactly the same ingredients and a four-of-a-kind jumps twice.
            let from = copy.wave;
            if let Some(f) = copy.forecast(from, 1, keep).pop() {
                if tx.send(ResultPart::Wave(f)).is_err() { return; }
            }
            if let Some(i) = at {
                for action in all_options(&copy, i) {
                    if cancel.load(Ordering::Relaxed) { return; }
                    // Keep already has a result. Target is a submenu, not a single action.
                    if matches!(action, ForgeOpt::Keep | ForgeOpt::Target(_) | ForgeOpt::Gamble) || !option_ok(&copy, i, action) {
                        continue;
                    }
                    let mut branch = copy.sim_copy();
                    apply_forge_option(&mut branch, i, action);
                    // During Build compare the towers as placed, ignoring future rolls.
                    // During Choose only give a verdict when the action starts the wave.
                    if matches!(branch.phase, Phase::Build | Phase::Wave)
                        && let Some(f) = branch.forecast(from, 1, None).pop()
                        && tx.send(ResultPart::Choice(i, action, f)).is_err()
                    {
                        return;
                    }
                }
            }
            if copy.puzzle.is_some() { return; }
            for wave in from + 1..from + AHEAD {
                if cancel.load(Ordering::Relaxed) || (!copy.endless && wave >= copy.length) {
                    break;
                }
                let Some(f) = copy.forecast(wave, 1, keep).pop() else { break };
                if tx.send(ResultPart::Wave(f)).is_err() { return; }
            }
        });
    }

    pub(crate) fn last_gap(&self, g: &Game) -> Option<&LastGap> {
        self.gap.as_ref().filter(|gap| g.phase == Phase::Build && g.rev == gap.rev && self.key == Some(self.want))
    }

    pub(crate) fn choice(&self, g: &Game, i: usize, action: ForgeOpt) -> Option<&Forecast> {
        if self.key != Some(self.want) || !matches!(g.phase, Phase::Build | Phase::Choose) {
            return None;
        }
        if action == ForgeOpt::Keep && keep_of(g) == Some(i) {
            return self.get(g.wave).map(|(f, _)| f);
        }
        self.choices.iter().find(|(at, a, _)| *at == i && *a == action).map(|(_, _, f)| f)
    }

    /// Forgets everything (a new run started).
    pub fn reset(&mut self) {
        *self = Forecaster::default();
    }

    /// The forecast for wave `w` (0-based), if one is on hand for this run. `fresh` is false
    /// while a newer one is being made (the board changed since).
    pub fn get(&self, w: u32) -> Option<(&Forecast, bool)> {
        self.done.iter().find(|f| f.wave == w).map(|f| (f, self.key == Some(self.want)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet_core::data::{Balance, MapDef};

    #[test]
    fn gap_follows_the_escaped_enemy_and_clears_after_placement() {
        let mut g = Game::new(Balance::load().0, MapDef::load_all().0.remove(0), 0);
        assert!(last_gap(&g).is_none());
        g.escapes.push(facet_core::game::Escape { count: 1, lives: 1, ..Default::default() });
        assert_eq!(last_gap(&g).unwrap().points.len(), g.route.len());
        g.escapes[0].kind = g.bal.waves.kinds.iter().position(|k| k.air).unwrap();
        assert_eq!(last_gap(&g).unwrap().points, g.flight_line());
        g.place((16, 2));
        assert!(last_gap(&g).is_none());
    }

    fn finish(forecasts: &mut Forecaster, g: &Game, i: usize) {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            forecasts.update(g, Some(i));
            if forecasts.job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn spending_preview_uses_real_costs_without_touching_the_live_board() {
        use facet_core::game::{Kind, Tower};
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(9));
        let i = g.idx((2, 3));
        let mut forecasts = Forecaster::default();
        for (kind, rank) in [(Kind::Gem(0), 1), (Kind::Special(0), 0)] {
            g.grid[i] = Occ::Tower(Tower::new(kind, rank, false));
            g.gold = 1_000;
            finish(&mut forecasts, &g, i);
            for action in all_options(&g, i) {
                if !matches!(action, ForgeOpt::Upgrade(_) | ForgeOpt::Refine(_) | ForgeOpt::Recut(_)) {
                    continue;
                }
                let f = forecasts.choice(&g, i, action).unwrap();
                let mut branch = g.sim_copy();
                apply_forge_option(&mut branch, i, action);
                assert!(branch.gold < g.gold);
                assert_eq!(f.lives, branch.forecast(g.wave, 1, None)[0].lives);
                assert_eq!((g.gold, g.tower(i).unwrap().rank), (1_000, rank));
            }
            g.gold = 0;
            finish(&mut forecasts, &g, i);
            assert!(forecasts.choices.is_empty());
        }
    }

    #[test]
    fn compare_keep_and_combine_on_the_same_tile() {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(9));
        for p in [(16, 2), (27, 2), (2, 3), (15, 3), (15, 1)] {
            g.place(p);
        }
        let i = g.idx((2, 3));
        g.selected = Some(i);
        let mut forecasts = Forecaster::default();
        // Cycle off and back before the first worker has been drained.
        forecasts.update(&g, Some(i));
        g.selected = Some(g.placed[1]);
        forecasts.update(&g, g.selected);
        assert!(forecasts.choice(&g, i, ForgeOpt::Keep).is_none());
        g.selected = Some(i);
        finish(&mut forecasts, &g, i);
        for (action, expected) in [(ForgeOpt::Keep, 9), (ForgeOpt::Combine(1), 0)] {
            let f = forecasts.choice(&g, i, action).unwrap();
            assert_eq!(f.lives, expected);
            let mut actual = g.sim_copy();
            apply_forge_option(&mut actual, i, action);
            while actual.phase == Phase::Wave {
                actual.step();
                actual.events.clear();
            }
            assert_eq!(g.lives - actual.lives, f.lives);
        }
        assert_eq!(g.phase, Phase::Choose);
        assert_eq!(g.placed.len(), 5);
    }
}
