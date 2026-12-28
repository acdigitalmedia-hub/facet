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
    /// `seen` = share of their route (0–1) that towers can see directly.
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
    /// A partial count, never a verdict on the enemies still fighting.
    pub timed_out: bool,
    /// The escaping type that cost the most lives, including summons and splits.
    pub costliest: Option<usize>,
    pub gap: Option<Gap>,
}

impl Forecast {
    pub fn safe(&self) -> bool {
        !self.timed_out && self.lives <= 0
    }
}

/// The longest a forecast wave may run (seconds of game time) before it's called off.
const MAX_SECONDS: f32 = 1200.0;

impl Game {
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
            run_seed: self.run_seed,
            draft: self.draft,
            draft_pick: self.draft_pick,
            expedition: self.expedition.clone(),
            trial: None,
            puzzle: self.puzzle, tape: None, history: Vec::new(), ghost: Vec::new(), playback: None,
            pinned: self.pinned,
            sim_state: self.sim_state,
            spawn_left: self.spawn_left,
            spawn_t: self.spawn_t,
            next_id: self.next_id,
            quiet: self.quiet,
            album: Vec::new(),
            gambled: self.gambled,
            no_room: self.no_room,
            stats: self.stats,
            contest: self.contest,
            hold: false,
            powers_used: self.powers_used.clone(),
            light: self.light,
            hook_t: self.hook_t,
            escapes: self.escapes.clone(),
            gate_warned: self.gate_warned,
            wave_towers: None,
        }
    }

    fn forecast_base(&self, keep: Option<usize>) -> Option<Game> {
        let mut g = self.sim_copy();
        let twin = keep.and_then(|i| g.twin_keep(i, &[]));
        for &i in &g.placed.clone() {
            match &mut g.grid[i] {
                Occ::Tower(t) if Some(i) == keep || Some(i) == twin => t.fresh = false,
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
    /// tower from the moment they spawn, just like Revealing Light.
    fn forecast_run(base: &Game, w: u32, reveal: bool) -> Forecast {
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
        g.light = reveal;
        let lives0 = g.lives;
        let steps = (MAX_SECONDS / super::STEP) as u32;
        for _ in 0..steps {
            g.step();
            g.events.clear();
            g.fx.clear();
            if g.wave != w || g.phase != Phase::Wave {
                break;
            }
        }
        Forecast {
            wave: w,
            lives: lives0 - g.lives,
            escaped: g.escapes.iter().map(|e| e.count).sum(),
            timed_out: g.wave == w && g.phase == Phase::Wave,
            costliest: g.escapes.iter().max_by_key(|e| e.lives).map(|e| e.kind),
            gap: None,
        }
    }

    /// Forecasts for waves `from..from + n` (0-based), stopping at the end of the run unless
    /// it's endless. `keep`: a fresh gem of this round to count as kept (the rest are rocks).
    pub fn forecast(&self, from: u32, n: u32, keep: Option<usize>) -> Vec<Forecast> {
        let Some(base) = self.forecast_base(keep) else { return Vec::new() };
        let end = if self.endless { from + n } else { (from + n).min(self.length) };
        (from..end).map(|w| base.forecast_wave(w)).collect()
    }

    fn forecast_wave(&self, w: u32) -> Forecast {
        let mut f = Game::forecast_run(self, w, false);
        let Some(k) = f.costliest.filter(|_| !f.timed_out && f.lives > 0) else { return f };
        let kind = &self.bal.waves.kinds[k];
        let needs_detection = kind.invisible && {
            let lit = Game::forecast_run(self, w, true);
            !lit.timed_out && lit.lives * 2 <= f.lives
        };
        f.gap = Some(if needs_detection {
            Gap::Detection { seen: self.detect_cover(kind.air) }
        } else if kind.air {
            let reach = self.air_reach();
            if reach < 0.6 { Gap::AirReach { reach } } else { Gap::AirDamage }
        } else {
            Gap::Damage
        });
        f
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

    /// Direct visibility on the route, including close passes beside ordinary towers.
    pub fn detect_cover(&self, air: bool) -> f32 {
        let dets: Vec<(glam::Vec2, f32)> = self
            .grid
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                Occ::Tower(t) if !t.fresh => Some((self.center(i), self.stats(t).sight_range())),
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
