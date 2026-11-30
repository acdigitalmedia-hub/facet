//! Medals and achievements.
//!
//! **Medals** come straight from the records, per map, difficulty and run length (runs without
//! mutators): bronze for a win, silver for a win with at least half the lives left, gold for
//! a win without losing a life. Records from before medals existed count.
//!
//! **Achievements** are unlocked by [`check`], called by the client when something happens in
//! a run (never in debug runs or editor playtests). What's been unlocked, and the specials
//! ever forged (for Collector), live in the save.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::Balance;
use crate::game::{Game, Kind, Occ, Phase};
use crate::save::{Save, record_key};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub fn name(self) -> &'static str {
        match self {
            Medal::Bronze => "Bronze",
            Medal::Silver => "Silver",
            Medal::Gold => "Gold",
        }
    }
}

/// The medal earned on `map` at difficulty `diff` (index) and run length `length`.
pub fn medal(save: &Save, bal: &Balance, map: &str, diff: usize, length: u32) -> Option<Medal> {
    let d = bal.difficulties.get(diff)?;
    let tag = (length != bal.wave_count()).then_some(length);
    let lives = save.records.get(&record_key(map, &d.name, tag, &[]))?.best_win_lives?;
    Some(if lives >= d.lives {
        Medal::Gold
    } else if lives * 2 >= d.lives {
        Medal::Silver
    } else {
        Medal::Bronze
    })
}

/// The best medal on a map at any difficulty and length.
pub fn best_medal(save: &Save, bal: &Balance, map: &str) -> Option<Medal> {
    (0..bal.difficulties.len()).flat_map(|d| bal.waves.lengths.iter().map(move |&l| (d, l))).filter_map(|(d, l)| medal(save, bal, map, d, l)).max()
}

/// Unlocked achievements and what counts towards them across runs.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Trophies {
    /// Achievement id → date unlocked (YYYY-MM-DD).
    pub unlocked: BTreeMap<String, String>,
    /// Names of the specials ever forged.
    pub forged: BTreeSet<String>,
}

pub struct Achievement {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
}

const fn a(id: &'static str, name: &'static str, desc: &'static str) -> Achievement {
    Achievement { id, name, desc }
}

pub const ALL: &[Achievement] = &[
    a("first_win", "First Light", "Win a run."),
    a("flawless", "Flawless", "Win a run without losing a life."),
    a("hard", "Hardened", "Win on Hard."),
    a("nightmare", "Nightmare's End", "Win on Nightmare."),
    a("long", "The Long Road", "Win a 40-wave run."),
    a("forge", "Forged in Fire", "Forge a special tower."),
    a("ascend", "Ascended", "Forge an ascended special tower (one made from other specials)."),
    a("collector", "Collector", "Forge every special tower at least once."),
    a("radiant", "Radiant", "Own a gem of the highest quality."),
    a("four", "Four of a Kind", "Combine four matching gems at once."),
    a("winding", "Winding Road", "Stretch the enemies' path to 3× its shortest length."),
    a("labyrinth", "Labyrinth", "Stretch the enemies' path to 4× its shortest length."),
    a("stone", "Set in Stone", "Win without removing a rock."),
    a("purist", "Purist", "Win without forging a special tower."),
    a("dragon", "Dragonslayer", "Clear the Elder Dragon's wave without losing a life."),
    a("leviathan", "Leviathan's Bane", "Clear the Leviathan's wave without losing a life."),
    a("hoard", "Dragon's Hoard", "Hold 750 gold at once."),
    a("beyond", "Beyond the End", "Clear 50 waves in one run (endless counts)."),
    a("mutated", "Twisted Rules", "Win with a mutator on."),
    a("daily", "Daily Ritual", "Win a daily challenge."),
    a("racer", "Photo Finish", "Finish first in a race against the Expert."),
    a("cartographer", "Cartographer", "Win on every built-in map."),
    a("gold_medal", "Gold Standard", "Earn a gold medal."),
    a("golden_atlas", "Golden Atlas", "Earn a gold medal on every built-in map."),
];

pub fn find(id: &str) -> Option<&'static Achievement> {
    ALL.iter().find(|a| a.id == id)
}

/// What the client knows about the run beyond the game itself.
pub struct Facts<'a> {
    pub game: &'a Game,
    /// The run's main waves were all cleared (now or earlier, for endless).
    pub won: bool,
    pub daily: bool,
    /// Played on a built-in map.
    pub builtin_map: bool,
    /// A wave (0-based) just cleared without losing a life.
    pub clean_wave: Option<u32>,
    /// Finished first in a settled race that had an Expert rival.
    pub beat_expert: bool,
}

/// Progress towards a counted achievement: (have, need). None for one-off achievements.
pub fn progress(id: &str, save: &Save, bal: &Balance, builtin_maps: &[&str]) -> Option<(u32, u32)> {
    match id {
        "collector" => Some((bal.specials.iter().filter(|s| save.trophies.forged.contains(&s.name)).count() as u32, bal.specials.len() as u32)),
        "cartographer" => Some((builtin_maps.iter().filter(|m| best_medal(save, bal, m).is_some() || won_with_mutators(save, m)).count() as u32, builtin_maps.len() as u32)),
        "golden_atlas" => Some((builtin_maps.iter().filter(|m| best_medal(save, bal, m) == Some(Medal::Gold)).count() as u32, builtin_maps.len() as u32)),
        _ => None,
    }
}

fn won_with_mutators(save: &Save, map: &str) -> bool {
    let prefix = format!("{map} / ");
    save.records.iter().any(|(k, r)| k.starts_with(&prefix) && r.wins > 0)
}

/// Unlocks whatever the run now qualifies for. Returns the newly unlocked achievements
/// (the caller stores the save and shows them).
pub fn check(save: &mut Save, f: &Facts, builtin_maps: &[&str], today: &str) -> Vec<&'static Achievement> {
    let g = f.game;
    let bal = &g.bal;
    // Specials on the board count as forged (also catches older saved runs).
    for o in &g.grid {
        if let Occ::Tower(t) = o
            && let Kind::Special(r) = t.kind
        {
            save.trophies.forged.insert(bal.specials[r].name.clone());
        }
    }
    let mut hit: Vec<&str> = Vec::new();
    let towers = || g.grid.iter().filter_map(|o| if let Occ::Tower(t) = o { Some(t) } else { None });
    let won = f.won;
    if won {
        hit.push("first_win");
        if g.stats.lives_lost == 0 {
            hit.push("flawless");
        }
        match bal.difficulties[g.diff].name.as_str() {
            "Hard" => hit.push("hard"),
            "Nightmare" => hit.push("nightmare"),
            _ => {}
        }
        if g.length >= 40 {
            hit.push("long");
        }
        if g.stats.rocks_removed == 0 {
            hit.push("stone");
        }
        if g.stats.forged == 0 && !towers().any(|t| matches!(t.kind, Kind::Special(_))) {
            hit.push("purist");
        }
        if !g.mutators.is_empty() {
            hit.push("mutated");
        }
        if f.daily {
            hit.push("daily");
        }
    }
    if !save.trophies.forged.is_empty() {
        hit.push("forge");
    }
    let ascended = |name: &str| bal.specials.iter().any(|s| s.name == name && s.ascended);
    if save.trophies.forged.iter().any(|n| ascended(n)) {
        hit.push("ascend");
    }
    if towers().any(|t| matches!(t.kind, Kind::Gem(_)) && !t.fresh && t.rank >= bal.max_tier()) {
        hit.push("radiant");
    }
    if g.stats.four_kinds > 0 {
        hit.push("four");
    }
    if f.builtin_map && matches!(g.phase, Phase::Build | Phase::Choose | Phase::Wave) {
        let bare = g.bare_route_len().max(1) as f32;
        let ratio = g.route.len() as f32 / bare;
        if ratio >= 3.0 {
            hit.push("winding");
        }
        if ratio >= 4.0 {
            hit.push("labyrinth");
        }
    }
    if let Some(w) = f.clean_wave {
        match g.wave_info(w).name.as_str() {
            "Elder Dragon" => hit.push("dragon"),
            "Leviathan" => hit.push("leviathan"),
            _ => {}
        }
    }
    if g.gold >= 750 {
        hit.push("hoard");
    }
    if g.wave >= 50 {
        hit.push("beyond");
    }
    if f.beat_expert {
        hit.push("racer");
    }
    let mut new = unlock(save, hit, today);
    new.extend(check_records(save, bal, builtin_maps, today));
    new
}

/// Achievements the records alone prove (also run at startup, so wins from before
/// achievements existed count).
pub fn check_records(save: &mut Save, bal: &Balance, builtin_maps: &[&str], today: &str) -> Vec<&'static Achievement> {
    let mut hit: Vec<&str> = Vec::new();
    for (k, r) in &save.records {
        if r.wins == 0 {
            continue;
        }
        hit.push("first_win");
        if k.starts_with("Daily ") {
            hit.push("daily");
            continue;
        }
        if k.contains(" · 40 waves") {
            hit.push("long");
        }
        if k.contains(" / Hard") {
            hit.push("hard");
        }
        if k.contains(" / Nightmare") {
            hit.push("nightmare");
        }
        if k.contains(" + ") {
            hit.push("mutated");
        }
    }
    let golds = builtin_maps.iter().filter(|m| best_medal(save, bal, m) == Some(Medal::Gold)).count();
    if golds > 0 {
        // A gold medal is a win without losing a life.
        hit.push("gold_medal");
        hit.push("flawless");
    }
    for id in ["collector", "cartographer", "golden_atlas"] {
        if progress(id, save, bal, builtin_maps).is_some_and(|(have, need)| need > 0 && have >= need) {
            hit.push(id);
        }
    }
    unlock(save, hit, today)
}

fn unlock(save: &mut Save, hit: Vec<&str>, today: &str) -> Vec<&'static Achievement> {
    let mut new = Vec::new();
    for id in hit {
        if !save.trophies.unlocked.contains_key(id)
            && let Some(a) = find(id)
        {
            save.trophies.unlocked.insert(id.to_string(), today.to_string());
            new.push(a);
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::Record;

    #[test]
    fn medals_and_record_unlocks() {
        let (bal, _) = Balance::load();
        let normal = bal.difficulties[0].clone();
        let mut save = Save::default();
        let win = |lives| Record { runs: 1, wins: 1, best_cleared: 20, best_win_lives: Some(lives) };
        save.records.insert(record_key("Crossroads", &normal.name, None, &[]), win(normal.lives));
        save.records.insert(record_key("The Coil", &normal.name, None, &[]), win(normal.lives / 2));
        save.records.insert(record_key("Hourglass", &normal.name, None, &[]), win(1));
        save.records.insert(record_key("Riverbend", &normal.name, Some(40), &[]), win(3));
        assert_eq!(medal(&save, &bal, "Crossroads", 0, bal.wave_count()), Some(Medal::Gold));
        assert_eq!(medal(&save, &bal, "The Coil", 0, bal.wave_count()), Some(Medal::Silver));
        assert_eq!(medal(&save, &bal, "Hourglass", 0, bal.wave_count()), Some(Medal::Bronze));
        assert_eq!(medal(&save, &bal, "Riverbend", 0, 40), Some(Medal::Bronze));
        assert_eq!(medal(&save, &bal, "Riverbend", 0, bal.wave_count()), None);
        let maps = ["Crossroads", "The Coil", "Hourglass", "Riverbend"];
        let new: Vec<&str> = check_records(&mut save, &bal, &maps, "2026-01-01").iter().map(|a| a.id).collect();
        for id in ["first_win", "long", "gold_medal", "flawless", "cartographer"] {
            assert!(new.contains(&id), "{id} not unlocked: {new:?}");
        }
        assert!(!new.contains(&"golden_atlas"));
        // Nothing unlocks twice.
        assert!(check_records(&mut save, &bal, &maps, "2026-01-02").is_empty());
    }
}
