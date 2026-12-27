//! Emergency powers: one-off spells bought with gold during a wave, each once per wave, priced
//! by the wave number (`power_costs` in the balance). They're for the wave that would break
//! you, and a reason to keep some gold in hand late in a long run.
//!
//! - **Starfall** strikes where the enemies are thickest and nearest your gate: heavy damage
//!   that ignores armor and shields, scaled to the wave (it clears ordinary enemies, a boss
//!   only takes a chunk).
//! - **Frost** slows eligible enemies already on the board for six seconds.
//! - **Revealing Light** shows invisible enemies to every tower for the rest of the wave.
//! - **Skyhook** drags flyers down: slowed, and taking double damage for a while.

use glam::Vec2;

use super::{Event, Fx, FxKind, Game, Phase};
use crate::color::Color;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Power {
    Starfall,
    Frost,
    Light,
    Skyhook,
}

/// Starfall: radius (cells) and damage, in multiples of this wave's enemy HP.
pub const STARFALL_RADIUS: f32 = 2.5;
const STARFALL_HP: f32 = 3.0;
const BOSS_HP_CAP: f32 = 0.30;
/// Duration of the half-speed effect.
const FROST_SECS: f32 = 6.0;
/// Skyhook: flyers take this much more damage, and are slowed, for this long.
pub const HOOK_DAMAGE: f32 = 2.0;
pub const HOOK_SECS: f32 = 8.0;

impl Power {
    pub const ALL: [Power; 4] = [Power::Starfall, Power::Frost, Power::Light, Power::Skyhook];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Power::Starfall => "Starfall",
            Power::Frost => "Frost",
            Power::Light => "Revealing Light",
            Power::Skyhook => "Skyhook",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Power::Starfall => "Stars strike where the enemies are thickest and nearest your gate, through armor and shields. Bosses lose up to 30% of their maximum HP.",
            Power::Frost => "Halve speed for 6 seconds for enemies on the board that can be slowed.",
            Power::Light => "Invisible enemies are seen by every tower for the rest of the wave.",
            Power::Skyhook => "Flyers are dragged low: half speed, and they take double damage for 8 seconds.",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Power::Starfall => Color::new(1.0, 0.8, 0.35, 1.0),
            Power::Frost => Color::new(0.55, 0.85, 1.0, 1.0),
            Power::Light => Color::new(1.0, 0.95, 0.7, 1.0),
            Power::Skyhook => Color::new(0.75, 0.6, 1.0, 1.0),
        }
    }
}

impl Game {
    /// What a power costs on the current wave.
    pub fn power_price(&self, p: Power) -> u32 {
        let c = self.bal.power_costs.get(p.index()).copied().unwrap_or_default();
        c.base + c.per_wave * (self.bal.strength(self.wave, self.length) + 1)
    }

    /// Why a power can't be used right now, if it can't.
    pub fn power_blocked(&self, p: Power) -> Option<&'static str> {
        if self.phase != Phase::Wave {
            return Some("Only during a wave");
        }
        if self.powers_used.get(p.index()).copied().unwrap_or(false) {
            return Some("Already used this wave");
        }
        let queued = |matches: fn(&crate::data::WaveKind) -> bool| {
            self.spawn_left > 0 && self.pending_spawns().any(|k| matches(&self.bal.waves.kinds[k]))
        };
        match p {
            Power::Starfall if !self.creeps.iter().any(|c| c.hp > 0.0) => return Some("No enemies on the board yet"),
            Power::Frost if !self.creeps.iter().any(|c| c.can_slow()) => return Some("No enemies can be slowed right now"),
            Power::Light if !self.creeps.iter().any(|c| c.hp > 0.0 && c.invisible) && !queued(|k| k.invisible) => return Some("No invisible enemies this wave"),
            Power::Skyhook if !self.creeps.iter().any(|c| c.hp > 0.0 && c.air) && !queued(|k| k.air) => return Some("No flyers this wave"),
            _ => {}
        }
        if self.gold < self.power_price(p) {
            return Some("Not enough gold");
        }
        None
    }

    /// Casts a power. Returns false (with a message) if it can't be used now.
    pub fn use_power(&mut self, p: Power) -> bool {
        if self.playback.is_some() { return false; }
        if let Some(why) = self.power_blocked(p) {
            self.flash(why);
            self.events.push(Event::Error);
            return false;
        }
        self.log(super::Decision::Cast(p));
        self.spend(self.power_price(p));
        // (A run saved mid-wave by an older version has no list yet.)
        self.powers_used.resize(Power::ALL.len(), false);
        self.powers_used[p.index()] = true;
        self.stats.powers += 1;
        let col = p.color();
        let mut at = None;
        match p {
            Power::Starfall => {
                let spot = self.starfall_spot().unwrap_or_default();
                let dmg = self.wave_info(self.wave).hp * STARFALL_HP;
                for c in &mut self.creeps {
                    if c.pos.distance(spot) <= STARFALL_RADIUS {
                        // Through armor and shields; the kill is the board's (no tower bounty).
                        c.hp -= if c.boss { dmg.min(c.max_hp * BOSS_HP_CAP) } else { dmg };
                        if c.hp <= 0.0 {
                            c.last_hit = None;
                        }
                        c.flash = 0.15;
                        c.struck = true;
                    }
                }
                self.fx.push(Fx { kind: FxKind::Ring(spot, STARFALL_RADIUS), color: col, t: 0.0, life: 0.8 });
                at = Some(spot);
            }
            Power::Frost => {
                for c in &mut self.creeps {
                    if c.can_slow() {
                        c.power_slow_t = c.power_slow_t.max(FROST_SECS);
                    }
                }
            }
            Power::Light => self.light = true,
            Power::Skyhook => {
                for c in self.creeps.iter_mut().filter(|c| c.air) {
                    c.hooked = HOOK_SECS;
                    if c.can_slow() {
                        c.power_slow_t = c.power_slow_t.max(HOOK_SECS);
                    }
                }
                // Flyers still to come get hooked as they arrive, for the same time.
                self.hook_t = HOOK_SECS;
            }
        }
        // Every enemy it touched shows it.
        let marks: Vec<Vec2> = match p {
            Power::Starfall => Vec::new(),
            Power::Frost => self.creeps.iter().filter(|c| c.can_slow()).map(|c| c.pos).collect(),
            Power::Light => self.creeps.iter().filter(|c| c.invisible).map(|c| c.pos).collect(),
            Power::Skyhook => self.creeps.iter().filter(|c| c.air).map(|c| c.pos).collect(),
        };
        for pos in marks {
            self.events.push(Event::Puff { pos, color: col });
        }
        self.events.push(Event::Power { power: p, pos: at });
        self.flash(format!("{}!", p.name()));
        true
    }

    /// Where Starfall would land: the enemy whose surroundings hold the most enemies,
    /// weighted towards those nearest your gate.
    pub fn starfall_spot(&self) -> Option<Vec2> {
        let total = (self.route.len().max(1)) as f32;
        let weight = |c: &super::Creep| 1.0 + 2.0 * (c.traveled / total).clamp(0.0, 1.0) + if c.boss { 1.0 } else { 0.0 };
        self.creeps
            .iter()
            .filter(|a| a.hp > 0.0)
            .map(|a| {
                let score: f32 = self.creeps.iter().filter(|b| b.hp > 0.0 && b.pos.distance(a.pos) <= STARFALL_RADIUS).map(weight).sum();
                (a.pos, score)
            })
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(p, _)| p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::{self, Skill};
    use crate::data::{Balance, MapDef};

    /// Plays (with the bot) until wave `w` (0-based) has enemies on the board.
    fn into_wave(w: u32) -> Game {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::with_options(bal, map, 0, 40, Vec::new(), Some(5));
        while !(g.wave == w && g.phase == Phase::Wave && g.creeps.len() >= 4) {
            assert!(g.phase != Phase::GameOver, "lost before wave {w}");
            if !bot::act_as(&mut g, Skill::Expert, 0) {
                g.step();
            }
            g.events.clear();
        }
        g
    }

    fn wave(w: u32, diff: usize) -> Game {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), diff, 20, vec![], Some(8));
        g.gold = 1_000;
        g.wave = w - 1;
        g.start_wave();
        g.step();
        g
    }

    #[test]
    fn starfall_respects_boss_cap_on_every_difficulty() {
        for diff in 0..3 {
            for w in [10, 15, 20] {
                let mut g = wave(w, diff);
                assert!(g.creeps[0].boss);
                assert!(g.use_power(Power::Starfall));
                let boss = &g.creeps[0];
                assert!((boss.hp / boss.max_hp - 0.7).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn frost_refuses_immune_waves_without_charging() {
        for w in [10, 16] {
            let mut g = wave(w, 0);
            assert!(!g.use_power(Power::Frost));
            assert_eq!((g.gold, g.stats.powers), (1_000, 0));
            assert!(!g.powers_used[Power::Frost.index()]);
        }
    }

    #[test]
    fn power_and_tower_slows_expire_independently() {
        for (power, seconds) in [(Power::Frost, 6), (Power::Skyhook, 8)] {
            let mut g = wave(5, 0);
            assert!(g.use_power(power));
            g.apply_slow(0, 0.65);
            assert_eq!(g.creeps[0].effective_slow(), 0.65);
            for _ in 0..180 { g.step(); }
            assert_eq!(g.creeps[0].effective_slow(), 0.5);
            for _ in 180..seconds * 60 - 30 { g.step(); }
            g.apply_slow(0, 0.25);
            assert_eq!(g.creeps[0].effective_slow(), 0.5);
            for _ in 0..40 { g.step(); }
            assert_eq!(g.creeps[0].effective_slow(), 0.25);
        }
    }

    #[test]
    fn damage_stops_at_remaining_shield_and_health() {
        let mut g = wave(1, 0);
        g.grid[0] = super::super::Occ::Tower(super::super::Tower::new(super::super::Kind::Gem(0), 0, false));
        g.creeps[0].shield = 5.0;
        g.damage_creep(0, 200.0, 0, true);
        g.damage_creep(0, 200.0, 0, true);
        assert_eq!(g.stats.damage, 15.0);
        assert_eq!(g.stats.overkill, 185.0);
        assert_eq!(g.tower(0).unwrap().damage_dealt, 15.0);
        let mut g = wave(1, 0);
        g.creeps[0].poison_t = 2.0;
        g.creeps[0].poison_dps = 10000.0;
        g.step();
        assert_eq!(g.stats.damage, 10.0);
    }

    #[test]
    fn powers_cost_gold_once_per_wave_and_work() {
        let mut g = into_wave(4);
        g.gold = 10_000;
        // Starfall: the enemies near the spot lose a lot of health.
        let spot = g.starfall_spot().unwrap();
        let near: Vec<(u64, f32)> = g.creeps.iter().filter(|c| c.pos.distance(spot) <= STARFALL_RADIUS).map(|c| (c.id, c.hp)).collect();
        assert!(!near.is_empty());
        let price = g.power_price(Power::Starfall);
        assert!(g.use_power(Power::Starfall));
        assert_eq!(g.gold, 10_000 - price);
        for (id, hp) in near {
            if let Some(c) = g.creeps.iter().find(|c| c.id == id) {
                assert!(c.hp < hp - g.wave_info(g.wave).hp, "hit hard");
            }
        }
        assert_eq!(g.power_blocked(Power::Starfall), Some("Already used this wave"));
        // Frost slows everything that can be slowed.
        assert!(g.use_power(Power::Frost));
        assert!(g.creeps.iter().filter(|c| c.can_slow()).all(|c| c.effective_slow() >= 0.5 && c.power_slow_t >= 5.9));
        // Not a flying wave: Skyhook has nothing to do.
        if !g.wave_info(g.wave).air && !g.creeps.iter().any(|c| c.air) {
            assert_eq!(g.power_blocked(Power::Skyhook), Some("No flyers this wave"));
        }
        // Prices rise with the waves; the next wave starts fresh.
        let w4 = g.power_price(Power::Frost);
        while g.phase == Phase::Wave {
            g.step();
        }
        assert!(g.power_price(Power::Frost) > w4);
        assert_eq!(g.power_blocked(Power::Frost), Some("Only during a wave"));
        assert_eq!(g.stats.powers, 2);
    }

    #[test]
    fn mixed_wave_checks_live_and_remaining_targets() {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 50, vec![], Some(9));
        g.gold = 1_000;
        // Wave 46 deals Guardian, Flyer, Guardian, Flyer, Guardian.
        g.wave = 45;
        g.start_wave();
        assert_eq!(g.power_blocked(Power::Skyhook), None);
        for _ in 0..4 {
            g.spawn();
            g.spawn_left -= 1;
        }
        assert_eq!(g.power_blocked(Power::Skyhook), None);
        g.creeps.retain(|c| !c.air);
        assert_eq!(g.spawn_left, 1);
        assert!(!g.use_power(Power::Skyhook));
        assert_eq!((g.gold, g.stats.powers), (1_000, 0));
        // A non-leading invisible kind still justifies Revealing Light.
        let shade = g.bal.waves.kinds.iter().position(|k| k.invisible).unwrap();
        g.bal.late_kinds[5][1].0 = shade;
        g.start_wave();
        assert_eq!(g.power_blocked(Power::Light), None);
    }

    #[test]
    fn skyhook_doubles_damage_on_flyers() {
        let (bal, _) = Balance::load();
        // The first flying wave.
        let w = (0..20).find(|&w| {
            let g = Game::with_options(bal.clone(), MapDef::load_all().0.swap_remove(0), 0, 40, Vec::new(), Some(5));
            g.wave_info(w).air
        });
        let mut g = into_wave(w.unwrap());
        g.gold = 10_000;
        assert!(g.creeps.iter().all(|c| c.air));
        assert!(g.use_power(Power::Skyhook));
        assert!(g.creeps.iter().all(|c| c.hooked > 0.0));
        let (id, before) = (g.creeps[0].id, g.creeps[0].hp + g.creeps[0].shield);
        g.creeps[0].armor = 0.0;
        g.creeps[0].shred = 0.0;
        let src = (0..g.grid.len()).find(|&i| g.tower(i).is_some()).unwrap();
        g.damage_creep(0, 10.0, src, true);
        let c = g.creeps.iter().find(|c| c.id == id).unwrap();
        assert!((before - (c.hp + c.shield) - 20.0).abs() < 0.01, "10 damage doubled");
    }
}
