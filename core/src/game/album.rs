//! How the maze grew, for the time-lapse on the results screen: what changed on the board from
//! one round to the next.
use super::*;
use serde::{Deserialize, Serialize};

/// What stands on a cell, in a byte.
const NOTHING: u8 = 0;
const ROCK: u8 = 1;
const GEM: u8 = 10;
const SPECIAL: u8 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Nothing,
    Rock,
    Tower(Kind),
}

fn pack(o: &Occ) -> u8 {
    match o {
        Occ::Empty | Occ::Wall => NOTHING,
        Occ::Rock => ROCK,
        Occ::Tower(Tower { kind: Kind::Gem(g), .. }) => GEM + (*g).min(80) as u8,
        Occ::Tower(Tower { kind: Kind::Special(s), .. }) => SPECIAL + (*s).min(150) as u8,
    }
}

fn unpack(b: u8, bal: &Balance) -> Thing {
    match b {
        NOTHING => Thing::Nothing,
        ROCK => Thing::Rock,
        s if s >= SPECIAL && ((s - SPECIAL) as usize) < bal.specials.len() => Thing::Tower(Kind::Special((s - SPECIAL) as usize)),
        g if (GEM..SPECIAL).contains(&g) && ((g - GEM) as usize) < bal.gems.len() => Thing::Tower(Kind::Gem((g - GEM) as usize)),
        _ => Thing::Rock,
    }
}

/// The board at the end of one round: the wave it was for, and the cells that changed.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Page {
    wave: u32,
    cells: Vec<(u16, u8)>,
}

/// The whole board at one moment of the time-lapse.
pub struct Scene {
    /// 0-based, like [`Game::wave`].
    pub wave: u32,
    pub board: Vec<Thing>,
    pub route: Vec<Cell>,
}

/// The longest maze ever built on a map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Maze {
    pub w: i32,
    pub h: i32,
    cells: Vec<(u16, u8)>,
    /// The path's length in cells, and what it is with nothing built.
    pub path: u32,
    pub bare: u32,
    /// The waves cleared when it stood, the difficulty's name and the day.
    pub waves: u32,
    pub diff: String,
    pub date: String,
}

impl Maze {
    /// How many times as long as the bare path.
    pub fn times(&self) -> f32 {
        self.path as f32 / self.bare.max(1) as f32
    }

    /// The cells something stands on, for a plan.
    pub fn plan(&self) -> Vec<usize> {
        self.cells.iter().map(|c| c.0 as usize).collect()
    }

    /// The board and the way through it. None if the map isn't what it was any more.
    pub fn scene(&self, map: &MapDef, bal: &Balance) -> Option<Scene> {
        if (map.w, map.h) != (self.w, self.h) {
            return None;
        }
        let g = Game::new(bal.clone(), map.clone(), 0);
        let mut board = vec![Thing::Nothing; g.grid.len()];
        for &(i, b) in &self.cells {
            let i = i as usize;
            if !matches!(g.grid.get(i), Some(Occ::Empty)) {
                return None;
            }
            board[i] = unpack(b, bal);
        }
        let route = g.plan_route(&|i| board[i] != Thing::Nothing)?;
        Some(Scene { wave: self.waves, board, route })
    }
}

impl Game {
    /// The maze as it stands.
    pub fn maze(&self, date: &str) -> Maze {
        Maze {
            w: self.map.w,
            h: self.map.h,
            cells: self.grid.iter().map(pack).enumerate().filter(|c| c.1 != NOTHING).map(|(i, b)| (i as u16, b)).collect(),
            path: self.route.len() as u32,
            bare: self.bare_route_len() as u32,
            waves: self.waves_cleared(),
            diff: self.bal.difficulties[self.diff].name.clone(),
            date: date.into(),
        }
    }

    /// Remembers the board as it is now.
    pub(super) fn keep_page(&mut self) {
        if self.puzzle.is_some() || self.grid.len() > u16::MAX as usize {
            return;
        }
        let mut was = vec![NOTHING; self.grid.len()];
        for &(i, b) in self.album.iter().flat_map(|p| &p.cells) {
            if let Some(c) = was.get_mut(i as usize) {
                *c = b;
            }
        }
        let cells = self.grid.iter().map(pack).enumerate().filter(|&(i, b)| was[i] != b).map(|(i, b)| (i as u16, b)).collect();
        self.album.push(Page { wave: self.wave, cells });
    }

    /// The board after every round so far, with the way through it.
    pub fn timelapse(&self) -> Vec<Scene> {
        let (w, h) = (self.map.w, self.map.h);
        let mut now = vec![NOTHING; self.grid.len()];
        let mut route = Vec::new();
        self.album.iter().map(|p| {
            for &(i, b) in &p.cells {
                if let Some(c) = now.get_mut(i as usize) {
                    *c = b;
                }
            }
            let blocked = |x: i32, y: i32| {
                let i = (y * w + x) as usize;
                now[i] != NOTHING || matches!(self.grid[i], Occ::Wall)
            };
            route = full_route(w, h, &self.map.waypoints, &blocked).unwrap_or(std::mem::take(&mut route));
            Scene { wave: p.wave, board: now.iter().map(|&b| unpack(b, &self.bal)).collect(), route: route.clone() }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_maze_is_kept_and_can_be_drawn_again() {
        let bal = Balance::load().0;
        let map = MapDef::load_all().0[0].clone();
        let mut g = Game::with_options(bal.clone(), map.clone(), 0, 10, vec![], Some(3));
        while g.wave < 5 {
            if !crate::bot::act(&mut g) { g.step(); }
            g.events.clear();
        }
        let mut save = crate::save::Save::default();
        assert!(save.note_maze(&g, "2026-12-27"));
        assert!(!save.note_maze(&g, "2026-12-28"), "only a longer one replaces it");
        let m = save.mazes[&map.name].clone();
        assert_eq!((m.path as usize, m.date.as_str(), m.waves), (g.route.len(), "2026-12-27", 5));
        assert!(m.times() > 1.0);
        let s = m.scene(&map, &bal).unwrap();
        assert_eq!(s.route, g.route);
        assert_eq!(s.board.iter().filter(|t| **t != Thing::Nothing).count(), m.plan().len());
        // A map changed in the editor makes the old maze void.
        let mut other = map.clone();
        other.walls.push([0, 0, map.w - 1, map.h - 1]);
        other.w += 1;
        assert!(m.scene(&other, &bal).is_none());
    }

    /// The last picture is the board as it stood, also when the run was saved on the way.
    #[test]
    fn the_album_ends_on_the_board() {
        let bal = Balance::load().0;
        let mut g = Game::with_options(bal.clone(), MapDef::load_all().0[1].clone(), 0, 10, vec![], Some(3));
        let mut resumed = false;
        while g.wave < 6 && g.phase != Phase::GameOver {
            if !crate::bot::act(&mut g) { g.step(); }
            g.events.clear();
            if g.wave == 3 && !resumed {
                resumed = true;
                g = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
                g.rebind(bal.clone()).unwrap();
            }
        }
        while g.phase != Phase::Wave { crate::bot::act(&mut g); }
        let all = g.timelapse();
        assert_eq!(all.len(), 7);
        let last = all.last().unwrap();
        assert_eq!((last.wave, &last.route), (6, &g.route));
        for (i, o) in g.grid.iter().enumerate() {
            let want = match o { Occ::Rock => Thing::Rock, Occ::Tower(t) => Thing::Tower(t.kind), _ => Thing::Nothing };
            assert_eq!(last.board[i], want, "cell {i}");
        }
        assert!(all.windows(2).all(|p| p[0].wave < p[1].wave));
        assert!(all[0].route.len() < last.route.len());
    }
}
