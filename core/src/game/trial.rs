//! Maze Trials: a small board and a handful of rocks. The longest path wins a medal. The boards
//! come from a seed, and the medals from a maze that a search has found for the same board.
use super::*;
use crate::path::astar;
use crate::trophy::Medal;
use serde::{Deserialize, Serialize};

/// SplitMix64. Whole numbers only, so every machine gets the same boards and medals.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) % n.max(1) as u64) as usize
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub seed: u64,
    pub map: MapDef,
    /// How many rocks there are to place.
    pub rocks: usize,
}

/// The trials that are always there, by seed, from few rocks to many.
pub const SET: [(u64, &str); 12] = [
    (22, "First Bends"), (16, "Two Ponds"), (21, "Reed Beds"), (14, "Cinder Gap"),
    (1, "Snowed In"), (9, "Crystal Hall"), (19, "Dry Wash"), (13, "Long Meadow"),
    (20, "Ice Works"), (2, "Red Maze"), (8, "Drowned Path"), (18, "Leaf Labyrinth"),
];

/// The first day of the daily trials' own seeds, out of the way of the fixed ones.
const DAILY: u64 = 1_000_000;

impl Trial {
    /// Makes the board of a seed. The same seed is the same board, everywhere and always.
    pub fn new(seed: u64) -> Trial {
        let mut d = Dice(seed.wrapping_mul(0xA24B_AED4_963E_E407));
        loop {
            if let Some(t) = Trial::attempt(seed, &mut d) {
                return t;
            }
        }
    }

    /// The trial of a day (days since 1970).
    pub fn daily(day: u64) -> Trial {
        Trial::new(DAILY + day)
    }

    fn attempt(seed: u64, d: &mut Dice) -> Option<Trial> {
        let (w, h) = ([15, 17, 19][d.roll(3)], [15, 15, 17][d.roll(3)]);
        let theme = ["meadow", "autumn", "ash", "marsh", "snow", "desert", "cavern"][d.roll(7)];
        let water = matches!(theme, "meadow" | "marsh" | "snow" | "cavern") && d.roll(2) == 0;
        let mut walls: Vec<[i32; 4]> = Vec::new();
        for _ in 0..3 + d.roll(4) {
            let (ww, hh) = [(2, 2), (3, 2), (2, 3), (1, 4), (4, 1), (3, 3)][d.roll(6)];
            walls.push([1 + d.roll((w - ww - 1) as usize) as i32, 1 + d.roll((h - hh - 1) as usize) as i32, ww, hh]);
        }
        let walled = |c: Cell| walls.iter().any(|r| c.0 >= r[0] && c.1 >= r[1] && c.0 < r[0] + r[2] && c.1 < r[1] + r[3]);
        // Start and exit on opposite sides, checkpoints in between, all well apart.
        let mut points: Vec<Cell> = vec![(0, 1 + d.roll(h as usize - 2) as i32), (w - 1, 1 + d.roll(h as usize - 2) as i32)];
        for _ in 0..1 + d.roll(3) {
            let c = (2 + d.roll(w as usize - 4) as i32, 1 + d.roll(h as usize - 2) as i32);
            if points.iter().any(|p| (p.0 - c.0).abs().max((p.1 - c.1).abs()) < 5) {
                return None;
            }
            points.insert(points.len() - 1, c);
        }
        if points.iter().any(|&p| walled(p)) {
            return None;
        }
        let map = MapDef {
            name: format!("Trial {seed}"), desc: String::new(), theme: theme.into(), w, h, waypoints: points, walls,
            wall_style: if water { "water" } else { "rock" }.into(), custom: false,
        };
        let t = Trial { seed, map, rocks: 12 + d.roll(4) * 3 };
        t.length(&[]).is_some().then_some(t)
    }

    fn blocked(&self) -> Vec<bool> {
        let (w, h) = (self.map.w, self.map.h);
        let mut v = vec![false; (w * h) as usize];
        for r in &self.map.walls {
            for y in r[1]..(r[1] + r[3]).min(h) {
                for x in r[0]..(r[0] + r[2]).min(w) {
                    v[(y * w + x) as usize] = true;
                }
            }
        }
        v
    }

    /// Whether a rock may stand on cell `i`.
    pub fn free(&self, i: usize) -> bool {
        let w = self.map.w as usize;
        i < w * self.map.h as usize && !self.blocked()[i] && !self.map.waypoints.contains(&((i % w) as i32, (i / w) as i32))
    }

    /// How far the enemies walk with these rocks, in tenths of a cell. None if they can't.
    pub fn length(&self, rocks: &[usize]) -> Option<u32> {
        let mut v = self.blocked();
        for &i in rocks {
            *v.get_mut(i)? = true;
        }
        self.walk(&v)
    }

    fn walk(&self, blocked: &[bool]) -> Option<u32> {
        let (w, h) = (self.map.w, self.map.h);
        let at = |x: i32, y: i32| blocked[(y * w + x) as usize];
        let mut steps = (0u32, 0u32);
        for p in self.map.waypoints.windows(2) {
            for s in astar(w, h, p[0], p[1], &at)?.windows(2) {
                if s[0].0 != s[1].0 && s[0].1 != s[1].1 { steps.1 += 1 } else { steps.0 += 1 }
            }
        }
        // (Counted in whole steps, so that no rounding differs between machines.)
        Some(steps.0 * 10 + (steps.1 * 14_142 + 500) / 1000)
    }

    /// A very good maze, by moving one rock at a time: worse mazes are accepted while the search
    /// is young. Always the same for the same trial. Takes about half a second.
    pub fn solve(&self) -> (u32, Vec<usize>) {
        std::thread::scope(|s| {
            let jobs: Vec<_> = (0..4).map(|k| s.spawn(move || self.search(k, 40_000))).collect();
            // (The first of the best, however the threads finish.)
            jobs.into_iter().map(|j| j.join().unwrap()).reduce(|a, b| if b.0 > a.0 { b } else { a }).unwrap()
        })
    }

    fn search(&self, round: u64, n: usize) -> (u32, Vec<usize>) {
        let mut d = Dice(self.seed ^ 0x5EED ^ round << 40);
        let w = self.map.w;
        let mut v = self.blocked();
        let mut rocks: Vec<usize> = Vec::new();
        let mut now = self.length(&[]).unwrap_or(0);
        let mut best = (now, Vec::new());
        for k in 0..n {
            // How much shorter a step may leave the path, falling to nothing.
            let slack = (24 * (n - k) / n) as u32;
            let from = (rocks.len() == self.rocks || (!rocks.is_empty() && d.roll(6) == 0)).then(|| d.roll(rocks.len()));
            // Mostly near another rock.
            let to = if !rocks.is_empty() && d.roll(3) > 0 {
                let r = rocks[d.roll(rocks.len())] as i32;
                let (x, y) = (r % w + d.roll(5) as i32 - 2, r / w + d.roll(5) as i32 - 2);
                if x < 0 || y < 0 || x >= w || y >= self.map.h { continue; }
                (y * w + x) as usize
            } else {
                d.roll(v.len())
            };
            if v[to] || self.map.waypoints.contains(&(to as i32 % w, to as i32 / w)) {
                continue;
            }
            let old = from.map(|f| rocks[f]);
            if let Some(o) = old { v[o] = false; }
            v[to] = true;
            match self.walk(&v) {
                Some(len) if len + slack >= now => {
                    now = len;
                    match from { Some(f) => rocks[f] = to, None => rocks.push(to) }
                    if len > best.0 { best = (len, rocks.clone()); }
                }
                _ => {
                    v[to] = false;
                    if let Some(o) = old { v[o] = true; }
                }
            }
        }
        best
    }

    /// The board to play on.
    pub fn build(&self, bal: &Balance) -> Game {
        let mut g = Game::with_options(bal.clone(), self.map.clone(), 0, bal.wave_count(), vec![], Some(self.seed));
        g.trial = Some(self.clone());
        g
    }
}

/// The best maze built in a trial.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub length: u32,
    pub rocks: Vec<usize>,
    /// The search's length, once it was known, and the path without rocks.
    pub goal: u32,
    pub bare: u32,
}

impl Best {
    pub fn medal(&self) -> Option<Medal> {
        if self.goal == 0 { None } else { medal(self.length, self.bare, self.goal) }
    }
}

impl Game {
    /// Trials: the path's length in tenths of a cell.
    pub fn trial_length(&self) -> u32 {
        let (mut a, mut b) = (0u32, 0u32);
        for s in self.route.windows(2) {
            match (s[0].0 != s[1].0, s[0].1 != s[1].1) {
                (true, true) => b += 1,
                (false, false) => {}
                _ => a += 1,
            }
        }
        a * 10 + (b * 14_142 + 500) / 1000
    }

    pub fn trial_rocks(&self) -> Vec<usize> {
        (0..self.grid.len()).filter(|&i| self.is_rock(i)).collect()
    }

    /// Trials: puts a rock on a cell or takes it off. False if that isn't possible.
    pub fn trial_set(&mut self, i: usize, on: bool) -> bool {
        let Some(t) = &self.trial else { return false };
        let most = t.rocks;
        if i >= self.grid.len() || self.is_rock(i) == on {
            return false;
        }
        if on {
            if self.trial_rocks().len() >= most {
                self.flash("No rocks left. Take one back first.");
                return false;
            }
            if let Err(e) = self.can_place(self.cell_of(i)) {
                self.flash(e);
                return false;
            }
        }
        self.grid[i] = if on { Occ::Rock } else { Occ::Empty };
        self.board_changed();
        self.events.push(Event::RockRemoved { pos: self.center(i) });
        true
    }

    /// Trials: all rocks at once (a kept maze). Cells that don't work out are left empty.
    pub fn trial_fill(&mut self, rocks: &[usize]) {
        for i in self.trial_rocks() {
            self.grid[i] = Occ::Empty;
        }
        self.board_changed();
        for &i in rocks {
            self.trial_set(i, true);
        }
        self.events.clear();
    }

    /// Trials: a ring around every rock, for a new medal.
    pub fn trial_cheer(&mut self, m: Medal) {
        let color = match m {
            Medal::Bronze => Color::new(0.9, 0.55, 0.3, 1.0),
            Medal::Silver => Color::new(0.8, 0.88, 1.0, 1.0),
            Medal::Gold => Color::new(1.0, 0.8, 0.3, 1.0),
        };
        for i in self.trial_rocks() {
            self.ring(i, 1.6, color, 0.9);
        }
    }
}

/// The lengths that earn bronze, silver and gold, from the path without rocks and the search's.
pub fn targets(bare: u32, best: u32) -> [u32; 3] {
    let more = best.saturating_sub(bare);
    [45, 70, 88].map(|p| bare + more * p / 100)
}

pub fn medal(length: u32, bare: u32, best: u32) -> Option<Medal> {
    let t = targets(bare, best);
    [(2, Medal::Gold), (1, Medal::Silver), (0, Medal::Bronze)].into_iter().find(|&(k, _)| length >= t[k] && length > bare).map(|m| m.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_and_medals_are_the_same_every_time() {
        let bal = Balance::load().0;
        assert_eq!(Trial::daily(20_000), Trial::daily(20_000));
        assert_ne!(Trial::daily(20_000).map.walls, Trial::daily(20_001).map.walls);
        // If these change, everyone's medals change with them.
        assert_eq!(Trial::new(SET[0].0).length(&[]), Some(268));
        std::thread::scope(|s| {
            for &(seed, name) in &SET {
                let bal = &bal;
                s.spawn(move || {
                    let t = Trial::new(seed);
                    let bare = t.length(&[]).unwrap();
                    let (goal, rocks) = t.solve();
                    println!("{name}: {} rocks, {bare} to {goal}", t.rocks);
                    assert!(goal > bare * 2, "{name} has little to build");
                    assert!(rocks.len() <= t.rocks && rocks.iter().all(|&i| t.free(i)));
                    // The game plays it by the same rules.
                    let mut g = t.build(bal);
                    assert!(g.exhibition());
                    assert_eq!(g.trial_length(), bare);
                    g.trial_fill(&rocks);
                    assert_eq!(g.trial_rocks().len(), rocks.len());
                    assert_eq!(g.trial_length(), goal);
                    assert_eq!(medal(goal, bare, goal), Some(Medal::Gold));
                    assert_eq!(medal(bare, bare, goal), None);
                });
            }
        });
    }

    #[test]
    fn rocks_are_counted_and_never_close_the_path() {
        let t = Trial::new(SET[3].0);
        let mut g = t.build(&Balance::load().0);
        let mut placed = 0;
        for i in 0..g.grid.len() {
            placed += g.trial_set(i, true) as usize;
        }
        assert_eq!((placed, g.trial_rocks().len()), (t.rocks, t.rocks));
        assert_eq!(t.length(&g.trial_rocks()), Some(g.trial_length()));
        let one = g.trial_rocks()[0];
        assert!(g.trial_set(one, false) && !g.trial_set(one, false) && g.trial_set(one, true));
        // A wall from edge to edge is refused at its last gap.
        let mut g = Trial { rocks: 99, ..t }.build(&Balance::load().0);
        let x = g.map.w / 2;
        for y in 0..g.map.h { g.trial_set(g.idx((x, y)), true); }
        assert!(g.route_with(None).is_some());
    }

    /// Any seed gives a board that can be played.
    #[test]
    fn a_year_of_daily_trials() {
        for day in 20_800..21_200 {
            let t = Trial::daily(day);
            assert!(t.length(&[]).unwrap() >= 140 && t.map.waypoints.len() >= 3, "day {day}");
        }
    }
}
