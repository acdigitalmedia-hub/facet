//! A seeded four-battle journey. The owning Game holds gold and lives even in camp,
//! so a suspended run never needs to reconcile two wallets or two health totals.
use super::*;
use serde::{Deserialize, Serialize};

pub const BATTLES: usize = 4;
pub const WAVES: u32 = 5;
pub const RECORD: &str = "Expedition";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encounter { Normal, Elite, Boss }

impl Encounter {
    pub fn name(self) -> &'static str {
        match self { Self::Normal => "Normal", Self::Elite => "Elite", Self::Boss => "Boss" }
    }
    pub fn payout(self) -> u32 {
        match self { Self::Normal => 20, Self::Elite => 85, Self::Boss => 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Camp { Battle, Reward, Route, Shop }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Relic { Lens, Purse, Heart, Prism, Eye, Stonebreaker, Diamond }

impl Relic {
    pub const ALL: [Self; 7] = [Self::Lens, Self::Purse, Self::Heart, Self::Prism, Self::Eye, Self::Stonebreaker, Self::Diamond];
    pub fn name(self) -> &'static str {
        match self {
            Self::Lens => "Jeweler’s Lens",
            Self::Purse => "Philosopher’s Purse",
            Self::Heart => "Frozen Heart",
            Self::Prism => "Twin Prism",
            Self::Eye => "Dragon’s Eye",
            Self::Stonebreaker => "Stonebreaker",
            Self::Diamond => "Blood Diamond",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Lens => "Start each new battle one gem quality level higher.",
            Self::Purse => "Earn 10% interest after each wave, up to 20 gold.",
            Self::Heart => "Tower slows gain 15 percentage points, up to 80%.",
            Self::Prism => "On wave 3, also keep your highest-tier unused gem. First placed wins ties.",
            Self::Eye => "Deal 60% more tower damage to bosses.",
            Self::Stonebreaker => "Remove one rock for free each wave.",
            Self::Diamond => "Deal 30% more tower damage. Lose 5 maximum lives now.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goods { Heal, Training, Sharpen }

impl Goods {
    pub const ALL: [Self; 3] = [Self::Heal, Self::Training, Self::Sharpen];
    pub fn cost(self) -> u32 {
        match self { Self::Heal => 30, Self::Training => 65, Self::Sharpen => 35 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Expedition {
    pub seed: u64,
    #[serde(default)]
    pub journal: Option<Journal>,
    pub path: Vec<Encounter>,
    pub camp: Camp,
    pub relics: Vec<Relic>,
    pub training: usize,
    pub sharpened: bool,
    pub free_rock_used: bool,
    pub shop_trained: bool,
}

// Shuffle without touching the combat or gem streams. Offers are reproducible after reload.
pub(super) fn shuffle<T>(items: &mut [T], mut seed: u64) {
    for i in (1..items.len()).rev() {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = seed;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        items.swap(i, ((x ^ (x >> 31)) % (i as u64 + 1)) as usize);
    }
}

impl Expedition {
    pub fn new(seed: u64) -> Self {
        Self { seed, journal: Some(Journal::default()), path: vec![], relics: vec![], camp: Camp::Route, training: 0,
            sharpened: false, free_rock_used: false, shop_trained: false }
    }

    pub fn current(&self) -> Encounter { self.path.last().copied().unwrap_or(Encounter::Normal) }

    pub fn map_index(&self, stage: usize, kind: Encounter) -> usize {
        let mut indices = [0,1,2,3,4,5,6,7];
        shuffle(&mut indices, self.seed);
        indices[stage * 2 + usize::from(kind == Encounter::Elite)]
    }

    pub fn offers(&self) -> Vec<Relic> {
        let mut pool: Vec<_> = Relic::ALL.into_iter().filter(|r| !self.relics.contains(r)).collect();
        shuffle(&mut pool, self.seed ^ (self.path.len() as u64 * 7919));
        pool.truncate(3);
        pool
    }

    pub fn max_lives(&self, bal: &Balance) -> i32 {
        (bal.difficulties[0].lives - if self.relics.contains(&Relic::Diamond) { 5 } else { 0 }).max(1)
    }

    pub fn starting_quality(&self) -> usize {
        1 + self.training + usize::from(self.relics.contains(&Relic::Lens))
    }

    pub fn cleared(&self, wave: u32) -> u32 {
        self.path.len().saturating_sub(1) as u32 * WAVES + wave
    }

    pub(super) fn valid(&self, g: &Game) -> bool {
        let n = self.path.len();
        (1..=BATTLES).contains(&n) && g.length == WAVES && g.wave <= WAVES && !g.endless
            && g.diff == 0 && !g.draft && g.mutators.is_empty() && !g.map.custom
            && self.path.iter().enumerate().all(|(i, k)| (*k == Encounter::Boss) == (i == BATTLES - 1))
            && self.journal.as_ref().is_none_or(|j| j.valid(g, self))
            && self.training <= 3 && self.relics.len() == n - 1 + usize::from(matches!(self.camp, Camp::Route | Camp::Shop))
            && self.relics.iter().enumerate().all(|(i, r)| !self.relics[..i].contains(r))
            && match self.camp {
                Camp::Battle => g.wave < WAVES && matches!(g.phase, Phase::Build | Phase::Choose | Phase::Wave),
                _ => n < BATTLES && g.phase == Phase::Victory && g.wave == WAVES,
            }
    }

    pub(super) fn kind_index(&self, w: u32) -> usize {
        // Indices in the Blitz lineup. Keep the first round accessible on a fresh board.
        let order = match self.path.len() {
            1 => [0, 1, 2, 3, 4],
            2 => [1, 2, 5, 6, 4],
            3 => [0, 5, 8, 7, 4],
            _ => [1, 2, 6, 3, 9],
        };
        order[(w as usize).min(order.len() - 1)]
    }

    pub(super) fn hp_scale(&self, boss: bool) -> f32 {
        let mut hp = [1.0, 1.55, 2.1, 2.8][self.path.len() - 1];
        if self.current() == Encounter::Elite { hp *= 1.45; }
        if boss && self.current() == Encounter::Boss { hp *= 2.5; }
        hp
    }

    /// Normal routes stop at a shop on the way. Elite routes bypass it for a higher payout.
    pub fn battle(&self, bal: &Balance, maps: &[MapDef], kind: Encounter, lives: i32, gold: u32) -> Result<Game, &'static str> {
        let stage = self.path.len();
        let allowed = match (stage, self.camp) {
            (0, Camp::Route) => kind != Encounter::Boss,
            (1 | 2, Camp::Route) => kind == Encounter::Elite,
            (1 | 2, Camp::Shop) => kind == Encounter::Normal,
            (3, Camp::Shop) => kind == Encounter::Boss,
            _ => false,
        };
        if !allowed || lives <= 0 { return Err("That route is closed."); }
        if bal.blitz_kinds.len() != 10 || !bal.waves.lengths.contains(&crate::data::BLITZ) {
            return Err("Expedition needs the Blitz wave data.");
        }
        let index = self.map_index(stage, kind);
        let map = maps.get(index).filter(|m| !m.custom).ok_or("Expedition needs the original maps.")?;
        let mut next = self.clone();
        next.path.push(kind);
        next.camp = Camp::Battle;
        next.free_rock_used = false;
        let seed = self.seed.wrapping_add((index as u64 + 1) * 1_000_003);
        let mut g = Game::with_options(bal.clone(), map.clone(), 0, crate::data::BLITZ, vec![], Some(seed));
        g.length = WAVES;
        g.luck = next.starting_quality().min(bal.luck_costs.len());
        if stage > 0 {
            g.lives = lives.min(next.max_lives(bal));
            g.gold = gold;
        }
        if let Some(j) = &mut next.journal {
            j.battles.push(Battle::new(&g, kind));
            j.boss_stage = 0;
        }
        g.expedition = Some(next);
        Ok(g)
    }
}

impl Game {
    pub fn in_camp(&self) -> bool {
        self.expedition.as_ref().is_some_and(|e| e.camp != Camp::Battle)
    }

    pub fn has_relic(&self, relic: Relic) -> bool {
        self.expedition.as_ref().is_some_and(|e| e.relics.contains(&relic))
    }

    pub fn waves_cleared(&self) -> u32 {
        self.expedition.as_ref().map_or(self.wave, |e| e.cleared(self.wave))
    }

    pub fn take_relic(&mut self, relic: Relic) -> bool {
        let Some(e) = &mut self.expedition else { return false };
        if e.camp != Camp::Reward || !e.offers().contains(&relic) { return false; }
        e.relics.push(relic);
        if let Some(b) = e.journal.as_mut().and_then(|j| j.battles.last_mut()) { b.relic = Some(relic); }
        self.lives = self.lives.min(e.max_lives(&self.bal));
        e.camp = if e.path.len() == BATTLES - 1 { Camp::Shop } else { Camp::Route };
        true
    }

    pub fn enter_shop(&mut self) -> bool {
        let Some(e) = &mut self.expedition else { return false };
        if e.camp != Camp::Route { return false; }
        e.camp = Camp::Shop;
        true
    }

    pub fn shop_blocked(&self, item: Goods) -> Option<&'static str> {
        let Some(e) = &self.expedition else { return Some("Closed") };
        if e.camp != Camp::Shop { return Some("Closed"); }
        match item {
            Goods::Heal if self.lives >= e.max_lives(&self.bal) => Some("Full health"),
            Goods::Training if e.shop_trained => Some("Trained"),
            Goods::Sharpen if e.sharpened => Some("Sharpened"),
            _ if self.gold < item.cost() => Some("Need gold"),
            _ => None,
        }
    }

    pub fn buy_goods(&mut self, item: Goods) -> bool {
        if self.shop_blocked(item).is_some() { return false; }
        self.gold -= item.cost();
        let e = self.expedition.as_mut().unwrap();
        if let Some(b) = e.journal.as_mut().and_then(|j| j.battles.last_mut()) {
            match item {
                Goods::Heal => b.shop.healing += 1,
                Goods::Training => b.shop.training = true,
                Goods::Sharpen => b.shop.sharpen = true,
            }
        }
        match item {
            Goods::Heal => self.lives = (self.lives + 4).min(e.max_lives(&self.bal)),
            Goods::Training => { e.training += 1; e.shop_trained = true; }
            Goods::Sharpen => e.sharpened = true,
        }
        true
    }

    pub fn rock_cost(&self) -> u32 {
        if self.has_relic(Relic::Stonebreaker) && self.expedition.as_ref().is_some_and(|e| !e.free_rock_used) {
            0
        } else { self.bal.rock_removal_cost }
    }

    pub fn twin_ready(&self) -> bool { self.wave == 2 && self.has_relic(Relic::Prism) }

    pub(super) fn twin_keep(&self, keep: usize, consumed: &[usize]) -> Option<usize> {
        if !self.twin_ready() { return None; }
        self.placed.iter().copied().rev().filter(|&i| i != keep && !consumed.contains(&i))
            .filter(|&i| self.tower(i).is_some_and(|t| t.fresh))
            .max_by_key(|&i| self.tower(i).unwrap().rank)
    }

    /// Return the total wave bonus for the HUD. Interest is calculated after ordinary
    /// payouts, before the encounter reward. Only a real wave clear calls this method.
    pub(super) fn expedition_income(&mut self) -> u32 {
        let mut bonus = self.bal.waves.wave_bonus;
        if self.has_relic(Relic::Purse) { bonus += ((self.gold + bonus) / 10).min(20); }
        if let Some(r) = self.bal.rush(self.length).filter(|_| self.expedition.is_none() && !self.endless) { bonus += r.purse; }
        if let Some(e) = &mut self.expedition {
            e.free_rock_used = false;
            if self.wave + 1 == self.length && e.current() != Encounter::Boss {
                bonus += e.current().payout();
                e.camp = Camp::Reward;
                e.shop_trained = false;
                e.sharpened = false;
            }
        }
        bonus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::{self, Skill};

    fn reload(g: &Game) -> Game {
        let mut loaded: Game = serde_json::from_str(&serde_json::to_string(g).unwrap()).unwrap();
        loaded.rebind(g.bal.clone()).unwrap();
        loaded
    }

    #[test]
    fn both_routes_reach_the_hydra_and_resume_at_each_stop() {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        for route in [Encounter::Normal, Encounter::Elite] {
            let mut g = Expedition::new(9427).battle(&bal, &maps, route, 20, 40).unwrap();
            let mut visited = Vec::new();
            for stage in 1..=4 {
                assert!(!visited.contains(&g.map.name));
                visited.push(g.map.name.clone());
                assert_eq!(g.wave, 0);
                assert_eq!(g.luck, g.expedition.as_ref().unwrap().starting_quality());
                assert_eq!(g.length, 5);
                if stage == 4 {
                    assert_eq!(g.wave_info(4).name, "Hydra");
                    assert!(g.boss_cost() >= g.lives);
                }
                let mut resumed = false;
                let mut phase = 0;
                while !matches!(g.phase, Phase::GameOver | Phase::Victory) {
                    if !bot::act_as(&mut g, Skill::Expert, 9427) { g.step(); }
                    if !resumed && g.phase == Phase::Wave && !g.creeps.is_empty() {
                        g = reload(&g);
                        resumed = true;
                    }
                    if g.phase == Phase::Wave && g.journal().unwrap().boss_stage > phase {
                        phase = g.journal().unwrap().boss_stage;
                        let count = g.creeps.len();
                        g = reload(&g);
                        assert_eq!(g.journal().unwrap().boss_stage, phase);
                        g.boss_transition();
                        assert_eq!(g.creeps.len(), count);
                    }
                    g.events.clear();
                }
                assert_eq!(g.phase, Phase::Victory);
                assert_eq!(g.waves_cleared(), stage * 5);
                g.continue_endless();
                assert!(!g.endless);
                if stage == 4 {
                    assert!(!g.in_camp());
                    let j = g.journal().unwrap();
                    assert_eq!(j.battles.len(), BATTLES);
                    assert!(j.battles.iter().all(|b| b.cleared() == WAVES));
                    for pair in j.battles.windows(2) {
                        assert!(pair[0].relic.is_some());
                        assert_eq!(pair[0].gold - pair[0].shop.cost(), pair[1].initial_gold);
                    }
                    assert_eq!(j.points().waves, 2000);
                    assert_eq!(j.points().elite, if route == Encounter::Elite { 450 } else { 0 });
                    assert_eq!(j.points().lives, g.lives as u32 * 10);
                    assert_eq!(j.points().victory, 1100);
                    break;
                }
                let offers = g.expedition.as_ref().unwrap().offers();
                assert_eq!(offers.len(), 3);
                g = reload(&g);
                assert_eq!(g.expedition.as_ref().unwrap().offers(), offers);
                assert!(g.take_relic(offers[0]));
                assert!(!g.take_relic(offers[1]));
                g = reload(&g);
                if route == Encounter::Normal && stage < 3 { assert!(g.enter_shop()); }
                if route == Encounter::Normal || stage == 3 {
                    let before = g.gold;
                    assert!(g.buy_goods(Goods::Training));
                    assert_eq!(g.gold, before - Goods::Training.cost());
                    g = reload(&g);
                    assert!(!g.buy_goods(Goods::Training));
                    g.buy_goods(Goods::Heal);
                } else { assert!(!g.buy_goods(Goods::Heal)); }
                let e = g.expedition.as_ref().unwrap();
                let next = if stage == 3 { Encounter::Boss } else { route };
                let (lives, gold) = (g.lives, g.gold);
                g = e.battle(&bal, &maps, next, lives, gold).unwrap();
                assert_eq!((g.lives, g.gold), (lives, gold));
                assert_eq!(g.expedition.as_ref().unwrap().relics.len(), stage as usize);
            }
        }
    }

    #[test]
    fn relics_and_shop_effects_stay_local() {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        let mut g = Expedition::new(39).battle(&bal, &maps, Encounter::Normal, 20, 40).unwrap();
        let plain = Game::with_options(bal.clone(), g.map.clone(), 0, 10, vec![], Some(39));
        let tower = Tower::new(Kind::Gem(1), 0, false);
        let base = plain.stats(&tower);
        assert_eq!(g.stats(&tower).damage, base.damage);
        g.expedition.as_mut().unwrap().relics = Relic::ALL.to_vec();
        assert_eq!(g.expedition.as_ref().unwrap().max_lives(&bal), 15);
        assert_eq!(g.expedition.as_ref().unwrap().starting_quality(), 2);
        assert_eq!(g.stats(&tower).damage, base.damage * 1.3);
        assert!(g.stats(&tower).slow > base.slow);
        assert_eq!(plain.stats(&tower).slow, base.slow);
        assert_eq!(plain.rock_cost(), bal.rock_removal_cost);
        assert_eq!(g.rock_cost(), 0);
        let i = g.idx((1,1));
        g.grid[i] = Occ::Rock;
        g.remove_rock(i);
        assert_eq!(g.gold, 40);
        assert_eq!(g.rock_cost(), bal.rock_removal_cost);
        assert_eq!(g.expedition_income(), 15);
        assert_eq!(g.rock_cost(), 0);
        g.gold = 500;
        assert_eq!(g.expedition_income(), 30);
        g.wave = 4;
        g.start_wave();
        g.spawn();
        let hp = g.creeps[0].hp;
        g.damage_creep(0, 10.0, i, true);
        assert!((hp - g.creeps[0].hp - 16.0).abs() < 0.01);
        g.expedition.as_mut().unwrap().camp = Camp::Shop;
        g.gold = 29;
        g.lives = 13;
        assert!(!g.buy_goods(Goods::Heal));
        g.gold = 100;
        assert!(g.buy_goods(Goods::Heal));
        assert_eq!((g.gold, g.lives), (70,15));
        assert!(!g.buy_goods(Goods::Heal));
        assert!(g.buy_goods(Goods::Sharpen));
        assert!(!g.buy_goods(Goods::Sharpen));
        assert!(g.stats(&tower).damage > base.damage * 1.4);
        assert_eq!(plain.stats(&tower).damage, base.damage);
    }

    #[test]
    fn prism_respects_combines_and_forecasts() {
        let mut g = Expedition::new(99).battle(&Balance::load().0, &MapDef::load_all().0, Encounter::Normal, 20, 40).unwrap();
        g.wave = 2;
        g.expedition.as_mut().unwrap().relics.push(Relic::Prism);
        for (gem, rank) in [(0, 2), (0, 2), (1, 1), (2, 1), (3, 0)] {
            let c = (0..g.grid.len()).map(|i| g.cell_of(i)).find(|&c| g.can_place(c).is_ok()).unwrap();
            g.place(c);
            let i = g.idx(c);
            g.grid[i] = Occ::Tower(Tower::new(Kind::Gem(gem), rank, true));
        }
        let cells = g.placed.clone();
        let mut copy = g.sim_copy();
        for b in [&mut g, &mut copy] {
            b.selected = Some(cells[0]);
            b.keep(true);
            assert_eq!(b.tower(cells[0]).unwrap().rank, 3);
            assert!(b.is_rock(cells[1]));
            assert!(!b.tower(cells[2]).unwrap().fresh);
            assert!(b.is_rock(cells[3]));
        }
    }
}
