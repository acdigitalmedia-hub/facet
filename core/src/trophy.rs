//! Medals and achievements.
//!
//! **Medals** come straight from the records, per map, difficulty and run length (runs without
//! mutators): bronze for a win, silver for a win with at least half the lives left, gold for
//! a win without losing a life. Records from before medals existed count.
//!
//! **Achievements** are unlocked by [`check`], called by the client when something happens in
//! a run (never in debug runs or editor playtests). What's been unlocked, the specials ever
//! forged (for Collector) and lifetime counts (kills, bosses, ...) live in the save. Each
//! achievement has a [`Tier`]: the client gives harder ones a bigger fanfare.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::Balance;
use crate::game::{Event, Game, Kind, Occ, Phase};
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
    /// Lifetime counts across all runs (see the `COUNT_*` keys).
    pub counts: BTreeMap<String, u64>,
    /// Names of the enemies ever faced (they show in the Bestiary).
    pub met: BTreeSet<String>,
    /// Enemies defeated, by name.
    pub slain: BTreeMap<String, u64>,
}

pub const COUNT_KILLS: &str = "kills";
pub const COUNT_BOSSES: &str = "bosses";
pub const COUNT_COMBINES: &str = "combines";
pub const COUNT_ROCKS: &str = "rocks";
pub const COUNT_WAVES: &str = "waves";

/// How hard an achievement is. Hard ones are announced as rare, with more fanfare.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Tier {
    Easy,
    Medium,
    Hard,
}

pub struct Achievement {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub tier: Tier,
}

const fn e(id: &'static str, name: &'static str, desc: &'static str) -> Achievement {
    Achievement { id, name, desc, tier: Tier::Easy }
}
const fn m(id: &'static str, name: &'static str, desc: &'static str) -> Achievement {
    Achievement { id, name, desc, tier: Tier::Medium }
}
const fn h(id: &'static str, name: &'static str, desc: &'static str) -> Achievement {
    Achievement { id, name, desc, tier: Tier::Hard }
}

pub const ALL: &[Achievement] = &[
    // Winning
    e("first_win", "First Light", "Clear a run."),
    m("flawless", "Flawless", "Clear a run without losing a life."),
    m("hard", "Hardened", "Clear a run on Hard."),
    h("nightmare", "Nightmare's End", "Clear a run on Nightmare."),
    h("unbreakable", "Unbreakable", "Clear a run on Nightmare without losing a life."),
    m("long", "The Long Road", "Clear a run of 40 waves or more."),
    h("by_a_thread", "By a Thread", "Clear a run with exactly 1 life left."),
    m("stone", "Set in Stone", "Clear a run without removing a rock."),
    m("purist", "Purist", "Clear a run without forging a special tower."),
    h("minimalist", "Less Is More", "Clear at least 20 waves with 10 or fewer towers on the board."),
    m("team_effort", "Team Effort", "Clear a run with no single tower dealing more than a quarter of the damage."),
    h("one_gem_army", "One-Gem Army", "Clear a run of 40 waves or more where one tower dealt over 60% of the damage."),
    e("mutated", "Twisted Rules", "Clear a run with a mutator on."),
    h("rule_breaker", "Rule Breaker", "Clear a run with three or more mutators on."),
    m("architect", "Architect", "Clear a run on a map you made in the editor."),
    // Towers
    e("forge", "Forged in Fire", "Forge a special tower."),
    m("ascend", "Ascended", "Forge an ascended special tower (one made from other specials)."),
    h("collector", "Collector", "Forge every special tower at least once."),
    m("radiant", "Radiant", "Own a gem of the highest quality."),
    e("fine_taste", "Fine Taste", "Raise gem quality to its highest level."),
    e("four", "Four of a Kind", "Combine four matching gems at once."),
    m("sharpshooter", "Sharpshooter", "Have one tower defeat 150 enemies in a run."),
    e("polished", "Polished", "Refine a gem."),
    e("against_the_grain", "Against the Grain", "Recut a gem to complete a recipe."),
    m("master_craft", "Master Craftsman", "Raise a special tower to level 5."),
    // The maze
    e("winding", "Winding Road", "Stretch the enemies' path to 3× its shortest length."),
    m("labyrinth", "Labyrinth", "Stretch the enemies' path to 4× its shortest length."),
    m("to_the_letter", "To the Letter", "Plan a maze of 40 cells or more, then build every one of them."),
    m("trial_gold", "Pathfinder", "Earn a gold medal in a Maze Trial."),
    h("trial_set", "Twelve of Twelve", "Earn gold in all twelve standing Maze Trials."),
    h("trial_beat", "Outbuilt", "Match or beat the builder's own path in a Maze Trial."),
    e("clutch", "Clutch", "Defeat an enemy a single step from your gate."),
    // Waves
    m("dragon", "Dragonslayer", "Clear the Elder Dragon's wave without losing a life."),
    m("leviathan", "Leviathan's Bane", "Clear the Leviathan's wave without losing a life."),
    m("gremlins", "Gremlin Wrangler", "Clear a Gremlins wave without losing a life."),
    h("spirit_ward", "Spirit Ward", "Clear the Phantoms wave without losing a life."),
    m("beyond", "Beyond the End", "Clear 50 waves in one run (endless counts)."),
    h("endless_night", "Endless Night", "Clear 75 waves in one run."),
    e("fast_forward", "Fast Forward", "Clear a wave at 8× speed or faster."),
    // Gold
    e("hoard", "Dragon's Hoard", "Hold 750 gold at once."),
    e("all_in", "All In", "Start a boss wave with less than 10 gold to your name."),
    m("arsenal", "Full Arsenal", "Use all four emergency powers in one wave."),
    // Over many runs
    e("quarry", "Quarryman", "Remove 50 rocks across all your runs."),
    m("gem_cutter", "Gem Cutter", "Combine gems 25 times across all your runs."),
    m("exterminator", "Exterminator", "Defeat 5,000 enemies across all your runs."),
    m("giant_slayer", "Giant Slayer", "Defeat 25 bosses across all your runs."),
    m("veteran", "Veteran", "Clear 250 waves across all your runs."),
    h("bestiary", "Know Your Enemy", "Defeat every kind of enemy in the Bestiary at least once."),
    // Modes
    m("boss_rush", "Seven Down", "Clear a Boss Rush."),
    h("boss_rush_clean", "Royal Flush", "Clear a Boss Rush on Hard or Nightmare without losing a life."),
    e("daily", "Daily Ritual", "Clear a daily challenge."),
    m("devotee", "Devotee", "Clear 7 daily challenges."),
    m("racer", "Photo Finish", "Finish first in a race against the Expert."),
    h("grand_prix", "Grand Prix", "Finish first in a race against five rivals."),
    m("last_standing", "Last One Standing", "Be the last one standing against three or more rivals."),
    m("fast_lane", "Fast Lane", "Win a Race against three or more rivals."),
    h("survivor", "Sole Survivor", "Win Last One Standing against five Expert rivals."),
    // Medals
    m("cartographer", "Cartographer", "Clear every built-in map."),
    m("gold_medal", "Gold Standard", "Earn a gold medal."),
    h("golden_atlas", "Golden Atlas", "Earn a gold medal on every built-in map."),
    // Odds and ends
    e("nostalgia", "Old Favorites", "Switch to the classic soundtrack."),
];

/// Lifetime counters behind the "across all your runs" achievements: (id, count key, goal).
const LIFETIME: [(&str, &str, u64); 5] = [
    ("quarry", COUNT_ROCKS, 50),
    ("gem_cutter", COUNT_COMBINES, 25),
    ("exterminator", COUNT_KILLS, 5000),
    ("giant_slayer", COUNT_BOSSES, 25),
    ("veteran", COUNT_WAVES, 250),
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
    /// Came first in a race that just settled.
    pub race_won: Option<RaceWin>,
    /// Played on one of the player's own maps (not an editor playtest).
    pub custom_map: bool,
    /// The selected game speed.
    pub speed: u32,
}

/// A race the player won.
pub struct RaceWin {
    pub contest: crate::game::Contest,
    pub rivals: Vec<crate::bot::Skill>,
}

/// Adds this frame's events to the lifetime counts. Returns true if a wave was cleared.
pub fn tally(save: &mut Save, bal: &Balance, events: &[Event]) -> bool {
    let mut cleared = false;
    let slain = &mut save.trophies.slain;
    let c = &mut save.trophies.counts;
    let mut add = |k: &str| *c.entry(k.to_string()).or_default() += 1;
    for e in events {
        match e {
            Event::Death { boss, kind, .. } => {
                add(COUNT_KILLS);
                if let Some(k) = bal.waves.kinds.get(*kind) {
                    *slain.entry(k.name.clone()).or_default() += 1;
                }
                if *boss {
                    add(COUNT_BOSSES);
                }
            }
            Event::Combine { .. } => add(COUNT_COMBINES),
            Event::RockRemoved { .. } => add(COUNT_ROCKS),
            Event::WaveClear | Event::Victory => {
                add(COUNT_WAVES);
                cleared = true;
            }
            _ => {}
        }
    }
    cleared
}

/// Marks the enemies on the board as faced.
pub fn meet(save: &mut Save, g: &Game) {
    let mut seen = 0u64;
    for c in &g.creeps {
        let bit = 1u64.checked_shl(c.kind as u32).unwrap_or(0);
        if bit != 0 && seen & bit == 0 {
            seen |= bit;
            let name = &g.bal.waves.kinds[c.kind].name;
            if !save.trophies.met.contains(name) {
                save.trophies.met.insert(name.clone());
            }
        }
    }
}

/// Marks the enemies faced in runs from before the Bestiary, going by the waves cleared.
pub fn meet_from_records(save: &mut Save, bal: &Balance) {
    for (key, r) in &save.records {
        if key == crate::game::expedition::RECORD {
            continue;
        }
        let length = bal.waves.lengths.iter().copied().chain([crate::data::RUSH]).find(|l| key.contains(&format!(" · {l} waves"))).unwrap_or(bal.wave_count());
        for k in (0..r.best_cleared).flat_map(|w| bal.kinds_in_wave(w, length)) {
            save.trophies.met.insert(bal.waves.kinds[k].name.clone());
        }
    }
}

/// Unlocks achievements by id that the client decides on (such as Old Favorites).
pub fn grant(save: &mut Save, ids: &[&str], today: &str) -> Vec<&'static Achievement> {
    unlock(save, ids.to_vec(), today)
}

/// Gold medals in the trials that are always there.
pub fn trial_golds(save: &Save) -> u32 {
    crate::game::trial::SET.iter().filter(|s| save.trials.get(&s.0).and_then(|b| b.medal()) == Some(Medal::Gold)).count() as u32
}

fn daily_wins(save: &Save) -> u32 {
    save.records.iter().filter(|(k, r)| k.starts_with("Daily ") && r.wins > 0).count() as u32
}

/// Progress towards a counted achievement: (have, need). None for one-off achievements.
pub fn progress(id: &str, save: &Save, bal: &Balance, builtin_maps: &[&str]) -> Option<(u32, u32)> {
    match id {
        "collector" => Some((bal.specials.iter().filter(|s| save.trophies.forged.contains(&s.name)).count() as u32, bal.specials.len() as u32)),
        "cartographer" => Some((builtin_maps.iter().filter(|m| best_medal(save, bal, m).is_some() || won_with_mutators(save, m)).count() as u32, builtin_maps.len() as u32)),
        "golden_atlas" => Some((builtin_maps.iter().filter(|m| best_medal(save, bal, m) == Some(Medal::Gold)).count() as u32, builtin_maps.len() as u32)),
        "bestiary" => Some((bal.waves.kinds.iter().filter(|k| save.trophies.slain.contains_key(&k.name)).count() as u32, bal.waves.kinds.len() as u32)),
        "trial_set" => Some((trial_golds(save), crate::game::trial::SET.len() as u32)),
        "devotee" => Some((daily_wins(save).min(7), 7)),
        _ => LIFETIME.iter().find(|l| l.0 == id).map(|&(_, key, goal)| (save.trophies.counts.get(key).copied().unwrap_or(0).min(goal) as u32, goal as u32)),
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
    // Things that are judged at the moment of victory (endless play afterwards doesn't count).
    if g.phase == Phase::Victory {
        let nightmare = bal.difficulties[g.diff].name == "Nightmare";
        if nightmare && g.stats.lives_lost == 0 {
            hit.push("unbreakable");
        }
        if bal.rush(g.length).is_some() {
            hit.push("boss_rush");
            if g.stats.lives_lost == 0 && g.diff > 0 {
                hit.push("boss_rush_clean");
            }
        }
        if g.lives == 1 {
            hit.push("by_a_thread");
        }
        if g.length >= 20 && towers().count() <= 10 {
            hit.push("minimalist");
        }
        let total = g.stats.damage as f32;
        let top = towers().map(|t| t.damage_dealt).fold(g.stats.best_ingredient_damage, f32::max);
        if total > 0.0 && top <= total * 0.25 {
            hit.push("team_effort");
        }
        if total > 0.0 && top > total * 0.6 && g.length >= 40 {
            hit.push("one_gem_army");
        }
        if g.mutators.len() >= 3 {
            hit.push("rule_breaker");
        }
        if f.custom_map {
            hit.push("architect");
        }
    }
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
    if g.luck_cost().is_none() {
        hit.push("fine_taste");
    }
    if towers().any(|t| t.kills >= 150) {
        hit.push("sharpshooter");
    }
    if g.powers_used.len() == 4 && g.powers_used.iter().all(|&u| u) {
        hit.push("arsenal");
    }
    if g.stats.refined > 0 {
        hit.push("polished");
    }
    if g.stats.recut_ready > 0 {
        hit.push("against_the_grain");
    }
    if towers().any(|t| matches!(t.kind, Kind::Special(_)) && t.rank + 1 >= bal.special_level_mult.len() && bal.special_level_mult.len() >= 5) {
        hit.push("master_craft");
    }
    let exit = g.map.waypoints.last().map(|w| (w.0 as f32 + 0.5, w.1 as f32 + 0.5));
    for e in &g.events {
        match e {
            Event::Death { pos, .. } if exit.is_some_and(|(x, y)| (pos.x - x).hypot(pos.y - y) < 1.0) => hit.push("clutch"),
            Event::WaveStart { boss: true, .. } if g.gold < 10 => hit.push("all_in"),
            Event::WaveClear | Event::Victory if f.speed >= 8 => hit.push("fast_forward"),
            _ => {}
        }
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
            "Gremlins" => hit.push("gremlins"),
            "Phantoms" => hit.push("spirit_ward"),
            _ => {}
        }
    }
    if g.gold >= 750 {
        hit.push("hoard");
    }
    if g.wave >= 50 {
        hit.push("beyond");
    }
    if g.wave >= 75 {
        hit.push("endless_night");
    }
    if let Some(r) = &f.race_won {
        use crate::bot::Skill;
        use crate::game::Contest;
        if r.rivals.contains(&Skill::Expert) {
            hit.push("racer");
        }
        if r.rivals.len() >= 5 {
            hit.push("grand_prix");
        }
        if r.contest == Contest::Race && r.rivals.len() >= 3 {
            hit.push("fast_lane");
        }
        if r.contest == Contest::LastStanding && r.rivals.len() >= 3 {
            hit.push("last_standing");
        }
        if r.contest == Contest::LastStanding && r.rivals.len() >= 5 && r.rivals.iter().all(|&s| s == Skill::Expert) {
            hit.push("survivor");
        }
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
        if k.contains(" · 40 waves") || k.contains(" · 50 waves") {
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
    for id in ["collector", "cartographer", "golden_atlas", "devotee", "bestiary"].into_iter().chain(LIFETIME.iter().map(|l| l.0)) {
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
        let win = |lives| Record { runs: 1, wins: 1, best_cleared: 20, best_win_lives: Some(lives), best_race: None, ..Default::default() };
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

    /// Old saves know their enemies from the waves they cleared; the Bestiary achievement needs
    /// every one defeated.
    #[test]
    fn enemies_met_and_defeated() {
        let (bal, _) = Balance::load();
        let mut save = Save::default();
        meet_from_records(&mut save, &bal);
        assert!(save.trophies.met.is_empty());
        save.records.insert("Crossroads / Normal".into(), Record { runs: 1, best_cleared: 12, ..Default::default() });
        meet_from_records(&mut save, &bal);
        let met = |s: &Save, n: &str| s.trophies.met.contains(n);
        let mut other = Save::default();
        other.records.insert("Crossroads / Normal · 7 waves".into(), Record { runs: 1, best_cleared: 2, ..Default::default() });
        meet_from_records(&mut other, &bal);
        assert_eq!(other.trophies.met.iter().map(|s| s.as_str()).collect::<Vec<_>>(), ["Juggernaut", "Wraith"]);
        // Twelve waves: up to the Broodmothers and what bursts out of them, but not the Wraith.
        assert!(met(&save, "Grunts") && met(&save, "Broodmothers") && met(&save, "Hydralings") && !met(&save, "Wraith") && !met(&save, "Slimes"));
        save.records.insert("Crossroads / Normal · 50 waves".into(), Record { runs: 1, best_cleared: 50, ..Default::default() });
        meet_from_records(&mut save, &bal);
        for k in &bal.waves.kinds {
            assert!(met(&save, &k.name), "{} never comes in the longest run", k.name);
            assert!(!k.tip.is_empty(), "{} has no hint", k.name);
        }
        assert_eq!(progress("bestiary", &save, &bal, &[]), Some((0, bal.waves.kinds.len() as u32)));
        for k in &bal.waves.kinds {
            assert!(check_records(&mut save, &bal, &[], "2026-01-01").iter().all(|a| a.id != "bestiary"));
            save.trophies.slain.insert(k.name.clone(), 1);
        }
        assert!(check_records(&mut save, &bal, &[], "2026-01-01").iter().any(|a| a.id == "bestiary"));
    }

    #[test]
    fn lifetime_counts_and_tiers() {
        let (bal, _) = Balance::load();
        let mut save = Save::default();
        let death = |boss| Event::Death { pos: crate::game::GVec2::ZERO, color: crate::color::GOLD, boss, kind: 0 };
        assert!(!tally(&mut save, &bal, &[death(false), death(true)]));
        assert!(tally(&mut save, &bal, &[Event::WaveClear]));
        assert_eq!(save.trophies.counts[COUNT_KILLS], 2);
        assert_eq!(save.trophies.counts[COUNT_BOSSES], 1);
        assert_eq!(save.trophies.slain[&bal.waves.kinds[0].name], 2);
        assert_eq!(progress("giant_slayer", &save, &bal, &[]), Some((1, 25)));
        save.trophies.counts.insert(COUNT_BOSSES.into(), 30);
        let new: Vec<&str> = check_records(&mut save, &bal, &[], "2026-01-01").iter().map(|a| a.id).collect();
        assert_eq!(new, ["giant_slayer"]);
        assert_eq!(progress("giant_slayer", &save, &bal, &[]), Some((25, 25)));
        // Ids are unique, and every tier is used.
        let ids: BTreeSet<&str> = ALL.iter().map(|a| a.id).collect();
        assert_eq!(ids.len(), ALL.len());
        for t in [Tier::Easy, Tier::Medium, Tier::Hard] {
            assert!(ALL.iter().any(|a| a.tier == t));
        }
        assert_eq!(grant(&mut save, &["nostalgia"], "2026-01-01").len(), 1);
    }
}
