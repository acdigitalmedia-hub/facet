//! P1 scenarios use the shipped maps, fixed starting defenses and an ordered hand.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Puzzle {
    pub map: usize,
    pub wave: u32,
    pub gold: u32,
    pub tier: usize,
    pub gems: [usize; 5],
}

impl Puzzle {
    pub const SET: [Self; 8] = [
        Self { map: 0, wave: 5, gold: 60, tier: 1, gems: [0,1,0,2,4] },
        Self { map: 1, wave: 7, gold: 90, tier: 1, gems: [3,3,5,0,4] },
        Self { map: 2, wave: 8, gold: 150, tier: 2, gems: [4,2,4,5,1] },
        Self { map: 3, wave: 7, gold: 90, tier: 1, gems: [2,0,5,1,5] },
        Self { map: 4, wave: 9, gold: 180, tier: 2, gems: [5,1,0,0,3] },
        Self { map: 5, wave: 11, gold: 240, tier: 3, gems: [4,3,5,4,1] },
        Self { map: 6, wave: 8, gold: 210, tier: 2, gems: [2,2,1,0,3] },
        Self { map: 7, wave: 10, gold: 300, tier: 3, gems: [1,5,3,0,5] },
    ];

    pub fn weekly(days_since_epoch: u64) -> Self {
        // The Unix epoch began on Thursday. Rotate at Monday 00:00 UTC.
        Self::SET[(((days_since_epoch + 3) / 7) % Self::SET.len() as u64) as usize]
    }

    pub fn code(&self) -> String {
        let hand = self.gems.map(|i| i.to_string()).join("-");
        format!("P1-{}-{}-{}-{}-{hand}", self.map, self.wave, self.gold, self.tier)
    }

    pub fn parse(text: &str, bal: &Balance, maps: &[MapDef]) -> Result<Self, &'static str> {
        let err = "Expected a complete P1 puzzle code.";
        let text = text.trim();
        if text.len() > 64 { return Err(err); }
        let fields = text.strip_prefix("P1-").ok_or(err)?.split('-')
            .map(str::parse::<u32>).collect::<Result<Vec<_>, _>>().map_err(|_| err)?;
        let &[map, wave, gold, tier, a,b,c,d,e] = fields.as_slice() else { return Err(err) };
        let p = Self { map: map as usize, wave, gold, tier: tier as usize, gems: [a,b,c,d,e].map(|n| n as usize) };
        p.build(bal, maps)?;
        Ok(p)
    }

    pub fn build(&self, bal: &Balance, maps: &[MapDef]) -> Result<Game, &'static str> {
        let map = maps.get(self.map).filter(|m| !m.custom && self.map < 8).ok_or("Choose a built-in map.")?;
        if !(1..=20).contains(&self.wave) || self.gold > 1000 || self.tier > bal.max_tier()
            || bal.max_tier() < 1 || bal.gems_per_round != 5 || bal.gems.len() < 5 || self.gems.iter().any(|&i| i >= bal.gems.len()) {
            return Err("Check wave (1–20), budget (0–1000), tier and five gems.");
        }
        let mut g = Game::with_options(bal.clone(), map.clone(), 0, 20, vec![], Some(42));
        g.wave = self.wave - 1;
        g.lives = 1;
        g.gold = self.gold;
        g.puzzle = Some(*self);
        // Bend the starting route, then set up two upgradable towers along it.
        for (j, piece) in [Occ::Rock, Occ::Rock, Occ::Rock,
            Occ::Tower(Tower::new(Kind::Gem(1), 1, false)),
            Occ::Tower(Tower::new(Kind::Gem(0), 1, false))].into_iter().enumerate() {
            let start = [2, 5, 8, 3, 6][j] * g.route.len() / 10;
            let cell = g.route.iter().cycle().skip(start).take(g.route.len()).copied()
                .find(|&c| g.can_place(c).is_ok()).ok_or("This maze has too little space.")?;
            let i = g.idx(cell);
            g.grid[i] = piece;
            g.board_changed();
        }
        // Five cells off the route can always be filled without blocking it.
        if (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty) && !g.route.contains(&g.cell_of(i))).take(5).count() < 5 {
            return Err("This maze has too little space.");
        }
        Ok(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_week_has_a_playable_solution() {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        assert_eq!(Puzzle::weekly(3), Puzzle::weekly(0));
        assert_ne!(Puzzle::weekly(4), Puzzle::weekly(3));
        for (p, (skip, keep)) in Puzzle::SET.into_iter().zip([(0,1),(2,0),(0,1),(0,2),(5,0),(7,0),(5,1),(1,1)]) {
            assert_eq!(Puzzle::parse(&p.code(), &bal, &maps), Ok(p));
            let mut g = p.build(&bal, &maps).unwrap();
            assert_eq!(g.route, p.build(&bal, &maps).unwrap().route);
            for gem in p.gems {
                let cell = (0..g.grid.len()).map(|i| g.cell_of((i + skip*29) % g.grid.len())).find(|&c| g.can_place(c).is_ok()).unwrap();
                g.place(cell);
                assert_eq!(g.tower(g.idx(cell)).unwrap().gem(), Some(gem));
            }
            g.selected = Some(g.placed[keep]);
            g.keep(g.combine_steps(g.placed[keep]) > 0);
            if p.map == 5 {
                let i = (0..g.grid.len()).find(|&i| g.refine_cost(i) == Some(150)).unwrap();
                g.refine(i);
            }
            while g.phase == Phase::Wave { g.step(); }
            g.continue_endless();
            assert!(g.phase == Phase::Victory && g.lives == 1, "{p:?}");
            assert_eq!(g.gold + g.stats.gold_spent.unwrap(), p.gold);
            assert_eq!(g.history.len(), 1);
        }
        for bad in ["P2-0-4-10-1-0-0-0-0-0","P1-0-0-10-1-0-0-0-0-0","P1-0-4-1001-1-0-0-0-0-0",
                    "P1-0-4-10-1-0-0-0-0-99","P1-8-4-10-1-0-0-0-0-0","P1-0-4-10-6-0-0-0-0-0"] {
            assert!(Puzzle::parse(bad, &bal, &maps).is_err());
        }
    }
}
