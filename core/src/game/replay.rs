//! Decisions use the simulation clock, including build time. Rendering speed never enters a tape.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Decision {
    Place(usize, usize), Keep(usize, bool), Forge(usize, usize), Target(usize, Target),
    Skip, Luck, Refine(usize), Recut(usize), Upgrade(usize), Remove(usize), Cast(Power),
    Gamble(usize),
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Tape(pub Vec<(u64, Decision)>);

/// Cumulative values at a wave boundary. Successive differences give wave totals.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Split {
    pub wave: u32, pub lives: i32, pub damage: u64, pub spent: Option<u32>,
    pub powers: u32, pub tick: u64, pub combat: u64, pub race: u64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Replay {
    pub challenge: String,
    pub tape: Tape,
    pub splits: Vec<Split>,
}

#[derive(Debug)]
pub struct Playback {
    pub replay: Replay,
    cursor: usize,
    pub failed: bool,
}

const MAX_ACTIONS: usize = 8192;
const MAX_TICKS: u64 = 24 * 3600 * TICKS_PER_SECOND as u64;

impl Replay {
    pub fn validate(&self, g: &Game) -> Result<(), &'static str> {
        let err = "Invalid or incompatible replay.";
        let last = self.splits.last().ok_or(err)?;
        if self.splits.len() > 1000 || self.tape.0.is_empty() || self.tape.0.len() > MAX_ACTIONS || last.tick > MAX_TICKS
            || (g.contest != Contest::LastStanding && last.wave > g.length)
            || (last.lives > 0 && (g.endless || last.wave != g.length)) { return Err(err); }
        let mut prev = 0;
        for (k, s) in self.splits.iter().enumerate() {
            if s.wave != k as u32 + 1 || s.tick <= prev || s.combat == 0 || s.combat > s.tick
                || s.race < s.tick || s.race > MAX_TICKS * 2
                || s.lives < 0 || s.lives > g.lives || (s.lives == 0 && s.wave != last.wave) { return Err(err); }
            if k > 0 {
                let prior = &self.splits[k - 1];
                if s.lives > prior.lives || s.powers < prior.powers || s.damage < prior.damage
                    || s.combat <= prior.combat || s.combat - prior.combat > s.tick - prior.tick
                    || s.spent < prior.spent { return Err(err); }
            }
            prev = s.tick;
        }
        if self.tape.0[0].0 >= self.splits[0].tick { return Err(err); }
        let (mut prev, mut burst) = (0, 0);
        for &(tick, action) in &self.tape.0 {
            burst = if tick == prev { burst + 1 } else { 1 };
            if tick < prev || tick >= last.tick || burst > 128 { return Err(err); }
            prev = tick;
            use Decision::*;
            let valid = match action {
                Place(i, pick) => i < g.grid.len() && pick < 3 && (g.draft || pick == 0),
                Forge(r, i) => r < g.bal.recipes.len() && i < g.grid.len(),
                Keep(i, _) | Target(i, _) | Refine(i) | Recut(i) | Upgrade(i) | Remove(i) | Gamble(i) => i < g.grid.len(),
                Skip | Luck | Cast(_) => true,
            };
            if !valid { return Err(err); }
        }
        Ok(())
    }

    pub fn better_than(&self, other: &Self, contest: Contest) -> bool {
        let (Some(a), Some(b)) = (self.splits.last(), other.splits.last()) else { return !self.splits.is_empty() };
        if a.lives == 0 || b.lives == 0 {
            let held = |r: &Self, s: &Split| s.combat.saturating_sub(r.splits.iter().rev().nth(1).map_or(0, |p| p.combat));
            return (a.lives > 0, a.wave, held(self, a), a.damage) > (b.lives > 0, b.wave, held(other,b), b.damage);
        }
        if contest == Contest::Race { return a.race < b.race; }
        (b.lives, a.powers, a.combat) < (a.lives, b.powers, b.combat)
    }
}

impl Game {
    pub fn exhibition(&self) -> bool { self.puzzle.is_some() || self.trial.is_some() || self.playback.is_some() }

    fn tick(&self) -> u64 { (self.stats.clock / STEP as f64).round() as u64 }

    pub(super) fn log(&mut self, action: Decision) {
        if self.tape.is_none() { return; }
        let tick = self.tick();
        if let Some(tape) = &mut self.tape {
            if tape.0.len() >= MAX_ACTIONS || tick > MAX_TICKS { self.tape = None; }
            else { tape.0.push((tick, action)); }
        }
    }

    pub(super) fn finish_split(&mut self) {
        let tick = self.tick();
        self.history.push(Split {
            wave: self.wave + 1, lives: self.lives,
            damage: self.stats.damage.round() as u64, spent: self.stats.gold_spent,
            powers: self.stats.powers, tick,
            combat: ((self.stats.clock - self.stats.build_time) / STEP as f64).round() as u64,
            race: tick + self.stats.lives_lost as u64 * LIFE_PENALTY as u64 * TICKS_PER_SECOND as u64,
        });
    }

    pub fn watch_replay(&mut self, replay: Replay) -> Result<(), &'static str> {
        replay.validate(self)?;
        self.tape = None;
        self.playback = Some(Playback { replay, cursor: 0, failed: false });
        Ok(())
    }

    pub(super) fn play_tick(&mut self) {
        let mut player = self.playback.take().unwrap();
        let tick = self.tick();
        let n = self.history.len();
        if !matches!(self.phase, Phase::Victory | Phase::GameOver) {
            // Successful actions log themselves. Check acceptance as well as each wave split.
            while let Some(&(at, action)) = player.replay.tape.0.get(player.cursor) {
                if at != tick { break; }
                self.tape = Some(Tape::default());
                use Decision::*;
                match action {
                    Place(i, pick) => { self.draft_pick = pick; self.place(self.cell_of(i)); }
                    Keep(i, combine) => { self.selected = Some(i); self.keep(combine); }
                    Forge(r, i) => self.forge(r, i),
                    Target(i, t) => self.set_target(i, t),
                    Skip => self.skip_round(),
                    Luck => self.buy_luck(),
                    Refine(i) => self.refine(i),
                    Recut(i) => self.recut(i),
                    Upgrade(i) => self.upgrade_special(i),
                    Remove(i) => self.remove_rock(i),
                    Cast(p) => { self.use_power(p); }
                    Gamble(i) => self.gamble(i),
                }
                if self.tape.take().is_none_or(|t| t.0.as_slice() != [(tick, action)]) {
                    player.failed = true;
                    break;
                }
                player.cursor += 1;
            }
            if !player.failed { self.step_simulation(); }
            let expected = player.replay.splits.get(n);
            if self.history.get(n).is_some() {
                player.failed |= self.history.get(n) != expected;
            } else if expected.is_none_or(|s| self.tick() >= s.tick) {
                player.failed = true;
            }
            let ended = matches!(self.phase, Phase::Victory | Phase::GameOver);
            player.failed |= ended != (self.history.len() == player.replay.splits.len());
            if player.failed {
                self.phase = Phase::GameOver;
                self.events.clear();
            }
        }
        self.playback = Some(player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot;
    #[test]
    fn recorded_runs_reproduce_every_split_after_resume() {
        reproduces(10);
        reproduces(crate::data::RUSH);
    }

    fn reproduces(length: u32) {
        let new = || {
            let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0[0].clone(), 0, length, vec![], Some(9427));
            g.draft = true;
            g.set_contest(Contest::Race);
            g
        };
        let mut g = new();
        g.tape = Some(Tape::default());
        for _ in 0..120 { g.step(); }
        let mut resumed = false;
        while !matches!(g.phase, Phase::Victory | Phase::GameOver) {
            if !bot::act_as(&mut g, bot::Skill::Expert, 0) { g.step(); }
            if g.wave == 2 && !resumed {
                let data = serde_json::to_string(&g).unwrap();
                g = serde_json::from_str(&data).unwrap();
                g.rebind(Balance::load().0).unwrap();
                resumed = true;
            }
            g.events.clear();
        }
        assert!(resumed);
        let mut replay = Replay { challenge: format!("F1-9427-0-0-{length}-0-1-1-1"), tape: g.tape.take().unwrap(), splits: g.history };
        let mut copy = new();
        copy.watch_replay(replay.clone()).unwrap();
        copy.buy_luck();
        assert_eq!(copy.gold, new().gold);
        while !matches!(copy.phase, Phase::Victory | Phase::GameOver) { copy.step(); copy.events.clear(); }
        assert!(!copy.playback.unwrap().failed);
        assert_eq!(copy.history, replay.splits);
        assert_eq!(copy.total_kills, g.total_kills);
        assert_eq!(copy.gold, g.gold);
        replay.tape.0[0].1 = Decision::Place(usize::MAX, 0);
        assert!(replay.validate(&new()).is_err());
        replay.tape.0[0].1 = Decision::Keep(0, false);
        let mut copy = new();
        copy.watch_replay(replay).unwrap();
        for _ in 0..121 { copy.step(); }
        assert!(copy.playback.unwrap().failed);
    }
}
