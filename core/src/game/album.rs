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

impl Game {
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
