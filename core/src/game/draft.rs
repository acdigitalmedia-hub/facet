//! Deterministic draft offers and recipe progress for both humans and bots.
use super::{Game, Ing, Occ, Phase};

impl Game {
    /// Address a hand by wave and slot, so different picks, full boards, or extra
    /// calls to render a preview can never change another board's future offers.
    pub fn draft_offers(&self) -> Option<[(usize, usize); 3]> {
        if !self.draft || self.phase != Phase::Build || self.no_room {
            return None;
        }
        let slot = (self.wave as u64) << 32 | (self.quiet as u64) << 16 | self.placed.len() as u64;
        let mut state = self.run_seed?.wrapping_add(slot.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut next = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let x = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^ (x >> 31)
        };
        let odds = &self.bal.luck_odds[self.luck.min(self.bal.luck_odds.len() - 1)];
        let total = odds.iter().sum::<u32>() as u64;
        let n = self.bal.gems.len();
        let mut offers = [(0, 0); 3];
        for i in 0..3 {
            let mut gem = (next() % n as u64) as usize;
            if i < n {
                while offers[..i].iter().any(|&(g, _)| g == gem) {
                    gem = (gem + 1) % n;
                }
            }
            let mut roll = next() % total;
            let tier = odds.iter().position(|&weight| {
                if roll < weight as u64 { return true; }
                roll -= weight as u64;
                false
            }).unwrap_or(0);
            offers[i] = (gem, tier.min(self.bal.max_tier()));
        }
        Some(offers)
    }

    pub fn cycle_draft(&mut self, dir: i32) -> bool {
        if self.draft_offers().is_none() { return false; }
        self.draft_pick = (self.draft_pick as i32 + dir).rem_euclid(3) as usize;
        true
    }

    /// Match each ingredient to a different cell. Include provisional gems in
    /// progress even though fresh gems cannot be forged until the final pick.
    pub fn recipe_slots(&self, r: usize) -> Vec<(Ing, Option<usize>)> {
        let mut slots: Vec<_> = self.bal.recipes[r].iter().map(|&ing| (ing, None)).collect();
        for (i, o) in self.grid.iter().enumerate() {
            if let Occ::Tower(t) = o {
                let ing = self.ing_of(t);
                if let Some(slot) = slots.iter_mut().find(|(need, at)| *need == ing && at.is_none()) {
                    slot.1 = Some(i);
                }
            }
        }
        slots
    }

    /// The nearest recipe this pick advances and how many ingredients are missing before the pick.
    pub fn draft_links(&self, offers: &[(usize, usize); 3]) -> [Option<(usize, usize)>; 3] {
        let pool = self.grid.iter().filter_map(|o| match o {
            Occ::Tower(t) => Some(self.ing_of(t)),
            _ => None,
        }).collect::<Vec<_>>();
        let mut links: [Option<(usize, usize)>; 3] = [None; 3];
        for (r, recipe) in self.bal.recipes.iter().enumerate() {
            let missing = Self::missing_from(&mut pool.clone(), recipe);
            for (i, &(gem, rank)) in offers.iter().enumerate() {
                if missing.contains(&Ing::Gem(gem, rank)) && links[i].is_none_or(|(_, n)| missing.len() < n) {
                    links[i] = Some((r, missing.len()));
                }
            }
        }
        links
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bot, data::{Balance, MapDef}, game::{Contest, Kind, Tower}, race};

    fn game() -> Game {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(911));
        g.draft = true;
        g
    }

    #[test]
    fn draft_is_stable_through_invalid_moves_save_and_different_choices() {
        let mut a = game();
        let mut b = a.sim_copy();
        let first = a.draft_offers().unwrap();
        a.cycle_draft(-1);
        a.place((-1,-1));
        assert_eq!(a.draft_offers(), Some(first));
        a.pinned = Some(0);
        for i in 0..5 {
            let offers = a.draft_offers().unwrap();
            assert_eq!(b.draft_offers(), Some(offers));
            assert_ne!(offers[0].0, offers[1].0);
            assert_ne!(offers[0].0, offers[2].0);
            assert_ne!(offers[1].0, offers[2].0);
            let cell = (0..a.grid.len()).map(|i| a.cell_of(i)).find(|&c| a.can_place(c).is_ok()).unwrap();
            a.draft_pick = 2;
            let mut restored: Game = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
            restored.rebind(a.bal.clone()).unwrap();
            assert_eq!(restored.pinned, Some(0));
            assert_eq!(restored.draft_pick, 2);
            restored.place(cell);
            a = restored;
            b.place(cell);
            assert_eq!(a.tower(a.placed[i]).unwrap().kind, Kind::Gem(offers[2].0));
            assert_eq!(b.tower(b.placed[i]).unwrap().kind, Kind::Gem(offers[0].0));
        }
        assert!(a.draft_offers().is_none());
        assert_eq!(a.phase, Phase::Choose);
    }

    #[test]
    fn every_skill_drafts_legally_and_repeats() {
        for skill in race::RIVAL_SKILLS {
            let play = || {
                let mut g = game();
                g.gold = 80;
                let mut picks = vec![];
                for _ in 0..5 {
                    let before = g.draft_offers().unwrap();
                    assert!(bot::act_as(&mut g, skill, 33));
                    let t = g.tower(*g.placed.last().unwrap()).unwrap();
                    assert!(before.iter().any(|&(id, _)| t.kind == Kind::Gem(id)));
                    picks.push((t.kind, t.rank));
                }
                assert!(bot::act_as(&mut g, skill, 33));
                assert_eq!(g.phase, Phase::Wave);
                picks
            };
            assert_eq!(play(), play());
        }
    }

    #[test]
    fn recipe_slots_need_separate_gems_and_exact_tiers() {
        let mut g = game();
        let ing = Ing::Gem(0,0);
        g.bal.recipes = vec![vec![ing,ing]];
        g.grid[1] = Occ::Tower(Tower::new(Kind::Gem(0),0,true));
        g.grid[2] = Occ::Tower(Tower::new(Kind::Gem(0),1,false));
        assert_eq!(g.recipe_slots(0), vec![(ing,Some(1)),(ing,None)]);
        let offers = [(0,0),(0,1),(1,0)];
        assert_eq!(g.draft_links(&offers), [Some((0,1)), None, None]);
        g.grid[2] = Occ::Tower(Tower::new(Kind::Gem(0),0,false));
        assert_eq!(g.draft_links(&offers), [None;3]);
    }

    #[test]
    fn survival_pressure_only_affects_last_standing_and_matches_forecast() {
        let mut g = game();
        let classic = g.wave_info(24);
        g.set_contest(Contest::LastStanding);
        assert_eq!(g.pressure(23), 0);
        assert_eq!(g.pressure(24), 1);
        assert_eq!(g.pressure(29), 2);
        assert!(g.wave_info(24).hp > classic.hp);
        for wave in 24..45 {
            g.wave = wave;
            let groups = g.mixed_groups(wave).unwrap();
            assert!(!groups[1].boss);
            assert!(!groups[0].air || groups[1].air);
            g.start_wave();
            assert_eq!(g.spawn_left, groups.iter().map(|p| p.count).sum::<u32>());
            assert_eq!(g.pending_spawns().count(), g.spawn_left as usize);
        }
        g.run_seed = None;
        assert_eq!(g.pressure(29), 0);
        assert_eq!(g.wave_info(24).count, classic.count);
    }
}
