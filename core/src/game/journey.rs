//! Expedition encounters, boss transitions and the permanent record of each board.
//! A missing journal identifies a run saved before these rules were introduced.
use super::*;
use super::expedition::{BATTLES, Goods, WAVES};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Journal {
    pub battles: Vec<Battle>,
    // Round trips through a save must never trigger a boss transition twice.
    pub boss_stage: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Purchases {
    pub healing: u32,
    pub training: bool,
    pub sharpen: bool,
}

impl Purchases {
    pub fn cost(&self) -> u32 {
        self.healing * Goods::Heal.cost() + self.training as u32 * Goods::Training.cost()
            + self.sharpen as u32 * Goods::Sharpen.cost()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Battle {
    pub map: String,
    pub kind: Encounter,
    pub initial_lives: i32,
    pub initial_gold: u32,
    pub lives: i32,
    pub gold: u32,
    pub kills: u32,
    pub forged: u32,
    pub waves: Vec<Split>,
    pub relic: Option<Relic>,
    /// Bought after this encounter, before the next board was created.
    pub shop: Purchases,
    pub leader: Option<(String, u64)>,
}

impl Battle {
    pub(super) fn new(g: &Game, kind: Encounter) -> Self {
        Self { map: g.map.name.clone(), kind, initial_lives: g.lives, initial_gold: g.gold,
            gold: g.gold, lives: g.lives, kills: 0, forged: 0, waves: vec![],
            relic: None, shop: Purchases::default(), leader: None }
    }

    pub fn cleared(&self) -> u32 { self.waves.iter().filter(|w| w.lives > 0).count() as u32 }

    pub fn clean(&self) -> u32 {
        let mut lives = self.initial_lives;
        let mut clean = 0;
        for w in &self.waves {
            if w.lives == lives && lives > 0 { clean += 1; }
            lives = w.lives;
        }
        clean
    }

    pub fn points(&self) -> Points {
        let cleared = self.cleared();
        let won = cleared == WAVES;
        let hydra = won && self.kind == Encounter::Boss;
        Points {
            waves: cleared * 100,
            clean: self.clean() * 25,
            elite: if won && self.kind == Encounter::Elite { 150 } else { 0 },
            unassisted: if won && self.waves.last().is_some_and(|w| w.powers == 0) { 75 } else { 0 },
            // A full clear always outranks even a flawless loss on wave 20.
            victory: if hydra { 1100 } else { 0 },
            lives: if hydra { self.lives.max(0) as u32 * 10 } else { 0 },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Points {
    pub waves: u32,
    pub clean: u32,
    pub elite: u32,
    pub unassisted: u32,
    pub victory: u32,
    pub lives: u32,
}

impl Points {
    pub fn total(self) -> u32 {
        self.waves + self.clean + self.elite + self.unassisted + self.victory + self.lives
    }
}

impl Journal {
    pub fn points(&self) -> Points {
        let mut result = Points::default();
        for battle in &self.battles {
            let p = battle.points();
            result.waves += p.waves;
            result.clean += p.clean;
            result.elite += p.elite;
            result.unassisted += p.unassisted;
            result.victory += p.victory;
            result.lives += p.lives;
        }
        result
    }

    pub(super) fn valid(&self, g: &Game, e: &Expedition) -> bool {
        self.battles.len() == e.path.len() && self.boss_stage <= 2
            && self.battles.iter().enumerate().all(|(i,b)| {
                let current = i + 1 == self.battles.len();
                b.kind == e.path[i] && b.relic == e.relics.get(i).copied()
                    && b.waves.len() <= WAVES as usize && b.shop.healing <= 5
                    && (1..=20).contains(&b.initial_lives) && (1..=20).contains(&b.lives)
                    && if current { b.waves == g.history && b.waves.len() == g.wave as usize && b.map == g.map.name }
                       else { b.cleared() == WAVES }
            })
    }
}

// A shuffled deck of pairs ensures seven distinct previews across the four forks.
// Resolve by name rather than assuming the order in a developer's balance file.
#[derive(Clone, Copy)]
pub struct Pack(pub &'static str, pub u32, pub &'static str, pub u32);

const PACKS: [Pack; 7] = [
    Pack("Runners", 8, "Imps", 4),
    Pack("Grunts", 6, "Guardians", 3),
    Pack("Armored", 5, "Menders", 4),
    Pack("Swarm", 10, "Slimes", 3),
    Pack("Brutes", 5, "Warded", 4),
    Pack("Revenants", 4, "Swarm", 9),
    Pack("Imps", 6, "Menders", 6),
];

impl Pack {
    pub fn label(self) -> String { format!("{} ×{} + {} ×{}", self.0,self.1,self.2,self.3) }

    fn resolve(self, bal: &Balance) -> Option<[(usize,u32);2]> {
        let index = |name| bal.waves.kinds.iter().position(|k| k.name == name);
        Some([(index(self.0)?, self.1), (index(self.2)?, self.3)])
    }
}

impl Expedition {
    pub fn pack(&self, stage: usize, kind: Encounter) -> Option<Pack> {
        self.journal.as_ref()?;
        if stage >= BATTLES { return None; }
        let mut pairs = PACKS;
        expedition::shuffle(&mut pairs, self.seed ^ 0xB413_2F77_E334_802B);
        pairs.get(stage * 2 + usize::from(kind == Encounter::Elite)).copied()
    }

    pub(super) fn pack_wave(&self, w: u32, bal: &Balance) -> Option<[(usize, u32); 2]> {
        if w != 2 { return None; }
        self.pack(self.path.len().checked_sub(1)?, self.current())?.resolve(bal)
    }
}

impl Game {
    pub fn journal(&self) -> Option<&Journal> { self.expedition.as_ref()?.journal.as_ref() }

    pub(super) fn record_battle_wave(&mut self) {
        // A forecast runs in endless mode on a disposable copy.
        if self.endless || self.journal().is_none() { return; }
        let leader = self.grid.iter().filter_map(|o| match o {
            Occ::Tower(t) if !t.fresh && t.damage_dealt > 0.0 => Some(t),
            _ => None,
        }).max_by(|a,b| a.damage_dealt.total_cmp(&b.damage_dealt))
            .map(|t| (self.tower_name(t), t.damage_dealt.round() as u64));
        let Some(b) = self.expedition.as_mut().and_then(|e| e.journal.as_mut())
            .and_then(|j| j.battles.last_mut()) else { return };
        b.waves.clone_from(&self.history);
        b.lives = self.lives;
        b.gold = self.gold;
        b.kills = self.total_kills;
        b.forged = self.stats.forged;
        b.leader = leader;
    }

    pub fn boss_plan(&self) -> Option<&'static str> {
        self.journal()?;
        Some(if self.expedition.as_ref()?.current() == Encounter::Boss {
            "At 67% and 33% HP, two Hydralings break away. The Hydra speeds up by 30% at 33% HP and splits into six on death."
        } else {
            "At half HP the Juggernaut charges 40% faster, loses 4 armor and becomes vulnerable to slows."
        })
    }

    pub fn boss_phase_label(&self) -> Option<&'static str> {
        let stage = self.journal()?.boss_stage;
        Some(match (self.expedition.as_ref()?.current(), stage) {
            (Encounter::Boss, 0) => "Hydra · Brood at 67%",
            (Encounter::Boss, 1) => "Hydra · Frenzy at 33%",
            (Encounter::Boss, _) => "Hydra · Frenzy +30% speed",
            (_, 0) => "Juggernaut · Charge at 50%",
            _ => "Juggernaut · Charging · Slow now",
        })
    }

    pub(super) fn boss_transition(&mut self) {
        if self.wave + 1 != WAVES { return; }
        let Some(e) = &mut self.expedition else { return };
        let hydra = e.current() == Encounter::Boss;
        let Some(j) = &mut e.journal else { return };
        let Some(c) = self.creeps.iter_mut().find(|c| c.boss && c.hp > 0.0) else { return };
        let hp = c.hp / c.max_hp;
        let phase = if hydra { u8::from(hp <= 2.0/3.0) + u8::from(hp <= 1.0/3.0) } else { u8::from(hp <= 0.5) };
        if phase <= j.boss_stage { return; }
        let crossed = phase - j.boss_stage;
        j.boss_stage = phase;
        let (pos, next, traveled) = (c.pos, c.next, c.traveled);
        let color = rgb(self.bal.waves.kinds[c.kind].color);
        let label = if hydra {
            if phase == 2 { c.speed *= 1.30; }
            if let Some(child) = self.bal.waves.kinds[c.kind].split_kind {
                for i in 0..crossed * 2 {
                    let offset = vec2(self.sim_range(-0.3,0.3),self.sim_range(-0.3,0.3));
                    self.spawn_creep(child, pos + offset, next, traveled - i as f32 * 0.1);
                }
            }
            if phase == 2 { "Hydra frenzy! +30% speed" } else { "Hydralings break away!" }
        } else {
            c.armor = (c.armor - 4.0).max(0.0);
            c.speed *= 1.40;
            c.unslowable = false;
            "Armor shattered! Slow the Juggernaut"
        };
        self.flash(label);
        self.events.push(Event::Puff { pos, color });
        self.fx.push(Fx { kind: FxKind::Ring(pos, 2.6), color, t: 0.0, life: 0.7 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::Save;

    fn first_board() -> Game {
        Expedition::new(9427).battle(&Balance::load().0, &MapDef::load_all().0,
            Encounter::Normal, 20, 40).unwrap()
    }

    #[test]
    fn juggernaut_charge_and_hydra_broods_trigger_once() {
        let mut g = first_board();
        g.wave = WAVES - 1;
        g.start_wave();
        g.spawn();
        let (armor, speed) = (g.creeps[0].armor, g.creeps[0].speed);
        assert!(!g.creeps[0].can_slow());
        g.creeps[0].hp = g.creeps[0].max_hp * 0.5;
        g.boss_transition();
        g.boss_transition();
        assert!(g.creeps[0].can_slow());
        assert_eq!(g.creeps[0].speed, speed * 1.4);
        assert_eq!(g.creeps[0].armor, armor - 4.0);

        for burst in [false, true] {
            let mut g = first_board();
            g.expedition.as_mut().unwrap().path = vec![Encounter::Normal, Encounter::Elite,
                Encounter::Normal, Encounter::Boss];
            g.wave = WAVES - 1;
            g.start_wave();
            g.spawn();
            let speed = g.creeps[0].speed;
            if !burst {
                g.creeps[0].hp = g.creeps[0].max_hp * 0.65;
                g.boss_transition();
                g.boss_transition();
                assert_eq!(g.creeps.len(), 3);
                assert_eq!(g.creeps[0].speed, speed);
            }
            g.creeps[0].hp = g.creeps[0].max_hp * 0.32;
            g.boss_transition();
            g.boss_transition();
            assert_eq!(g.creeps.len(), 5);
            assert_eq!(g.creeps[0].speed, speed * 1.3);
            assert!(g.creeps[1..].iter().all(|c| g.bal.waves.kinds[c.kind].name == "Hydralings"));
        }
    }

    #[test]
    fn pack_previews_match_spawn_counts_and_old_saves_keep_original_rules() {
        let g = first_board();
        let e = g.expedition.as_ref().unwrap();
        let mut labels = Vec::new();
        for i in 0..BATTLES {
            let routes: &[Encounter] = if i == BATTLES - 1 { &[Encounter::Boss] }
                else { &[Encounter::Normal, Encounter::Elite] };
            for &kind in routes {
                let pack = e.pack(i, kind).unwrap();
                assert!(pack.resolve(&g.bal).is_some());
                assert!(!labels.contains(&pack.label()));
                labels.push(pack.label());
            }
        }
        let pack = e.pack(0, Encounter::Normal).unwrap();
        let groups = g.mixed_groups(2).unwrap();
        assert_eq!((groups[0].name.as_str(), groups[0].count), (pack.0, pack.1));
        assert_eq!((groups[1].name.as_str(), groups[1].count), (pack.2, pack.3));

        let mut saved = serde_json::to_value(&g).unwrap();
        saved["expedition"].as_object_mut().unwrap().remove("journal");
        let mut old: Game = serde_json::from_value(saved).unwrap();
        old.rebind(g.bal.clone()).unwrap();
        assert!(old.journal().is_none() && old.mixed_groups(2).is_none());
        old.wave = WAVES - 1;
        old.start_wave();
        old.spawn();
        old.creeps[0].hp = 1.0;
        old.boss_transition();
        assert!(!old.creeps[0].can_slow());
    }

    #[test]
    fn reports_keep_failed_waves_without_awarding_points() {
        let mut g = first_board();
        g.start_wave();
        g.lives = 0;
        g.step();
        assert_eq!(g.phase, Phase::GameOver);
        let j = g.journal().unwrap();
        assert_eq!(j.battles[0].waves.len(), 1);
        assert_eq!(j.points().total(), 0);
        let mut b = j.battles[0].clone();
        b.kind = Encounter::Elite;
        b.lives = b.initial_lives - 1;
        let mut split = b.waves.pop().unwrap();
        split.lives = b.lives;
        for wave in 1..=WAVES {
            split.wave = wave;
            b.waves.push(split.clone());
        }
        assert_eq!(b.points().total(), 500 + 100 + 150 + 75);
        b.waves.last_mut().unwrap().tick += 5000;
        assert_eq!(b.points().total(), 825);
        b.waves.last_mut().unwrap().powers = 1;
        assert_eq!(b.points().total(), 750);
        let mut save = Save::default();
        assert!(save.record_expedition(5, 0, Some(750)));
        assert!(!save.record_expedition(5, 0, Some(750)));
        assert!(!save.record_expedition(20, 15, None));
        let r = save.record(expedition::RECORD);
        assert_eq!((r.expedition_points, r.runs, r.wins), (Some(750), 3, 1));
    }
}
