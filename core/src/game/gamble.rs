//! High Stakes: once a round, one new gem can be gambled for a higher quality.
use super::*;

impl Game {
    /// Whether the new gem at `i` can be gambled now.
    pub fn can_gamble(&self, i: usize) -> bool {
        self.has(Mutator::HighStakes)
            && !self.gambled
            && self.phase == Phase::Choose
            && self.tower(i).is_some_and(|t| t.fresh && t.rank < self.bal.max_tier())
            // One has to be left to keep if this one cracks.
            && self.placed.iter().any(|&j| j != i && self.tower(j).is_some_and(|t| t.fresh))
    }

    /// Half the time the gem gains a quality; otherwise it cracks and stays as a rock. The
    /// run's seed decides, so a saved run or a replay can't get another answer.
    pub fn gamble(&mut self, i: usize) {
        if self.on_hold() || !self.can_gamble(i) {
            return;
        }
        self.gambled = true;
        self.log(Decision::Gamble(i));
        let (pos, color) = (self.center(i), self.color(self.tower(i).unwrap().kind));
        if self.gamble_wins() {
            if let Occ::Tower(t) = &mut self.grid[i] {
                t.rank += 1;
            }
            let name = self.tower_name(self.tower(i).unwrap());
            self.flash(format!("It holds! Now a {name}"));
            self.ring(i, 2.0, color, 0.6);
            self.events.push(Event::Upgrade { pos: Some(pos), color });
        } else {
            let name = self.tower_name(self.tower(i).unwrap());
            self.grid[i] = Occ::Rock;
            self.placed.retain(|&j| j != i);
            self.flash(format!("The {name} cracked"));
            self.events.push(Event::RockRemoved { pos });
            if self.selected == Some(i) {
                self.selected = self.placed.first().copied();
            }
        }
        self.board_changed();
    }

    fn gamble_wins(&self) -> bool {
        let round = (self.wave as u64) << 32 | (self.quiet as u64) << 16 | 0xBE7;
        let mut x = self.run_seed.unwrap_or(0).wrapping_add(round.wrapping_mul(0xD1B5_4A32_D192_ED03));
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (x ^ (x >> 31)) & 1 == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replay_repeats_the_gambles() {
        let bal = Balance::load().0;
        let map = MapDef::load_all().0[0].clone();
        let start = || Game::with_options(bal.clone(), map.clone(), 0, 10, vec![Mutator::HighStakes], Some(9));
        let mut g = start();
        g.tape = Some(Tape::default());
        while !matches!(g.phase, Phase::Victory | Phase::GameOver) {
            if !crate::bot::act(&mut g) { g.step(); }
            g.events.clear();
        }
        let tape = g.tape.clone().unwrap();
        assert!(tape.0.iter().filter(|(_, d)| matches!(d, Decision::Gamble(_))).count() >= 5);
        let mut again = start();
        again.watch_replay(Replay { challenge: String::new(), tape, splits: g.history.clone() }).unwrap();
        while !matches!(again.phase, Phase::Victory | Phase::GameOver) {
            again.step();
            again.events.clear();
        }
        assert!(!again.playback.as_ref().unwrap().failed);
        assert_eq!((again.phase, again.lives, &again.history), (g.phase, g.lives, &g.history));
    }

    #[test]
    fn a_gamble_raises_or_cracks_one_gem_a_round() {
        let bal = Balance::load().0;
        let map = MapDef::load_all().0[0].clone();
        let mut won = 0;
        for seed in 0..200 {
            let mut g = Game::with_options(bal.clone(), map.clone(), 0, 10, vec![Mutator::HighStakes], Some(seed));
            while g.phase == Phase::Build { crate::bot::act(&mut g); }
            let (i, other) = (g.placed[0], g.placed[1]);
            let (rank, route) = (g.tower(i).unwrap().rank, g.route.clone());
            g.selected = Some(i);
            let mut again: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
            again.rebind(bal.clone()).unwrap();
            g.gamble(i);
            again.gamble(i);
            assert!(g.gambled && !g.can_gamble(other));
            assert_eq!(g.route, route, "a cracked gem still blocks");
            match g.tower(i) {
                Some(t) => { won += 1; assert_eq!((t.rank, again.tower(i).unwrap().rank), (rank + 1, rank + 1)); }
                None => { assert!(g.is_rock(i) && again.is_rock(i)); assert_eq!(g.selected, Some(other)); }
            }
            g.selected = Some(other);
            g.keep(false);
            assert!(!g.gambled && g.phase == Phase::Wave);
        }
        assert!((80..=120).contains(&won), "{won} of 200 won");
        let mut plain = Game::with_options(bal, map, 0, 10, vec![], Some(1));
        while plain.phase == Phase::Build { crate::bot::act(&mut plain); }
        assert!(!plain.can_gamble(plain.placed[0]));
    }
}
