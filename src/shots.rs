//! What each kind of shot, hit and lightning bolt looks like, and burning ground: all built
//! from the painted shapes in `effects.rs`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use facet_core::color::Color as CColor;
use facet_core::data::TowerDef;

use crate::effects::{Effects, Fire, Look, Pose, Shape};
use crate::mesh::rnd;
use crate::terrain::smoothstep;

/// The widest a hit may look, unless it is a splash.
pub const HIT: f32 = 0.6;

/// How a tower's shots look, from its strongest trait.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Attack {
    Fire,
    Frost,
    Poison,
    Spark,
    Lance,
    Shard,
    Orb,
}

pub fn attack(d: &TowerDef) -> Attack {
    if d.burn > 0.0 || d.splash > 0.0 {
        Attack::Fire
    } else if d.poison > 0.0 {
        Attack::Poison
    } else if d.chain > 0.0 {
        Attack::Spark
    } else if d.slow > 0.0 {
        Attack::Frost
    } else if d.pierce || d.range >= 6.0 {
        Attack::Lance
    } else if d.crit > 0.0 || d.aura > 0.0 {
        Attack::Shard
    } else {
        Attack::Orb
    }
}

/// A color as light: nearly white, full, and dark.
#[derive(Clone, Copy)]
pub(crate) struct Hue {
    pub light: Vec3,
    pub body: Vec3,
    pub deep: Vec3,
    /// Bright, but clearly its own color.
    pub vivid: Vec3,
}

impl Hue {
    pub fn of(c: CColor) -> Hue {
        let l = Color::srgb(c.r, c.g, c.b).to_linear();
        let c = Vec3::new(l.red, l.green, l.blue);
        // Its strongest part at full, the rest kept low so it stays rich.
        let rich = (c / c.max_element().max(1e-3)).powf(1.25);
        Hue { light: rich.lerp(Vec3::ONE, 0.72) * 1.7, body: rich * 1.35, deep: rich * 0.40, vivid: rich.lerp(Vec3::ONE, 0.22) * 1.9 }
    }
}

pub(crate) const ICE: CColor = CColor { r: 0.62, g: 0.86, b: 1.0, a: 1.0 };
const RAINBOW: [Vec3; 6] = [Vec3::new(1.5, 0.08, 0.06), Vec3::new(1.5, 0.50, 0.03), Vec3::new(1.3, 1.1, 0.06), Vec3::new(0.10, 1.2, 0.18), Vec3::new(0.06, 0.42, 1.6), Vec3::new(0.70, 0.10, 1.5)];

/// How one tower's shots and hits look.
pub struct Style {
    pub attack: Attack,
    /// Whether the shot bursts over an area (its flames come with the splash).
    splash: bool,
    hue: Hue,
    fire: Fire,
    /// Fire and frost together.
    ice: bool,
    /// Gold jumps from what it hits.
    coins: bool,
    rainbow: bool,
}

impl Style {
    pub fn of(d: Option<&TowerDef>, color: CColor) -> Style {
        let attack = d.map_or(Attack::Orb, attack);
        Style {
            attack,
            splash: d.is_some_and(|d| d.splash > 0.0),
            // Frost is always icy, whatever blue the tower is.
            hue: if attack == Attack::Frost { Hue::of(CColor::new(color.r.lerp(ICE.r, 0.45), color.g.lerp(ICE.g, 0.75), color.b.lerp(ICE.b, 0.75), 1.0)) } else { Hue::of(color) },
            fire: Fire::of(color),
            ice: attack == Attack::Fire && d.is_some_and(|d| d.slow > 0.0),
            coins: d.is_some_and(|d| d.bounty > 0.0),
            rainbow: d.is_some_and(|d| d.aura > 0.0 && d.bounty == 0.0),
        }
    }
}

/// A shape for this frame, at its full strength.
pub(crate) fn held(look: Look, at: Vec3, size: f32, color: Vec3) -> Shape {
    Shape { age: 0.25, ..Shape::new(look, at, size, 1.0, color) }
}

impl Effects {
    /// Chance of something that happens `rate` times a second.
    pub(crate) fn often(&mut self, rate: f32) -> bool {
        self.roll() < rate * self.dt
    }

    /// A direction, any way round and a little up.
    fn fling(&mut self) -> Vec3 {
        let (a, b) = (self.roll() * TAU, self.roll());
        Vec3::new(a.cos(), 0.35 + 0.8 * b, a.sin()).normalize()
    }

    /// A shot in the air, flying along `dir`. `r` is its radius, `flown` how far it has come:
    /// nothing trails back past where it started.
    #[allow(clippy::too_many_arguments)]
    pub fn shot(&mut self, s: &Style, at: Vec3, dir: Vec3, r: f32, flown: f32, time: f32, lighter: bool) {
        let h = s.hue;
        // Something long, `wide` by `long` times that, its tip `front` ahead of the shot.
        let streak = |look: Look, off: Vec3, wide: f32, long: f32, front: f32, color: Vec3, cover: f32| {
            let full = wide * long * 0.9;
            let len = full.min(front + flown.max(r));
            Shape { pose: Pose::Along(dir, long * len / full), cover, ..held(look, at + off + dir * (front - len * 0.5), wide, color) }
        };
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        if !lighter && s.attack != Attack::Fire {
            self.now(Shape { strength: 0.40, ..held(Look::Glow, at, r * 6.0, h.body) });
        }
        // Small bits left behind.
        let jitter = side * (self.roll() - 0.5) * r + Vec3::Y * (self.roll() - 0.5) * r;
        let behind = at - dir * r * 2.0 + jitter;
        match s.attack {
            Attack::Fire => {
                self.ember(at, dir, r, &s.fire, time, lighter);
                if s.ice {
                    let ice = Hue::of(ICE);
                    for k in 0..if lighter { 1 } else { 3 } {
                        let a = time * 13.0 + k as f32 / 3.0 * TAU;
                        let round = (side * a.cos() + side.cross(dir) * a.sin()) * r * 2.0;
                        self.now(Shape { pose: Pose::Along(dir, 1.3), cover: 0.9, ..held(Look::Splinter, at + round, r * 2.4, ice.light) });
                    }
                }
            }
            Attack::Frost => {
                self.now(Shape { pose: Pose::Along(dir, 1.35), cover: 0.95, ..held(Look::Splinter, at, r * 5.0, h.vivid) });
                if !lighter && self.often(45.0) {
                    let turn = self.roll() * TAU;
                    self.add(Shape { pose: Pose::Face(turn), size: (r * 1.5, r * 3.0), cover: 0.6, strength: 0.45, ..Shape::new(Look::Puff, behind, r, 0.32, h.light * 0.6) });
                }
                if !lighter && self.often(20.0) {
                    self.add(Shape { fall: 1.5, ..Shape::new(Look::Star, behind, r * 1.6, 0.30, h.light) });
                }
            }
            Attack::Poison => {
                let wob = 1.0 + 0.16 * (time * 21.0 + at.x).sin();
                self.now(Shape { pose: Pose::Along(-dir, 1.25 * wob), cover: 1.0, ..held(Look::Drop, at, r * 3.8 / wob, h.body) });
                if !lighter && self.often(24.0) {
                    self.add(Shape { pose: Pose::Along(Vec3::Y, 1.2), fall: 7.0, size: (r * 1.3, r * 0.7), cover: 1.0, ..Shape::new(Look::Drop, behind, r, 0.34, h.body) });
                }
            }
            Attack::Spark => {
                let flick = (time * 26.0) as i32;
                let bolt = if flick % 2 == 0 { Look::Bolt } else { Look::Fork };
                self.now(streak(bolt, Vec3::ZERO, r * 2.8, 3.2, 0.0, h.vivid * 0.85, 0.7));
                self.now(Shape { pose: Pose::Face(flick as f32 * 1.1), cover: 0.6, ..held(Look::Star, at, r * 5.5, h.light.lerp(h.vivid, 0.7)) });
                if !lighter && self.often(26.0) {
                    let v = self.fling() * 1.2;
                    self.add(Shape { vel: v, fall: 4.0, cover: 0.4, ..Shape::new(Look::Glow, behind, r * 0.9, 0.22, h.light) });
                }
            }
            Attack::Lance => {
                self.now(streak(Look::Splinter, Vec3::ZERO, r * 2.6, 5.5, r * 3.4, h.body, 0.75));
                self.now(streak(Look::Splinter, Vec3::ZERO, r * 1.4, 7.0, r * 2.6, h.light * 1.3, 0.5));
            }
            Attack::Shard => {
                if s.rainbow {
                    for (k, c) in RAINBOW.into_iter().enumerate() {
                        let off = side * (k as f32 - 2.5) * r * 0.42;
                        self.now(streak(Look::Splinter, off, r * 1.9, 3.2, 0.0, c, 0.7));
                    }
                }
                let turn = time * 17.0;
                self.now(Shape { pose: Pose::Face(turn), cover: 0.9, ..held(Look::Splinter, at, r * 5.0, h.light.lerp(h.vivid, 0.65)) });
                self.now(Shape { pose: Pose::Face(turn + PI / 2.0), cover: 0.6, ..held(Look::Splinter, at, r * 2.8, h.light) });
                if !lighter && self.often(24.0) {
                    self.add(Shape::new(Look::Star, behind, r * 1.8, 0.24, h.light));
                }
            }
            Attack::Orb => {
                self.now(streak(Look::Splinter, Vec3::ZERO, r * 3.0, 2.6, r * 0.9, h.body, 0.7));
                self.now(Shape { cover: 0.9, ..held(Look::Glow, at, r * 3.2, h.light) });
            }
        }
    }

    /// The flash where a shot leaves its tower.
    pub fn muzzle(&mut self, s: &Style, at: Vec3, size: f32) {
        if s.attack == Attack::Fire {
            return self.spurt(at, size, &s.fire);
        }
        let turn = self.roll() * TAU;
        self.add(Shape { size: (size * 0.5, size), strength: 0.7, ..Shape::new(Look::Glow, at, size, 0.12, s.hue.body) });
        self.add(Shape { pose: Pose::Face(turn), size: (size * 0.6, size), ..Shape::new(Look::Star, at, size, 0.14, s.hue.light) });
    }

    /// A shot striking its target at `at`, having flown along `dir`; `ground` is below it, and
    /// `body` is how far the target reaches round that. A splash comes on top (`splash`).
    pub fn hit(&mut self, s: &Style, at: Vec3, ground: Vec3, dir: Vec3, body: f32, lighter: bool) {
        let from = self.shapes.len();
        self.strike(s, at - dir * body * 0.5, ground, dir, body, lighter);
        // In front of the body, not inside it.
        for p in self.shapes.iter_mut().skip(from).filter(|p| !matches!(p.pose, Pose::Flat(_))) {
            p.lift = body * 1.5;
        }
    }

    fn strike(&mut self, s: &Style, at: Vec3, ground: Vec3, dir: Vec3, body: f32, lighter: bool) {
        let h = s.hue;
        if s.splash {
            // The blast says it all; only what is special about this one is added.
            if s.coins && !lighter {
                self.coins(at, 3, 1.0);
            }
            return;
        }
        let turn = self.roll() * TAU;
        if lighter {
            self.hold(Shape { pose: Pose::Face(turn), cover: 0.4, ..Shape::new(Look::Star, at, 0.42, 0.18, h.light) });
            return;
        }
        let star = |size: f32, life: f32| Shape { pose: Pose::Face(turn), size: (size * 0.6, size), cover: 0.4, ..Shape::new(Look::Star, at, size, life, h.light) };
        match s.attack {
            Attack::Fire => self.spurt(at, HIT, &s.fire),
            Attack::Frost => {
                // Under the target, so it has to show round its feet.
                self.frost(ground, body + 0.22, h);
                self.splinters(at, HIT * 0.5, 6, h);
                self.add(star(0.5, 0.14));
            }
            Attack::Poison => {
                self.add(Shape { pose: Pose::Face(turn), size: (0.22, HIT), color: (h.body, h.deep), cover: 0.9, strength: 0.9, ..Shape::new(Look::Splat, at, HIT, 0.26, h.body) });
                for _ in 0..3 {
                    let v = self.fling() * 0.75;
                    self.add(Shape { pose: Pose::Along(Vec3::Y, 1.2), vel: v, fall: 5.0, size: (0.11, 0.05), cover: 1.0, ..Shape::new(Look::Drop, at, 0.1, 0.30, h.body) });
                }
                for _ in 0..4 {
                    let (a, b, c) = (self.roll() * TAU, self.roll(), self.roll());
                    let from = at + Vec3::new(a.cos(), 0.0, a.sin()) * 0.20 * b;
                    self.add(Shape { vel: Vec3::Y * (0.8 + 0.6 * c), size: (0.05, 0.10 + 0.05 * b), cover: 0.35, ..Shape::new(Look::Bubble, from, 0.1, 0.28 + 0.12 * c, h.light) });
                }
            }
            Attack::Spark => {
                self.add(star(0.75, 0.13));
                for _ in 0..5 {
                    let v = self.fling() * 1.3;
                    self.add(Shape { vel: v, size: (0.09, 0.03), cover: 0.5, ..Shape::new(Look::Glow, at, 0.1, 0.18, h.light) });
                }
            }
            Attack::Lance => {
                // It runs on through the target.
                self.add(Shape { pose: Pose::Along(dir, 6.0), vel: dir * 3.6, size: (0.24, 0.10), color: (h.light, h.body), cover: 0.6, ..Shape::new(Look::Splinter, at, 0.2, 0.24, h.light) });
                self.add(star(0.7, 0.15));
            }
            Attack::Shard | Attack::Orb => {
                self.add(star(0.5, 0.16));
                for k in 0..if s.rainbow { 6 } else { 3 } {
                    let v = self.fling() * 1.2;
                    let c = if s.rainbow { RAINBOW[k] * 1.3 } else { h.light };
                    self.add(Shape { vel: v, cover: 0.4, ..Shape::new(Look::Star, at, 0.17, 0.22, c) });
                }
            }
        }
        if s.coins {
            self.coins(at, 3, 1.0);
        }
    }

    /// A hit over an area: flames out to its true `radius`, with frost if it also slows.
    pub fn splash(&mut self, s: &Style, ground: Vec3, radius: f32, lighter: bool) {
        self.blast(ground, radius, &s.fire, lighter);
        if s.ice && !lighter {
            let ice = Hue::of(ICE);
            self.frost(ground + Vec3::Y * 0.02, radius * 0.95, ice);
            self.splinters(ground + Vec3::Y * 0.35, radius * 0.85, 9, ice);
        }
    }

    /// A critical hit: one large star.
    pub fn crit(&mut self, at: Vec3, color: CColor, body: f32, lighter: bool) {
        let h = Hue::of(color);
        let lift = body * 1.6;
        let size = if lighter { (0.6, 0.8) } else { (0.7, 1.25) };
        self.hold(Shape { pose: Pose::Face(0.0), size, cover: 0.5, lift, ..Shape::new(Look::Star, at, 1.0, 0.30, h.light) });
        if !lighter {
            self.add(Shape { pose: Pose::Face(PI / 4.0), size: (0.4, 0.75), cover: 0.3, lift, ..Shape::new(Look::Star, at, 0.6, 0.24, h.light) });
        }
    }

    /// Frost that spreads over the ground, `reach` from its middle.
    pub(crate) fn frost(&mut self, ground: Vec3, reach: f32, h: Hue) {
        let turn = self.roll() * TAU;
        self.add(Shape { pose: Pose::Flat(turn), size: (reach * 0.7, reach * 2.0), cover: 0.7, strength: 0.85, ..Shape::new(Look::Frost, ground + Vec3::Y * 0.08, reach, 0.40, h.light * 0.8) });
    }

    /// Bits of ice that fly out, no further than `reach`.
    pub(crate) fn splinters(&mut self, at: Vec3, reach: f32, n: usize, h: Hue) {
        for k in 0..n {
            let (a, b, c) = (self.roll(), self.roll(), self.roll());
            let ang = (k as f32 + a) / n as f32 * TAU;
            let life = 0.22 + 0.12 * b;
            let long = (0.13 + 0.05 * reach) * (1.0 + 0.5 * c);
            let out = Vec3::new(ang.cos(), 0.0, ang.sin());
            self.add(Shape {
                pose: Pose::Along((out + Vec3::Y * 0.7 * b).normalize(), 1.3),
                vel: out * (reach - long * 0.6).max(0.05) / life + Vec3::Y * (0.8 + 0.8 * c),
                fall: 7.0,
                size: (long, long * 0.6),
                cover: 0.95,
                ..Shape::new(Look::Splinter, at, long, life, h.light)
            });
        }
    }

    /// Gold that jumps up and falls back; `toss` is how hard it is thrown (1 for a hit).
    pub(crate) fn coins(&mut self, at: Vec3, n: usize, toss: f32) {
        for _ in 0..n {
            let (a, b, c) = (self.roll() * TAU, self.roll(), self.roll());
            let out = 0.45 * toss * toss;
            self.add(Shape {
                pose: Pose::Along(Vec3::Y, 0.55 + 0.45 * c),
                vel: Vec3::new(a.cos() * out, (2.0 + 0.7 * b) * toss, a.sin() * out),
                fall: 11.0,
                cover: 1.0,
                ..Shape::new(Look::Coin, at, 0.15 + 0.11 * (toss - 1.0), 0.40 * toss, Vec3::new(1.25, 0.80, 0.16))
            });
        }
    }

    /// Lightning from `a` to `b`, `k` of the way through its short life: thick, then thin,
    /// with a flash where it lands. `seed` tells bolts apart.
    pub fn bolt(&mut self, a: Vec3, b: Vec3, color: CColor, k: f32, seed: i32, lighter: bool) {
        let len = a.distance(b);
        if len < 0.05 {
            return;
        }
        let h = Hue::of(color);
        // It jumps to another shape halfway.
        let turn = seed + (k * 3.0) as i32;
        let look = if turn % 2 == 0 { Look::Bolt } else { Look::Fork };
        let (from, to) = if turn % 4 < 2 { (a, b) } else { (b, a) };
        let wide = (0.42 + 0.24 * len).min(0.95) * (1.0 - 0.55 * k);
        let strength = 1.0 - k * k;
        // The picture is clear at its ends.
        let pose = Pose::Along((to - from) / len, len / (0.80 * wide));
        self.now(Shape { pose, cover: 0.85, strength, ..held(look, a.midpoint(b), wide, h.vivid * 0.95) });
        if !lighter {
            self.now(Shape { strength: 0.5 * strength, lift: 0.6, ..held(Look::Glow, b, 0.55, h.body) });
            self.now(Shape { pose: Pose::Face(turn as f32), cover: 0.4, lift: 0.6, ..held(Look::Star, b, 0.75 * (1.0 - 0.6 * k), h.light) });
        }
    }

    /// Ground that burns out to `reach` for `life` seconds, `t` seconds in: glowing cracks and
    /// low flames.
    pub fn burning(&mut self, ground: Vec3, reach: f32, t: f32, life: f32, color: CColor, time: f32, lighter: bool) {
        let fire = Fire::of(color);
        let on = smoothstep(0.0, 0.15, t) * (1.0 - smoothstep(life - 0.6, life, t));
        let seed = (ground.x * 31.0) as i32 * 53 + (ground.z * 31.0) as i32;
        let turn = rnd(seed, 1, 71) * TAU;
        let flicker = 0.85 + 0.15 * (time * 9.0 + turn).sin();
        self.now(Shape { pose: Pose::Flat(turn), cover: 1.0, strength: 0.8 * on, ..held(Look::Scorch, ground + Vec3::Y * 0.045, reach * 2.2, Vec3::new(0.035, 0.016, 0.010)) });
        self.now(Shape { pose: Pose::Flat(turn), cover: 0.6, strength: on * flicker, ..held(Look::Cracks, ground + Vec3::Y * 0.06, reach * 2.15, fire.heart) });
        if lighter {
            return;
        }
        self.now(Shape { pose: Pose::Flat(0.0), strength: 0.30 * on * flicker, ..held(Look::Glow, ground + Vec3::Y * 0.07, reach * 2.3, fire.body) });
        const N: i32 = 7;
        for i in 0..N {
            // Spread evenly from the middle out.
            let (a, out) = (turn + i as f32 * 2.4, reach * 0.80 * ((i as f32 + 0.4) / N as f32).sqrt());
            let beat = time * (7.0 + 3.0 * rnd(seed, i, 72)) + i as f32 * 1.9;
            let high = (0.46 + 0.20 * rnd(seed, i, 73)) * (0.85 + 0.25 * beat.sin()) * (0.3 + 0.7 * on);
            let lean = Vec3::new(0.16 * (beat * 0.6).sin(), 1.0, 0.16 * (beat * 0.47).cos()).normalize();
            let at = ground + Vec3::new(a.cos() * out, high * 0.46, a.sin() * out);
            self.now(Shape { pose: Pose::Along(lean, 1.35), cover: 0.85, strength: on, ..held(Look::Flame, at, high / 1.35, fire.heart.lerp(fire.body, 0.25)) });
        }
        if self.often(4.0) {
            let (a, b) = (self.roll() * TAU, self.roll());
            self.add(Shape { vel: Vec3::Y * (0.7 + 0.5 * b), size: (0.07, 0.03), color: (fire.heart, fire.body), cover: 0.4, ..Shape::new(Look::Glow, ground + Vec3::new(a.cos(), 0.15, a.sin()) * reach * 0.6 * b, 0.07, 0.6, fire.heart) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet_core::data::Balance;

    fn towers() -> Vec<(String, Style)> {
        let bal = Balance::load().0;
        bal.gems.iter().chain(&bal.specials).map(|d| (d.name.clone(), Style::of(Some(d), CColor::new(d.color[0] as f32 / 255.0, d.color[1] as f32 / 255.0, d.color[2] as f32 / 255.0, 1.0)))).collect()
    }

    /// Each gem has a shot of its own, and the five towers with an extra touch have it.
    #[test]
    fn every_tower_has_its_shot() {
        let all = towers();
        let kinds: std::collections::HashSet<Attack> = all.iter().take(6).map(|t| t.1.attack).collect();
        assert_eq!(kinds.len(), 6);
        let with = |f: fn(&Style) -> bool| all.iter().filter(|t| f(&t.1)).map(|t| t.0.as_str()).collect::<Vec<_>>();
        assert_eq!(with(|s| s.ice), ["Frostfire", "Inferno"]);
        assert_eq!(with(|s| s.coins), ["Gilded Idol", "Philosopher's Stone"]);
        assert_eq!(with(|s| s.rainbow), ["Prism"]);
    }

    /// A hit is at most 0.6 of a cell wide, and over in 0.4 s. (A lance runs on along its way,
    /// and what jumps up or drops down may.)
    #[test]
    fn hits_are_small_and_brief() {
        for (name, s) in towers() {
            for lighter in [false, true] {
                let mut fx = Effects::default();
                let at = Vec3::Y * 0.5;
                fx.hit(&s, at, Vec3::ZERO, Vec3::X, 0.0, lighter);
                assert!(!lighter || fx.shapes.len() <= 1, "{name}: fewer particles");
                // (Frost lies on the ground, where it hides nothing.)
                for p in fx.shapes.iter().filter(|p| p.look != Look::Frost) {
                    assert!(p.life <= 0.401, "{name}: {:?} lasts {}", p.look, p.life);
                    // Across the lance's way (and any way, for the others).
                    let way = p.at + p.vel * p.life;
                    let off = if s.attack == Attack::Lance { way.z.abs() } else { way.xz().length() };
                    let half = p.size.0.max(p.size.1) * 0.5 * crate::effects::reach(p.look);
                    assert!(off + half <= HIT * 0.5 + 0.05, "{name}: {:?} reaches {}", p.look, off + half);
                }
            }
        }
    }

    /// Shots, bolts and burning ground are drawn anew each frame and stay few.
    #[test]
    fn shots_stay_cheap() {
        for (name, s) in towers() {
            for lighter in [false, true] {
                let mut fx = Effects::default();
                fx.shot(&s, Vec3::Y, Vec3::X, 0.15, 0.2, 1.0, lighter);
                for p in &fx.now {
                    if let (Pose::Along(d, long), true) = (p.pose, s.attack != Attack::Fire) {
                        let back = p.at.x - d.x.abs() * long * p.size.0 * 0.45;
                        assert!(back > -0.75, "{name}: trails back to {back}");
                    }
                }
                let n = fx.now.len();
                assert!(n > 0 && n <= if lighter { 9 } else { 10 }, "{name}: {n} shapes");
            }
        }
        let mut fx = Effects::default();
        fx.bolt(Vec3::ZERO, Vec3::X * 2.0, ICE, 0.2, 3, false);
        fx.bolt(Vec3::ZERO, Vec3::ZERO, ICE, 0.2, 3, false);
        assert_eq!(fx.now.len(), 3);
        fx.burning(Vec3::ZERO, 0.8, 1.0, 3.0, ICE, 1.0, false);
        assert_eq!(fx.now.len(), 13);
    }
}
