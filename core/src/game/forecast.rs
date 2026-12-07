//! Wave forecasts: play an upcoming wave against the board as it stands, on a throwaway copy
//! of the game, to tell the player whether their defense holds and, if not, what's missing.
//!
//! The copy starts from the current board with this round's fresh gems as rocks (they will be
//! walls either way), except the one being kept if the caller names it, with full cooldowns
//! and no enemies left over. Nothing is written back.

use super::{Game, Occ, Phase};

/// What's mainly letting a wave through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gap {
    /// Invisible enemies: with everything revealed, far fewer would get through.
    /// `seen` = share of their route (0–1) that a detector watches.
    Detection { seen: f32 },
    /// Flyers: few towers can reach their flight line. `reach` = share of the flight line
    /// (0–1) within range of at least one tower that can hit flyers.
    AirReach { reach: f32 },
    /// Flyers get through although the flight line is covered: more anti-air damage needed.
    AirDamage,
    /// Plain damage (or the wave's trait beats it, e.g. armor or splits).
    Damage,
}

#[derive(Clone, Debug)]
pub struct Forecast {
    /// 0-based wave index.
    pub wave: u32,
    /// Lives the wave would cost.
    pub lives: i32,
    /// Enemies (counting splits and summons) that would get through.
    pub escaped: u32,
    pub gap: Option<Gap>,
}

impl Forecast {
    pub fn safe(&self) -> bool {
        self.lives <= 0
    }
}

/// The longest a forecast wave may run (seconds of game time) before it's called off.
const MAX_SECONDS: f32 = 600.0;

impl Game {
    /// A copy to forecast from: board as it stands, this round's fresh gems turned to rock.
    /// A copy of the simulation state (no effects, events or message).
    pub fn sim_copy(&self) -> Game {
        Game {
            bal: self.bal.clone(),
            map: self.map.clone(),
            diff: self.diff,
            endless: self.endless,
            length: self.length,
            phase: self.phase,
            grid: self.grid.clone(),
            route: self.route.clone(),
            creeps: self.creeps.clone(),
            projectiles: self.projectiles.clone(),
            fx: Vec::new(),
            lives: self.lives,
            gold: self.gold,
            luck: self.luck,
            wave: self.wave,
            placed: self.placed.clone(),
            selected: self.selected,
            total_kills: self.total_kills,
            message: None,
            rev: self.rev,
            events: Vec::new(),
            patches: self.patches.clone(),
            mutators: self.mutators.clone(),
            roll_state: self.roll_state,
            sim_state: self.sim_state,
            spawn_left: self.spawn_left,
            spawn_t: self.spawn_t,
            next_id: self.next_id,
            no_room: self.no_room,
            stats: self.stats,
            contest: self.contest,
            hold: false,
            powers_used: self.powers_used.clone(),
            light: self.light,
            hook_t: self.hook_t,
        }
    }

    fn forecast_base(&self, keep: Option<usize>) -> Option<Game> {
        let mut g = self.sim_copy();
        for &i in &g.placed.clone() {
            match &mut g.grid[i] {
                Occ::Tower(t) if Some(i) == keep => t.fresh = false,
                Occ::Tower(_) => g.grid[i] = Occ::Rock,
                _ => {}
            }
        }
        g.placed.clear();
        g.selected = None;
        g.route = g.route_with(None)?;
        g.creeps.clear();
        g.projectiles.clear();
        g.patches.clear();
        Some(g)
    }

    /// Plays wave `w` (0-based) on a copy of `base`. `reveal` shows invisible enemies to every
    /// tower. Returns (lives lost, enemies through).
    fn forecast_run(base: &Game, w: u32, reveal: bool) -> (i32, u32) {
        let mut g = base.sim_copy();
        g.wave = w;
        g.endless = true; // no victory screen halfway
        g.lives = 1_000_000;
        g.phase = Phase::Build;
        for o in &mut g.grid {
            if let Occ::Tower(t) = o {
                t.cooldown = 0.0;
            }
        }
        g.start_wave();
        let lives0 = g.lives;
        let mut escaped = 0u32;
        let steps = (MAX_SECONDS / super::STEP) as u32;
        for _ in 0..steps {
            if reveal {
                for c in &mut g.creeps {
                    c.invisible = false;
                }
            }
            let before = g.lives;
            g.step();
            g.events.clear();
            g.fx.clear();
            if g.lives < before {
                escaped += 1; // at least one; lives per enemy vary (bosses)
            }
            if g.wave != w || g.phase != Phase::Wave {
                break;
            }
        }
        // Whatever is still alive when the clock runs out counts as through.
        let left: i32 = g.creeps.iter().filter(|c| c.hp > 0.0).map(|c| c.lives).sum();
        let lost = lives0 - g.lives + left;
        escaped += g.creeps.iter().filter(|c| c.hp > 0.0).count() as u32;
        (lost, escaped)
    }

    /// Forecasts for waves `from..from + n` (0-based), stopping at the end of the run unless
    /// it's endless. `keep`: a fresh gem of this round to count as kept (the rest are rocks).
    pub fn forecast(&self, from: u32, n: u32, keep: Option<usize>) -> Vec<Forecast> {
        let Some(base) = self.forecast_base(keep) else { return Vec::new() };
        let end = if self.endless { from + n } else { (from + n).min(self.length) };
        (from..end).map(|w| base.forecast_wave(w)).collect()
    }

    fn forecast_wave(&self, w: u32) -> Forecast {
        let (lives, escaped) = Game::forecast_run(self, w, false);
        let kind = &self.bal.waves.kinds[self.kind_for_wave(w)];
        let gap = if lives <= 0 {
            None
        } else if kind.invisible && Game::forecast_run(self, w, true).0 * 2 <= lives {
            Some(Gap::Detection { seen: self.detect_cover(kind.air) })
        } else if self.wave_info(w).air {
            let reach = self.air_reach();
            Some(if reach < 0.6 { Gap::AirReach { reach } } else { Gap::AirDamage })
        } else {
            Some(Gap::Damage)
        };
        Forecast { wave: w, lives, escaped, gap }
    }

    /// Points along the flyers' straight line from checkpoint to checkpoint.
    pub fn flight_line(&self) -> Vec<glam::Vec2> {
        let wp: Vec<glam::Vec2> = self.map.waypoints.iter().map(|&c| self.center(self.idx(c))).collect();
        let mut pts = Vec::new();
        for s in wp.windows(2) {
            let n = (s[0].distance(s[1]) * 4.0).ceil().max(1.0) as usize;
            for k in 0..n {
                pts.push(s[0].lerp(s[1], k as f32 / n as f32));
            }
        }
        if let Some(&last) = wp.last() {
            pts.push(last);
        }
        pts
    }

    /// Share of the flight line within range of a tower that can hit flyers.
    pub fn air_reach(&self) -> f32 {
        let towers: Vec<(glam::Vec2, f32)> = self
            .grid
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                Occ::Tower(t) if !t.fresh && !self.stats(t).ground_only => Some((self.center(i), self.stats(t).range)),
                _ => None,
            })
            .collect();
        share(&self.flight_line(), &towers)
    }

    /// Share of the route (flight line for flyers) a detector watches.
    pub fn detect_cover(&self, air: bool) -> f32 {
        let dets: Vec<(glam::Vec2, f32)> = self
            .grid
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                Occ::Tower(t) if !t.fresh && self.stats(t).detect => Some((self.center(i), self.stats(t).range)),
                _ => None,
            })
            .collect();
        let pts = if air { self.flight_line() } else { self.route.iter().map(|&c| self.center(self.idx(c))).collect() };
        share(&pts, &dets)
    }
}

fn share(pts: &[glam::Vec2], circles: &[(glam::Vec2, f32)]) -> f32 {
    if pts.is_empty() {
        return 0.0;
    }
    pts.iter().filter(|q| circles.iter().any(|(p, r)| p.distance(**q) <= *r)).count() as f32 / pts.len() as f32
}
