//! Computer players, used by the balance tools, the title-screen demo and (later) as opponents.
//!
//! Three skill levels, modelled on how people actually play gem maze defense:
//!
//! - **Amateur** builds a maze that only roughly follows the path, keeps whichever gem hits
//!   hardest, sometimes misses a combine or a ready recipe, only thinks about invisible enemies
//!   once they're the next wave, and saves gold instead of spending it.
//! - **Proficient** lengthens the path as much as it can with every gem, always combines and
//!   forges, gets a detector in time, and spends gold on quality, then specials.
//! - **Expert** plays like the strategy guides say: make the path pass the middle again and
//!   again, put the towers where the path doubles back (each tower sees the road several times),
//!   keep gems for what the next waves need (flyers, invisible, bosses), plan toward recipes,
//!   value slows and auras where they help most, target bosses with everything, and spend gold
//!   on the towers that matter.
//!
//! Every decision is a pure function of the game state (plus a seed for the amateur's
//! mistakes), so a bot can be stepped from anywhere and replays the same way.

use std::borrow::Cow;

use crate::data::Ing;
use crate::game::{Game, Kind, Occ, Phase, Stats, Target, Tower};
use crate::path::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Skill {
    Amateur,
    Proficient,
    Expert,
    /// Plays like a maze-first human: builds the maze like the expert, but keeps whichever new
    /// gem shows the biggest damage number, forges any recipe the moment it's ready, buys gem
    /// quality as soon as it can and upgrades the hardest-hitting special. No planning for what
    /// later waves need. Offered as a race rival; on the bench it's `--skill mazer`.
    Mazer,
}

impl Skill {
    pub const ALL: [Skill; 3] = [Skill::Amateur, Skill::Proficient, Skill::Expert];

    pub fn name(self) -> &'static str {
        match self {
            Skill::Amateur => "Amateur",
            Skill::Proficient => "Proficient",
            Skill::Expert => "Expert",
            Skill::Mazer => "Mazer",
        }
    }

    pub fn parse(s: &str) -> Option<Skill> {
        Skill::ALL.into_iter().chain([Skill::Mazer]).find(|k| k.name().eq_ignore_ascii_case(s) || k.name()[..1].eq_ignore_ascii_case(s))
    }
}

/// The original bot (proficient), for callers that don't pick a skill.
pub fn act(g: &mut Game) -> bool {
    act_as(g, Skill::Proficient, 0)
}

/// Makes one decision if the game is waiting on the player (Build or Choose phase).
/// Returns true if it did something; in Wave phase the caller should keep stepping.
/// `seed` varies the amateur's mistakes between players.
pub fn act_as(g: &mut Game, skill: Skill, seed: u64) -> bool {
    match g.phase {
        Phase::Build => {
            if g.placed.is_empty() {
                spend(g, skill, seed);
                if skill == Skill::Expert {
                    set_targets(g);
                }
            }
            let spot = match skill {
                Skill::Amateur => amateur_spot(g, seed),
                Skill::Proficient => proficient_spot(g),
                Skill::Expert => expert_spot(g),
                Skill::Mazer => mazer_spot(g),
            };
            // Every spot near the path may be taken while room is left elsewhere: use that
            // rather than stalling the round.
            let spot = spot.or_else(|| (0..g.grid.len()).map(|i| g.cell_of(i)).find(|&c| g.can_place(c).is_ok()));
            match spot {
                Some(c) => {
                    if let Some(offers) = g.draft_offers() {
                        g.draft_pick = draft_choice(g, skill, seed, c, &offers);
                    }
                    g.place(c);
                },
                None if g.no_room => g.skip_round(),
                None => return false,
            }
            true
        }
        Phase::Choose => {
            // High Stakes: risk the second best new gem, unless it's needed for something.
            if g.has(crate::game::Mutator::HighStakes) && !g.gambled {
                let ready = g.available_recipes();
                let mut fresh: Vec<usize> = g.placed.iter().copied().filter(|&i| g.tower(i).is_some_and(|t| t.fresh)).collect();
                fresh.sort_by_key(|&i| (std::cmp::Reverse(g.tower(i).unwrap().rank), i));
                let spare = |i: usize| g.can_gamble(i) && g.combine_steps(i) == 0 && !ready.iter().any(|(_, ings)| ings.contains(&i));
                if let Some(i) = fresh.into_iter().skip(1).find(|&i| spare(i)) {
                    g.gamble(i);
                    return true;
                }
            }
            match skill {
                Skill::Amateur => amateur_choose(g, seed),
                Skill::Proficient => proficient_choose(g),
                Skill::Expert => expert_choose(g),
                Skill::Mazer => mazer_choose(g),
            }
            true
        }
        // During a wave the stronger bots reach for emergency powers when it gets close; the
        // caller keeps stepping either way.
        Phase::Wave => {
            if matches!(skill, Skill::Expert | Skill::Mazer) {
                wave_powers(g);
            }
            false
        }
        _ => false,
    }
}

/// Emergency powers, when enemies are about to get through: Frost and Starfall when several
/// (or a boss) are near the gate, Skyhook when flyers are well on their way, Revealing Light
/// when unseen enemies are getting far.
fn wave_powers(g: &mut Game) {
    use crate::game::Power;
    if g.creeps.is_empty() {
        return;
    }
    let route = g.route.len().max(1) as f32;
    let at = |w: (i32, i32)| glam::Vec2::new(w.0 as f32 + 0.5, w.1 as f32 + 0.5);
    let (start, exit) = (at(g.map.waypoints[0]), at(*g.map.waypoints.last().unwrap()));
    let span = start.distance(exit).max(1.0);
    let progress = |c: &crate::game::Creep| if c.air { 1.0 - c.pos.distance(exit) / span } else { c.traveled / route };
    // Lives about to be lost: enemies on the last stretch with most of their health left.
    let at_risk: i32 = g.creeps.iter().filter(|c| c.hp > c.max_hp * 0.4 && progress(c) > 0.85).map(|c| c.lives).sum();
    // Early gold builds the board (quality first): powers wait until quality is maxed, unless
    // a boss is about to get out and that would end the run.
    let run_ending = g.creeps.iter().any(|c| c.boss && progress(c) > 0.85 && c.lives >= g.lives);
    if g.luck_cost().is_some() && !run_ending {
        return;
    }
    // Worth gold only when it's a real share of the lives left.
    let threshold = (g.lives / 4).max(3);
    let mut want = Vec::new();
    if at_risk >= threshold {
        want.push(Power::Frost);
        // Starfall clears ordinary enemies but only dents a boss: only for a crowd.
        let crowd = g.starfall_spot().map_or(0, |p| {
            g.creeps.iter().filter(|c| !c.boss && c.pos.distance(p) <= crate::game::STARFALL_RADIUS && progress(c) > 0.7).count()
        });
        if crowd >= 3 {
            want.push(Power::Starfall);
        }
    }
    let flyers: Vec<_> = g.creeps.iter().filter(|c| c.air && c.hp > c.max_hp * 0.5).collect();
    let flying_risk: i32 = flyers.iter().filter(|c| progress(c) > 0.6).map(|c| c.lives).sum();
    if flying_risk >= threshold {
        want.push(Power::Skyhook);
    }
    if g.creeps.iter().any(|c| c.invisible && !c.visible() && progress(c) > 0.6) {
        want.push(Power::Light);
    }
    for p in want {
        if g.power_blocked(p).is_none() {
            g.use_power(p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Shared helpers

/// A cheap deterministic "random" number in [0, 1) for a decision point.
fn noise(g: &Game, seed: u64, salt: u64) -> f32 {
    let mut x = seed ^ (g.wave as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (g.placed.len() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ g.rev.rotate_left(17) ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 32;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Empty cells near the path where a gem may go, with the route that would result. Cells
/// the route doesn't pass through leave it unchanged (borrowed), so only cells on the route
/// need a new path search.
fn candidates(g: &Game) -> Vec<(Cell, Cow<'_, [Cell]>)> {
    let mut on_route = vec![false; g.grid.len()];
    let mut near = vec![false; g.grid.len()];
    for &p in &g.route {
        on_route[g.idx(p)] = true;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let q = (p.0 + dx, p.1 + dy);
                if g.in_bounds(q) {
                    near[g.idx(q)] = true;
                }
            }
        }
    }
    let mut out = Vec::new();
    for i in 0..g.grid.len() {
        let c = g.cell_of(i);
        if !near[i] || !matches!(g.grid[i], Occ::Empty) || g.is_waypoint(c) || g.phase != Phase::Build {
            continue;
        }
        if !on_route[i] {
            out.push((c, Cow::Borrowed(g.route.as_slice())));
        } else if let Some(r) = g.route_with(Some(i)) {
            out.push((c, Cow::Owned(r)));
        }
    }
    out
}

fn near_path(route: &[Cell], c: Cell, d: i32) -> bool {
    route.iter().any(|p| (p.0 - c.0).abs() <= d && (p.1 - c.1).abs() <= d)
}

/// How many steps of the ground route lie within `range` of a cell: a tower there gets this
/// many chances to shoot each enemy, so a spot where the path doubles back counts each pass.
fn coverage(route: &[Cell], c: Cell, range: f32) -> f32 {
    let r2 = range * range;
    route
        .iter()
        .filter(|p| {
            let (dx, dy) = ((p.0 - c.0) as f32, (p.1 - c.1) as f32);
            dx * dx + dy * dy <= r2
        })
        .count() as f32
}

/// Expert: distinct route cells within `range` of `c`, each counted once, weighted up to 2x
/// for cells nearer the keeper (route end), where enemies are worth most to hit.
fn keeper_view(route: &[Cell], c: Cell, range: f32) -> f32 {
    let r2 = range * range;
    let n = route.len() as f32;
    let mut seen: Vec<Cell> = Vec::new();
    let mut sum = 0.0f32;
    for (idx, p) in route.iter().enumerate() {
        let (dx, dy) = ((p.0 - c.0) as f32, (p.1 - c.1) as f32);
        if dx * dx + dy * dy <= r2 && !seen.contains(p) {
            seen.push(*p);
            sum += 1.0 + idx as f32 / n;
        }
    }
    sum
}

/// The same for flyers, which go straight from checkpoint to checkpoint.
fn air_coverage(g: &Game, c: Cell, range: f32) -> f32 {
    let w = &g.map.waypoints;
    let p = (c.0 as f32, c.1 as f32);
    let mut n = 0.0;
    for seg in w.windows(2) {
        let (a, b) = ((seg[0].0 as f32, seg[0].1 as f32), (seg[1].0 as f32, seg[1].1 as f32));
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len * 2.0).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            if (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) <= range * range {
                n += 0.5;
            }
        }
    }
    n
}

/// Damage per second against one target, counting crits, splash and chains roughly.
fn raw_dps(s: &Stats) -> f32 {
    let hit = s.damage * (1.0 + s.crit);
    let spread = 1.0 + s.splash * 0.6 + s.chain as f32 * 0.35;
    hit / s.cooldown.max(0.1) * spread + s.poison * 0.6 / s.cooldown.max(0.1) + s.burn * 0.5
}

/// The most likely quality for a new gem at the current quality level.
fn typical_tier(g: &Game) -> usize {
    let odds = &g.bal.luck_odds[g.luck.min(g.bal.luck_odds.len() - 1)];
    odds.iter().enumerate().max_by_key(|(_, o)| **o).map_or(0, |(t, _)| t)
}

fn has_detector(g: &Game) -> bool {
    g.grid.iter().any(|o| matches!(o, Occ::Tower(t) if !t.fresh && g.stats(t).detect))
}

fn towers(g: &Game) -> impl Iterator<Item = (usize, &Tower)> {
    g.grid.iter().enumerate().filter_map(|(i, o)| if let Occ::Tower(t) = o { Some((i, t)) } else { None })
}

// ---------------------------------------------------------------------------------------------
// Gold

fn spend(g: &mut Game, skill: Skill, seed: u64) {
    // A recipe a recut away (no Rough gems turn up at top quality): the Mazer recuts for it
    // and forges when it chooses, as it forges anything ready. (The Expert plans its own
    // recipes: recutting for whichever was close cost it 3 of 48 long runs.)
    if matches!(skill, Skill::Mazer) {
        while let Some(&(_, i, _)) = g.recut_paths().first() {
            if !g.recut_cost(i).is_some_and(|c| g.gold >= c) {
                break;
            }
            g.recut(i);
        }
    }
    match skill {
        Skill::Amateur => {
            // Saves up and buys quality a little late (it used to wait for double the price and
            // never upgraded specials), then now and then puts spare gold into a special or a gem.
            if let Some(c) = g.luck_cost() {
                if g.gold >= c + c / 2 && noise(g, seed, 7) < 0.7 {
                    g.buy_luck();
                }
            } else if noise(g, seed, 8) < 0.5 {
                if let Some(i) = (0..g.grid.len()).find(|&i| g.special_upgrade_cost(i).is_some_and(|c| g.gold >= c)) {
                    g.upgrade_special(i);
                } else {
                    refine_hardest_hitting(g);
                }
            }
        }
        Skill::Proficient => loop {
            if g.luck_cost().is_some_and(|c| g.gold >= c) {
                g.buy_luck();
                continue;
            }
            let up = (0..g.grid.len()).find(|&i| g.special_upgrade_cost(i).is_some_and(|c| g.gold >= c));
            match up {
                Some(i) if g.luck_cost().is_none() => g.upgrade_special(i),
                _ if g.luck_cost().is_none() && refine_hardest_hitting(g) => {}
                _ => break,
            }
        },
        Skill::Mazer => loop {
            if g.luck_cost().is_some_and(|c| g.gold >= c) {
                g.buy_luck();
                continue;
            }
            // The special with the biggest damage number that gold can upgrade now.
            let up = (0..g.grid.len())
                .filter(|&i| g.special_upgrade_cost(i).is_some_and(|c| g.gold >= c))
                .max_by(|&a, &b| g.stats(g.tower(a).unwrap()).damage.total_cmp(&g.stats(g.tower(b).unwrap()).damage));
            match up {
                Some(i) => g.upgrade_special(i),
                // Then refine the gem with the biggest damage number.
                None if g.luck_cost().is_none() && refine_hardest_hitting(g) => {}
                None => break,
            }
        },
        Skill::Expert => loop {
            // Quality first while it's cheap compared to what a special upgrade would add;
            // late on, the best-placed special is worth more than another quality level.
            let ctx = Ctx::new(g);
            // The special level that adds the most per gold (a cheap level on a good tower
            // beats an expensive Mastery level on the best one).
            let best_up = (0..g.grid.len())
                .filter_map(|i| {
                    let c = g.special_upgrade_cost(i)?;
                    let r = g.tower(i)?.rank;
                    let m = &g.bal.special_level_mult;
                    Some((i, c, tower_value(g, i, &g.route, &ctx) * (m[r + 1] / m[r] - 1.0) / c as f32))
                })
                .max_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(i, c, _)| (i, c));
            let luck = g.luck_cost();
            let prefer_up = best_up.is_some_and(|(_, c)| luck.is_none_or(|l| g.wave >= 18 && c <= l * 2));
            if !prefer_up && luck.is_some_and(|c| g.gold >= c) {
                g.buy_luck();
                continue;
            }
            match best_up {
                Some((i, c)) if g.gold >= c && (prefer_up || luck.is_none()) => g.upgrade_special(i),
                // Spare gold once quality is maxed: refine the gem doing the most for the maze
                // per gold, unless saving for an affordable-soon special level.
                _ if luck.is_none() && best_up.is_none_or(|(_, c)| g.gold >= c * 3) => {
                    let best = (0..g.grid.len())
                        .filter_map(|i| {
                            let c = g.refine_cost(i).filter(|&c| g.gold >= c)?;
                            let t = g.tower(i)?;
                            let gain = g.bal.tier_damage_mult[t.rank + 1] / g.bal.tier_damage_mult[t.rank] - 1.0;
                            Some((i, tower_value(g, i, &g.route, &ctx) * gain / c as f32))
                        })
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    match best {
                        Some((i, _)) => g.refine(i),
                        None => break,
                    }
                }
                _ => break,
            }
        },
    }
}

/// Refines the affordable gem with the biggest damage number. Returns false if none.
fn refine_hardest_hitting(g: &mut Game) -> bool {
    // With gold to spare: never so much that the next special level waits longer.
    let next_special = (0..g.grid.len()).filter_map(|i| g.special_upgrade_cost(i)).min().unwrap_or(0);
    let best = (0..g.grid.len())
        .filter(|&i| g.refine_cost(i).is_some_and(|c| g.gold >= c + next_special))
        .max_by(|&a, &b| g.stats(g.tower(a).unwrap()).damage.total_cmp(&g.stats(g.tower(b).unwrap()).damage));
    match best {
        Some(i) => {
            g.refine(i);
            true
        }
        None => false,
    }
}

/// Expert: everything on Strongest for boss waves (focus the big one), else First.
fn set_targets(g: &mut Game) {
    let boss = g.wave_info(g.wave).boss;
    let cells: Vec<usize> = towers(g).filter(|(_, t)| !t.fresh).map(|(i, _)| i).collect();
    for i in cells {
        let slow = g.tower(i).is_some_and(|t| g.stats(t).slow > 0.0);
        g.set_target(i, if boss && !slow { Target::Strongest } else { Target::First });
    }
}

// ---------------------------------------------------------------------------------------------
// Placement

/// Proficient: the spot that lengthens the route most, near the current path.
fn longest_spot(g: &Game) -> Option<Cell> {
    let mut best: Option<(usize, Cell)> = None;
    for (c, r) in candidates(g) {
        if near_path(&r, c, 2) && best.as_ref().is_none_or(|(l, _)| r.len() > *l) {
            best = Some((r.len(), c));
        }
    }
    best.map(|b| b.1)
}

/// Maximize path length. Break equal gains by how much of both routes a tower
/// could reach here, so scan order doesn't send every tower to the same corner.
fn proficient_spot(g: &Game) -> Option<Cell> {
    let mut best: Option<(usize, f32, Cell)> = None;
    for (c, r) in candidates(g) {
        if best.is_some_and(|(len, _, _)| r.len() < len) || !near_path(&r, c, 2) {
            continue;
        }
        let coverage = keeper_view(&r, c, 4.0) + air_coverage(g, c, 4.0);
        if best.is_none_or(|(len, score, _)| r.len() > len || coverage > score) {
            best = Some((r.len(), coverage, c));
        }
    }
    best.map(|(_, _, c)| c).or_else(|| longest_spot(g))
}

/// Amateur: somewhere along the path that makes it a bit longer, without much planning.
fn amateur_spot(g: &Game, seed: u64) -> Option<Cell> {
    let base = g.route.len();
    let mut opts: Vec<(f32, Cell)> = candidates(g)
        .into_iter()
        .filter(|(c, r)| near_path(&g.route, *c, 1) || near_path(r, *c, 1))
        .enumerate()
        .map(|(k, (c, r))| {
            let gain = r.len() as f32 - base as f32;
            (gain + noise(g, seed, 100 + k as u64) * 6.0, c)
        })
        .collect();
    if opts.is_empty() {
        return longest_spot(g);
    }
    opts.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some(opts[0].1)
}

/// Expert: every gem is a maze wall, and one of each round's five becomes a tower where it
/// stands, so a spot is worth the path it adds plus how much road a tower there would see.
/// The first gems of a round go where a tower would do most; once a strong gem is down, the
/// rest go where they lengthen the maze most. A short look-ahead avoids walling off the
/// next good spot.
fn expert_spot(g: &Game) -> Option<Cell> {
    let base = g.route.len() as f32;
    let cands = candidates(g);
    if cands.is_empty() {
        return None;
    }
    // Is there already a gem this round worth keeping? Then build maze with the rest.
    let ctx = Ctx::new(g);
    let have_keeper = g.placed.iter().any(|&i| {
        g.tower(i).is_some_and(|t| t.rank > typical_tier(g) || g.combine_steps(i) > 0 || (ctx.need_detect && g.stats(t).detect))
    });
    let tower_w = if have_keeper { 0.15 } else { 0.6 };
    let mut scored: Vec<(f32, Cell, &[Cell])> = cands
        .iter()
        .filter(|(c, r)| near_path(r, *c, 2))
        .map(|(c, r)| {
            let gain = r.len() as f32 - base;
            (gain + tower_w * keeper_view(r, *c, 4.0), *c, &**r)
        })
        .collect();
    if scored.is_empty() {
        return longest_spot(g);
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Look one gem ahead for the best few.
    let mut best = (f32::MIN, scored[0].1);
    for &(s, c, r) in scored.iter().take(8) {
        let follow = follow_up(g, c, r);
        let total = s + 0.5 * follow;
        if total > best.0 {
            best = (total, c);
        }
    }
    Some(best.1)
}

/// The best extra path length one more gem could add after placing at `c`.
fn follow_up(g: &Game, c: Cell, route: &[Cell]) -> f32 {
    let len = route.len();
    let ci = g.idx(c);
    let mut best = 0.0f32;
    let w = g.w();
    // Only cells near the new path matter; sample them.
    for i in 0..g.grid.len() {
        if i == ci || !matches!(g.grid[i], Occ::Empty) || g.is_waypoint(g.cell_of(i)) {
            continue;
        }
        let cell = g.cell_of(i);
        if (cell.0 - c.0).abs() > 4 || (cell.1 - c.1).abs() > 4 || !route.contains(&cell) {
            continue;
        }
        let blocked = |x: i32, y: i32| {
            let k = (y * w + x) as usize;
            k == ci || k == i || !matches!(g.grid[k], Occ::Empty)
        };
        if let Some(r) = crate::path::full_route(w, g.h(), &g.map.waypoints, &blocked) {
            best = best.max(r.len() as f32 - len as f32);
        }
    }
    best
}

// Mazer: a frozen copy of the Expert spot search from before its deeper search (22bee87), so Expert tuning
// never moves Mazer. Do not sync these with the Expert versions.
fn mazer_spot(g: &Game) -> Option<Cell> {
    let base = g.route.len() as f32;
    let cands = mazer_candidates(g);
    if cands.is_empty() {
        return None;
    }
    // Is there already a gem this round worth keeping? Then build maze with the rest.
    let ctx = Ctx::new(g);
    let have_keeper = g.placed.iter().any(|&i| {
        g.tower(i).is_some_and(|t| t.rank > typical_tier(g) || g.combine_steps(i) > 0 || (ctx.need_detect && g.stats(t).detect))
    });
    let tower_w = if have_keeper { 0.15 } else { 0.6 };
    let mut scored: Vec<(f32, Cell, &[Cell])> = cands
        .iter()
        .filter(|(c, r)| near_path(r, *c, 2))
        .map(|(c, r)| {
            let gain = r.len() as f32 - base;
            (gain + tower_w * mazer_coverage(r, *c, 4.0), *c, &**r)
        })
        .collect();
    if scored.is_empty() {
        return longest_spot(g);
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Look one gem ahead for the best few.
    let mut best = (f32::MIN, scored[0].1);
    for &(s, c, r) in scored.iter().take(8) {
        let follow = mazer_follow_up(g, c, r);
        let total = s + 0.5 * follow;
        if total > best.0 {
            best = (total, c);
        }
    }
    Some(best.1)
}

fn mazer_follow_up(g: &Game, c: Cell, route: &[Cell]) -> f32 {
    let len = route.len();
    let ci = g.idx(c);
    let mut best = 0.0f32;
    let w = g.w();
    // Only cells near the new path matter; sample them.
    for i in 0..g.grid.len() {
        if i == ci || !matches!(g.grid[i], Occ::Empty) || g.is_waypoint(g.cell_of(i)) {
            continue;
        }
        let cell = g.cell_of(i);
        if (cell.0 - c.0).abs() > 4 || (cell.1 - c.1).abs() > 4 || !route.contains(&cell) {
            continue;
        }
        let blocked = |x: i32, y: i32| {
            let k = (y * w + x) as usize;
            k == ci || k == i || !matches!(g.grid[k], Occ::Empty)
        };
        if let Some(r) = crate::path::full_route(w, g.h(), &g.map.waypoints, &blocked) {
            best = best.max(r.len() as f32 - len as f32);
        }
    }
    best
}

fn mazer_candidates(g: &Game) -> Vec<(Cell, Cow<'_, [Cell]>)> {
    let mut on_route = vec![false; g.grid.len()];
    let mut near = vec![false; g.grid.len()];
    for &p in &g.route {
        on_route[g.idx(p)] = true;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let q = (p.0 + dx, p.1 + dy);
                if g.in_bounds(q) {
                    near[g.idx(q)] = true;
                }
            }
        }
    }
    let mut out = Vec::new();
    for i in 0..g.grid.len() {
        let c = g.cell_of(i);
        if !near[i] || !matches!(g.grid[i], Occ::Empty) || g.is_waypoint(c) || g.phase != Phase::Build {
            continue;
        }
        if !on_route[i] {
            out.push((c, Cow::Borrowed(g.route.as_slice())));
        } else if let Some(r) = g.route_with(Some(i)) {
            out.push((c, Cow::Owned(r)));
        }
    }
    out
}

fn mazer_coverage(route: &[Cell], c: Cell, range: f32) -> f32 {
    let r2 = range * range;
    route
        .iter()
        .filter(|p| {
            let (dx, dy) = ((p.0 - c.0) as f32, (p.1 - c.1) as f32);
            dx * dx + dy * dy <= r2
        })
        .count() as f32
}

// ---------------------------------------------------------------------------------------------
// Keeping, combining, forging

fn proficient_choose(g: &mut Game) {
    if let Some((r, ings)) = g.available_recipes().into_iter().next() {
        // Put the special where the freshest ingredient was.
        let sel = ings.iter().copied().find(|&i| g.tower(i).is_some_and(|t| t.fresh)).unwrap_or(ings[0]);
        g.forge(r, sel);
        // A forge from older gems leaves the choice open: go on (a race rival acts once a round).
        if g.phase == Phase::Choose {
            proficient_choose(g);
        }
        return;
    }
    // Make sure something can see invisible enemies before they come.
    let need_detector = !has_detector(g) && g.wave >= 5;
    let pick = g.placed.iter().copied().max_by(|&a, &b| {
        let s = |i| {
            let st = g.stats(g.tower(i).unwrap());
            st.damage + 1e6 * g.combine_steps(i) as f32 + if need_detector && st.detect { 1e9 } else { 0.0 }
        };
        s(a).total_cmp(&s(b))
    });
    g.selected = pick;
    let combine = pick.is_some_and(|p| g.combine_steps(p) > 0);
    g.keep(combine);
}

/// Mazer: any ready recipe, else the new gem with the biggest damage number (combined if it can).
fn mazer_choose(g: &mut Game) {
    if let Some((r, ings)) = g.available_recipes().into_iter().next() {
        let sel = ings.iter().copied().find(|&i| g.tower(i).is_some_and(|t| t.fresh)).unwrap_or(ings[0]);
        let fresh_used = ings.iter().any(|&i| g.tower(i).is_some_and(|t| t.fresh));
        g.forge(r, sel);
        if !fresh_used && g.phase == Phase::Choose {
            mazer_choose(g);
        }
        return;
    }
    let pick = g.placed.iter().copied().max_by(|&a, &b| {
        let s = |i| {
            let t = g.tower(i).unwrap();
            let mut k = t.clone();
            k.rank += g.combine_steps(i);
            g.stats(&k).damage
        };
        s(a).total_cmp(&s(b))
    });
    g.selected = pick;
    let combine = pick.is_some_and(|p| g.combine_steps(p) > 0);
    g.keep(combine);
}

fn amateur_choose(g: &mut Game, seed: u64) {
    // Notices a ready recipe most of the time.
    if noise(g, seed, 1) < 0.7 // was 0.5
        && let Some((r, ings)) = g.available_recipes().into_iter().next()
    {
        let sel = ings.iter().copied().find(|&i| g.tower(i).is_some_and(|t| t.fresh)).unwrap_or(ings[0]);
        g.forge(r, sel);
        // A forge from older gems leaves the choice open: go on (a race rival acts once a round).
        if g.phase == Phase::Choose {
            amateur_choose(g, seed);
        }
        return;
    }
    // Only thinks about invisible enemies when they're next.
    let next_invisible = g.bal.waves.kinds[g.kind_for_wave(g.wave)].invisible;
    let need_detector = !has_detector(g) && next_invisible;
    let spots_combine = noise(g, seed, 2) < 0.8; // was 0.65
    let pick = g.placed.iter().copied().max_by(|&a, &b| {
        let s = |i| {
            let st = g.stats(g.tower(i).unwrap());
            let c = if spots_combine { 1e6 * g.combine_steps(i) as f32 } else { 0.0 };
            st.damage + c + if need_detector && st.detect { 1e9 } else { 0.0 }
        };
        s(a).total_cmp(&s(b))
    });
    g.selected = pick;
    let combine = spots_combine && pick.is_some_and(|p| g.combine_steps(p) > 0);
    g.keep(combine);
}

/// What the next few waves ask for.
struct Ctx {
    need_detect: bool,
    air_soon: bool,
    /// Anti-air damage already on the board, against what the flyers will bring.
    air_short: f32,
    /// A slow already covers this much road.
    slow_cover: Vec<f32>,
    late: bool,
}

impl Ctx {
    fn new(g: &Game) -> Ctx {
        let ahead: Vec<_> = (g.wave..g.wave + 4).map(|w| g.wave_info(w)).collect();
        let invisible_soon = (g.wave..g.wave + 3).any(|w| g.bal.waves.kinds[g.kind_for_wave(w)].invisible);
        let air = ahead.iter().find(|w| w.air);
        let air_dps: f32 = towers(g)
            .filter(|(_, t)| !t.fresh)
            .map(|(i, t)| {
                let s = g.stats(t);
                if s.ground_only { 0.0 } else { raw_dps(&s) * s.air_mult.max(1.0) * air_coverage(g, g.cell_of(i), s.range) }
            })
            .sum();
        // Rough need: total flyer HP over the time they spend crossing.
        let air_need = air.map_or(0.0, |w| w.hp * w.count as f32 * 0.04);
        let mut slow_cover = vec![0.0; g.grid.len()];
        for (i, t) in towers(g).filter(|(_, t)| !t.fresh) {
            let s = g.stats(t);
            if s.slow > 0.0 {
                let c = g.cell_of(i);
                for (k, v) in slow_cover.iter_mut().enumerate() {
                    let o = g.cell_of(k);
                    if ((o.0 - c.0).pow(2) + (o.1 - c.1).pow(2)) as f32 <= s.range * s.range {
                        *v += s.slow;
                    }
                }
            }
        }
        Ctx {
            need_detect: invisible_soon && !has_detector(g),
            air_soon: air.is_some(),
            air_short: if air_need > 0.0 { (1.0 - air_dps / air_need).clamp(0.0, 1.0) } else { 0.0 },
            slow_cover,
            late: g.wave >= 14,
        }
    }
}

/// Evaluate the three choices on this bot's board, at the cell it plans to use.
fn draft_choice(g: &Game, skill: Skill, seed: u64, c: Cell, offers: &[(usize, usize); 3]) -> usize {
    let links = g.draft_links(offers);
    let ctx = Ctx::new(g);
    let score = |k: usize| {
        let (gem, tier) = offers[k];
        let mut t = Tower::new(Kind::Gem(gem), tier, true);
        let pair = g.placed.iter().any(|&i| g.tower(i).is_some_and(|o| o.kind == t.kind && o.rank == tier));
        if pair && tier < g.bal.max_tier() {
            t.rank += 1;
        }
        let stats = g.stats(&t);
        let bonus = match links[k] {
            Some((_, 1)) => 1e7,
            Some((_, 2)) => 30.0,
            _ => 0.0,
        };
        match skill {
            Skill::Amateur => stats.damage * (0.6 + noise(g, seed, k as u64 + 91)),
            Skill::Mazer => stats.damage + if bonus > 1e6 { bonus } else { 0.0 },
            Skill::Proficient => raw_dps(&stats) + bonus + if stats.detect && ctx.need_detect { 1e8 } else { 0.0 },
            Skill::Expert => value_of(g, &t, g.idx(c), &g.route, &ctx) + bonus,
        }
    };
    let scores = [score(0), score(1), score(2)];
    (0..3).max_by(|&a, &b| scores[a].total_cmp(&scores[b])).unwrap()
}

/// How much a tower (existing or hypothetical) at cell `i` adds to the defense.
fn value_of(g: &Game, t: &Tower, i: usize, route: &[Cell], ctx: &Ctx) -> f32 {
    let s = g.stats(t);
    let c = g.cell_of(i);
    let ground = raw_dps(&s) * coverage(route, c, s.range).max(1.0);
    let mut v = ground;
    if !s.ground_only {
        let air = raw_dps(&s) * s.air_mult.max(1.0) * air_coverage(g, c, s.range);
        v += air * if ctx.air_soon { 0.5 + 2.0 * ctx.air_short } else { 0.25 };
    }
    // A slow helps every tower that covers the same road, unless one is already there.
    if s.slow > 0.0 {
        let already = ctx.slow_cover.get(i).copied().unwrap_or(0.0);
        let nearby: f32 = towers(g).filter(|(j, o)| *j != i && !o.fresh).map(|(j, o)| {
            let d = ((g.cell_of(j).0 - c.0).pow(2) + (g.cell_of(j).1 - c.1).pow(2)) as f32;
            if d <= s.range * s.range { raw_dps(&g.stats(o)) } else { 0.0 }
        }).sum();
        v += nearby * s.slow * coverage(route, c, s.range).max(1.0) * if already > 0.2 { 0.15 } else { 0.6 };
    }
    if s.aura > 0.0 {
        let boosted: f32 = towers(g)
            .filter(|(j, o)| *j != i && !o.fresh && g.center(*j).distance(g.center(i)) <= 2.5)
            .map(|(j, o)| raw_dps(&g.stats(o)) * coverage(route, g.cell_of(j), g.stats(o).range).max(1.0))
            .sum();
        v += boosted * s.aura;
    }
    if s.shred > 0.0 {
        v *= 1.0 + s.shred * 0.04;
    }
    if s.bounty > 0.0 && !ctx.late {
        v *= 1.25;
    }
    if s.detect && ctx.need_detect {
        v += 1e9;
    }
    v
}

fn tower_value(g: &Game, i: usize, route: &[Cell], ctx: &Ctx) -> f32 {
    g.tower(i).map_or(0.0, |t| value_of(g, t, i, route, ctx))
}

/// Bonus for keeping an ingredient that brings a recipe within one gem.
fn recipe_progress(g: &Game, ing: Ing, i: usize, route: &[Cell], ctx: &Ctx) -> f32 {
    let owned: Vec<Ing> = towers(g).filter(|(_, t)| !t.fresh).map(|(_, t)| g.ing_of(t)).collect();
    let mut best = 0.0f32;
    for (r, recipe) in g.bal.recipes.iter().enumerate() {
        if !recipe.contains(&ing) {
            continue;
        }
        let mut pool = owned.clone();
        pool.push(ing);
        let missing = recipe
            .iter()
            .filter(|need| match pool.iter().position(|o| o == *need) {
                Some(k) => {
                    pool.swap_remove(k);
                    false
                }
                None => true,
            })
            .count();
        if missing <= 1 {
            let special = Tower::new(Kind::Special(r), 0, false);
            let worth = value_of(g, &special, i, route, ctx);
            best = best.max(worth * if missing == 0 { 0.9 } else { 0.3 });
        }
    }
    best
}

fn expert_choose(g: &mut Game) {
    let ctx = Ctx::new(g);
    let route = g.route.clone();
    // Forge the most valuable recipe available, if it beats what it uses up.
    let mut best_forge: Option<(f32, usize, usize)> = None;
    for (r, ings) in g.available_recipes() {
        let sel = ings.iter().copied().max_by(|&a, &b| {
            let s = |i| coverage(&route, g.cell_of(i), 4.5);
            s(a).total_cmp(&s(b))
        }).unwrap_or(ings[0]);
        let special = Tower::new(Kind::Special(r), 0, false);
        let gain = value_of(g, &special, sel, &route, &ctx);
        let lost: f32 = ings.iter().filter(|&&i| g.tower(i).is_some_and(|t| !t.fresh)).map(|&i| tower_value(g, i, &route, &ctx)).sum();
        let net = gain - lost;
        if net > 0.0 && best_forge.is_none_or(|b| net > b.0) {
            best_forge = Some((net, r, sel));
        }
    }

    // The best keep (with combine when there is one).
    let mut best_keep: Option<(f32, usize, bool)> = None;
    for &i in &g.placed {
        let Some(t) = g.tower(i) else { continue };
        let steps = g.combine_steps(i);
        let mut kept = t.clone();
        kept.rank += steps;
        kept.fresh = false;
        let ing = g.ing_of(&kept);
        let v = value_of(g, &kept, i, &route, &ctx) + recipe_progress(g, ing, i, &route, &ctx);
        if best_keep.is_none_or(|b| v > b.0) {
            best_keep = Some((v, i, steps > 0));
        }
    }

    match (best_forge, best_keep) {
        (Some((net, r, sel)), keep) if keep.is_none_or(|k| net >= k.0 * 0.8) => {
            let fresh_used = g.tower(sel).is_some_and(|t| t.fresh) || g.available_recipes().iter().any(|(rr, ings)| *rr == r && ings.iter().any(|&i| g.tower(i).is_some_and(|t| t.fresh)));
            g.forge(r, sel);
            if !fresh_used && g.phase == Phase::Choose {
                // Forged from kept towers only: still need to keep a gem this round.
                expert_choose(g);
            }
        }
        (_, Some((_, i, combine))) => {
            g.selected = Some(i);
            g.keep(combine);
        }
        _ => {
            // Nothing placed (shouldn't happen): fall back.
            proficient_choose(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Balance, MapDef};

    /// Plays a few waves; returns where it ended up. The maze must never be walled shut.
    fn play(skill: Skill, seed: u64) -> (u32, i32, u32, usize) {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::with_options(bal, map, 0, 20, Vec::new(), Some(seed));
        let mut idle = 0;
        while g.wave < 6 && g.phase != Phase::GameOver {
            g.events.clear();
            if act_as(&mut g, skill, seed) {
                idle = 0;
            } else {
                idle += 1;
                assert!(idle < 10_000, "{skill:?} stuck in {:?}", g.phase);
                g.step();
            }
            assert!(!g.route.is_empty(), "{skill:?} blocked the path");
        }
        (g.wave, g.lives, g.gold, g.route.len())
    }

    #[test]
    fn bots_never_block_and_replay_the_same() {
        for skill in [Skill::Amateur, Skill::Proficient, Skill::Expert, Skill::Mazer] {
            assert_eq!(play(skill, 3), play(skill, 3), "{skill:?} is not deterministic");
        }
    }
}
