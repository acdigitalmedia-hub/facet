//! The moments of a run: a kill, keeping or combining a gem, forging a special tower, a boss
//! going down and the emergency powers. All built from the painted shapes in `effects.rs`.

use std::f32::consts::TAU;

use bevy::prelude::*;
use facet_core::color::Color as CColor;

use crate::effects::{Effects, Look, Pose, Shape};
use crate::shots::{Hue, ICE};

/// Seconds the ingredients of a forged tower take to spiral in, before it stands there.
pub const FORGE: f32 = 0.45;
const GOLD: CColor = CColor { r: 1.0, g: 0.78, b: 0.28, a: 1.0 };
const DUST: Vec3 = Vec3::new(0.36, 0.29, 0.20);

/// A tower that has just changed grows into place, after a wait.
#[derive(Component)]
pub struct Rise {
    pub wait: f32,
    pub age: f32,
}

impl Rise {
    /// Its size after `age` seconds: a little too big at first, then settled.
    fn size(&self) -> f32 {
        let k = ((self.age - self.wait) / 0.28).clamp(0.0, 1.0);
        if k <= 0.0 {
            return if self.wait > 0.0 { 0.001 } else { 0.6 };
        }
        let over = 1.0 + 2.7 * (k - 1.0).powi(3) + 1.7 * (k - 1.0).powi(2);
        0.6 + 0.4 * over
    }
}

pub fn rise(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Rise, &mut Transform)>) {
    for (e, mut r, mut tf) in &mut all {
        r.age += time.delta_secs();
        tf.scale = Vec3::splat(r.size());
        if r.age >= r.wait + 0.28 {
            tf.scale = Vec3::ONE;
            commands.entity(e).remove::<Rise>();
        }
    }
}

impl Effects {
    /// A shape that shows after a wait.
    fn after(&mut self, wait: f32, s: Shape) {
        self.add(Shape { age: -wait, ..s });
    }

    /// A ring of light running outwards over the ground to `radius`.
    fn ring(&mut self, ground: Vec3, radius: f32, life: f32, color: Vec3, wait: f32) {
        let full = radius * 2.0 / 0.85;
        self.after(wait, Shape { pose: Pose::Flat(0.0), size: (full * 0.25, full), cover: 0.45, ..Shape::new(Look::Ring, ground + Vec3::Y * 0.12, radius, life, color) });
    }

    /// A column of light standing on the ground.
    fn beam(&mut self, ground: Vec3, width: f32, high: f32, life: f32, color: Vec3, wait: f32) {
        self.after(wait, Shape { pose: Pose::Along(Vec3::Y, high / width), strength: 0.75, ..Shape::new(Look::Beam, ground + Vec3::Y * high * 0.5, width, life, color) });
    }

    /// A ring of sparkles that drifts up.
    fn sparkles(&mut self, at: Vec3, radius: f32, n: usize, color: Vec3, wait: f32) {
        let turn = self.roll() * TAU;
        for k in 0..n {
            let (a, b, c) = (self.roll(), self.roll(), self.roll());
            let ang = turn + (k as f32 + 0.5 * a) / n as f32 * TAU;
            let out = Vec3::new(ang.cos(), 0.0, ang.sin());
            self.after(wait + 0.14 * b, Shape {
                vel: out * 0.35 + Vec3::Y * (0.5 + 0.5 * c),
                cover: 0.2,
                lift: 0.3,
                ..Shape::new(Look::Star, at + out * radius + Vec3::Y * 0.3 * (b - 0.5), 0.22 + 0.16 * c, 0.42 + 0.15 * a, color)
            });
        }
    }

    /// Small lights thrown up and out that fall back.
    fn sparks(&mut self, at: Vec3, n: usize, speed: f32, color: (Vec3, Vec3), wait: f32) {
        for k in 0..n {
            let (a, b, c) = (self.roll(), self.roll(), self.roll());
            let ang = (k as f32 + a) / n as f32 * TAU;
            let vel = Vec3::new(ang.cos(), 0.7 + 0.9 * b, ang.sin()) * speed * (0.6 + 0.4 * c);
            self.after(wait, Shape { vel, fall: speed * 2.6, size: (0.16, 0.05), color, cover: 0.5, ..Shape::new(Look::Glow, at, 0.16, 0.45 + 0.2 * c, color.0) });
        }
    }

    /// Little see-through clouds rolling outwards.
    fn clouds(&mut self, at: Vec3, n: usize, size: f32, speed: f32, color: Vec3, strength: f32) {
        for k in 0..n {
            let (a, b, c) = (self.roll(), self.roll(), self.roll());
            let ang = (k as f32 + 0.7 * a) / n as f32 * TAU;
            self.add(Shape {
                pose: Pose::Face(a * TAU),
                vel: Vec3::new(ang.cos() * speed, 0.35 + 0.4 * b, ang.sin() * speed),
                size: (size * 0.7, size * (1.4 + 0.4 * c)),
                cover: 1.0,
                strength,
                ..Shape::new(Look::Puff, at, size, 0.40 + 0.15 * b, color)
            });
        }
    }

    /// An enemy gone, its middle at `at`: a small pale cloud and a few coins that leap from it.
    /// Drawn in front of the falling body, which would hide them.
    pub fn kill(&mut self, at: Vec3, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        let cloud = Vec3::new(0.80, 0.74, 0.64).lerp(h.body, 0.15);
        let from = self.shapes.len();
        if lighter {
            self.hold(Shape { size: (0.4, 0.9), cover: 1.0, strength: 0.35, lift: 0.9, ..Shape::new(Look::Puff, at, 0.6, 0.35, cloud) });
            return;
        }
        self.add(Shape { size: (0.5, 1.1), cover: 0.3, ..Shape::new(Look::Star, at, 0.7, 0.20, Vec3::new(1.6, 1.5, 1.3)) });
        self.clouds(at, 7, 0.42, 1.15, cloud, 0.42);
        self.coins(at + Vec3::Y * 0.45, 4, 1.45);
        for s in self.shapes.iter_mut().skip(from) {
            s.lift = 0.9;
        }
    }

    /// A boss gone, `up` above the ground: a flash, a column of light, two rings and a shower
    /// of gold.
    pub fn boss_kill(&mut self, ground: Vec3, up: f32, color: CColor, lighter: bool) {
        let (h, gold) = (Hue::of(color), Hue::of(GOLD));
        let mid = ground + Vec3::Y * (up + 0.8);
        self.add(Shape { size: (1.2, 2.6), cover: 0.4, lift: 0.8, ..Shape::new(Look::Star, mid, 2.0, 0.34, h.light) });
        self.ring(ground, 3.0, 0.55, h.body * 1.25, 0.0);
        self.coins(mid, if lighter { 5 } else { 16 }, 1.9);
        if lighter {
            return;
        }
        self.add(Shape { size: (1.2, 3.0), color: (h.light, h.body), strength: 0.7, ..Shape::new(Look::Glow, mid, 2.0, 0.30, h.body) });
        self.beam(ground, 1.3, 5.0, 0.65, h.body * 1.1, 0.0);
        self.ring(ground, 1.9, 0.60, gold.body * 1.25, 0.14);
        self.clouds(mid, 9, 0.62, 1.5, h.body.lerp(Vec3::splat(0.5), 0.5), 0.40);
        self.sparks(mid, 18, 3.4, (h.vivid, h.body), 0.0);
        self.sparks(mid, 10, 2.4, (gold.light, gold.body), 0.10);
    }

    /// Light running up a tower from its foot to `top`.
    fn sweep(&mut self, ground: Vec3, top: f32, h: Hue) {
        let life = 0.38;
        for (wait, size, color) in [(0.0, 1.35, h.light), (0.05, 1.2, h.vivid)] {
            self.after(wait, Shape {
                pose: Pose::Flat(0.0),
                vel: Vec3::Y * (top - 0.15) / life,
                size: (size, size * 0.62),
                cover: 0.3,
                ..Shape::new(Look::Ring, ground + Vec3::Y * 0.15, size, life, color)
            });
        }
        self.after(0.06, Shape { vel: Vec3::Y * (top - 0.5) / life, size: (0.8, 1.0), strength: 0.45, lift: 0.5, ..Shape::new(Look::Glow, ground + Vec3::Y * 0.4, 1.0, life, h.vivid) });
    }

    /// A gem that stays: light runs up it and a few sparkles rise. `top` is its height.
    pub fn keep(&mut self, ground: Vec3, top: f32, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        self.sweep(ground, top, h);
        if !lighter {
            self.sparkles(ground + Vec3::Y * top * 0.7, 0.45, 6, h.light, 0.16);
        }
    }

    /// A gem or tower that got better: the same light, a flash and a ring of sparkles.
    pub fn improve(&mut self, ground: Vec3, top: f32, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        self.sweep(ground, top, h);
        self.ring(ground, 1.0, 0.40, h.body * 1.25, 0.06);
        if lighter {
            return;
        }
        let mid = ground + Vec3::Y * top * 0.7;
        self.after(0.10, Shape { size: (0.7, 1.35), cover: 0.3, lift: 0.6, ..Shape::new(Look::Star, mid, 1.0, 0.30, h.light) });
        self.beam(ground, 0.75, 3.2, 0.50, h.body * 1.1, 0.08);
        self.sparkles(mid, 0.60, 12, h.light, 0.14);
    }

    /// A special tower forged: its ingredients' colors spiral in, a flash, and it stands there.
    pub fn forge(&mut self, ground: Vec3, top: f32, color: CColor, from: &[CColor], lighter: bool) {
        let h = Hue::of(color);
        let mid = ground + Vec3::Y * top * 0.6;
        let start = if lighter { 0.0 } else { FORGE };
        if !lighter {
            for (n, &c) in from.iter().enumerate() {
                let c = Hue::of(c);
                let ang = n as f32 / from.len() as f32 * TAU;
                // A light with a tail of smaller ones that follow it.
                for j in 0..14 {
                    let size = 0.46 * (1.0 - j as f32 * 0.06);
                    self.after(j as f32 * 0.009, Shape {
                        vel: Vec3::Y * (top * 0.6 - 0.25) / FORGE,
                        orbit: Some((mid, 10.0)),
                        size: (size, size * 0.6),
                        color: if j == 0 { (c.light, c.light) } else { (c.body * 1.2, c.body) },
                        cover: 0.7,
                        strength: 1.0 - j as f32 * 0.06,
                        lift: 0.3,
                        ..Shape::new(Look::Glow, ground + Vec3::new(ang.cos() * 1.5, 0.25, ang.sin() * 1.5), size, FORGE, c.body)
                    });
                }
            }
        }
        self.after(start, Shape { size: (1.1, 2.3), cover: 0.4, lift: 0.8, ..Shape::new(Look::Star, mid, 1.8, 0.36, h.light) });
        self.ring(ground, 2.0, 0.50, h.body * 1.25, start);
        if lighter {
            return;
        }
        self.after(start, Shape { size: (0.9, 2.4), color: (h.light, h.body), strength: 0.8, lift: 0.6, ..Shape::new(Look::Glow, mid, 1.6, 0.26, h.body) });
        self.beam(ground, 1.1, 4.6, 0.65, h.body * 1.1, start);
        self.ring(ground, 1.2, 0.55, h.light, start + 0.12);
        self.sparks(mid, 14, 2.6, (h.light, h.body), start);
        self.sparkles(mid, 0.75, 14, h.light, start + 0.10);
    }

    /// Starfall: stars drop on the whole circle of `radius`. `ground` gives the ground at an
    /// offset from its middle.
    pub fn starfall(&mut self, radius: f32, color: CColor, ground: impl Fn(f32, f32) -> Vec3, lighter: bool) {
        let h = Hue::of(color);
        let mid = ground(0.0, 0.0);
        self.ring(mid, radius, 0.55, h.body * 1.25, 0.05);
        self.after(0.05, Shape { pose: Pose::Flat(0.0), size: (radius, radius * 2.2), strength: 0.5, cover: 0.2, ..Shape::new(Look::Glow, mid + Vec3::Y * 0.1, radius, 0.35, h.body) });
        let n = if lighter { 4 } else { 13 };
        for k in 0..n {
            // Spread evenly over the circle, each a little later than the one before.
            let (a, d) = (k as f32 * 2.4, radius * 0.86 * ((k as f32 + 0.3) / n as f32).sqrt());
            let to = ground(a.cos() * d, a.sin() * d) + Vec3::Y * 0.15;
            let (wait, fall) = (k as f32 * 0.022, 0.13);
            let from = to + Vec3::new(1.1, 3.6, -0.5);
            let way = (to - from) / fall;
            self.after(wait, Shape { pose: Pose::Along(-way.normalize(), 5.0), vel: way, size: (0.34, 0.34), color: (h.body * 1.3, h.vivid), cover: 0.55, ..Shape::new(Look::Drop, from, 0.34, fall + 0.02, h.light) });
            self.after(wait + fall, Shape { size: (0.5, 1.2), cover: 0.3, ..Shape::new(Look::Star, to + Vec3::Y * 0.2, 0.9, 0.30, h.light) });
            if !lighter {
                self.sparks(to, 4, 2.2, (h.light, h.body), wait + fall);
                self.after(wait + fall, Shape { pose: Pose::Flat(a), size: (0.7, 0.8), cover: 1.0, strength: 0.6, ..Shape::new(Look::Scorch, to - Vec3::Y * 0.09, 0.8, 1.2, Vec3::new(0.035, 0.022, 0.012)) });
            }
        }
    }

    /// The Frost power taking hold of an enemy.
    pub fn frozen(&mut self, ground: Vec3, body: f32, lighter: bool) {
        let ice = Hue::of(ICE);
        self.frost(ground, body + 0.35, ice);
        if !lighter {
            self.splinters(ground + Vec3::Y * 0.4, body + 0.45, 7, ice);
        }
    }

    /// The Light power showing an enemy: a shaft of light from above.
    pub fn revealed(&mut self, ground: Vec3, body: f32, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        self.beam(ground, body * 2.4 + 0.3, 3.6, 0.60, h.body * 1.1, 0.0);
        if !lighter {
            self.ring(ground, body + 0.4, 0.45, h.light, 0.0);
        }
    }

    /// The Skyhook pulling at a flyer, `up` above the ground: rings that run down to earth.
    pub fn hooked(&mut self, ground: Vec3, up: f32, body: f32, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        for k in 0..if lighter { 1 } else { 3 } {
            let life = 0.45;
            let size = (body * 2.0 + 0.7) * (1.0 - 0.12 * k as f32);
            self.after(k as f32 * 0.10, Shape { pose: Pose::Flat(0.0), vel: Vec3::NEG_Y * (up - 0.15) / life, size: (size, size * 0.6), cover: 0.3, ..Shape::new(Look::Ring, ground + Vec3::Y * up, size, life, h.vivid) });
        }
    }

    /// A puff of magic: something blinked away, rose again or was summoned.
    pub fn magic(&mut self, at: Vec3, color: CColor, lighter: bool) {
        let h = Hue::of(color);
        self.add(Shape { size: (0.4, 0.9), strength: 0.7, ..Shape::new(Look::Glow, at, 0.8, 0.28, h.vivid) });
        if !lighter {
            self.clouds(at, 5, 0.36, 0.6, h.body.lerp(Vec3::splat(0.4), 0.3), 0.36);
            self.sparkles(at, 0.35, 6, h.light, 0.0);
        }
    }

    /// Dust pressed out from under something heavy.
    pub fn dust(&mut self, ground: Vec3, n: usize) {
        self.clouds(ground + Vec3::Y * 0.12, n, 0.34, 1.25, DUST, 0.42);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: CColor = CColor { r: 0.9, g: 0.2, b: 0.2, a: 1.0 };

    type Moment = (&'static str, fn(&mut Effects, bool), f32);
    const ALL: [Moment; 10] = [
        ("kill", |f, l| f.kill(Vec3::Y, RED, l), 0.7),
        ("boss", |f, l| f.boss_kill(Vec3::ZERO, 0.0, RED, l), 1.0),
        ("keep", |f, l| f.keep(Vec3::ZERO, 1.2, RED, l), 1.0),
        ("improve", |f, l| f.improve(Vec3::ZERO, 1.2, RED, l), 1.0),
        ("forge", |f, l| f.forge(Vec3::ZERO, 1.4, RED, &[RED, ICE, GOLD], l), 1.4),
        ("starfall", |f, l| f.starfall(2.5, RED, |x, z| Vec3::new(x, 0.0, z), l), 1.7),
        ("frozen", |f, l| f.frozen(Vec3::ZERO, 0.3, l), 0.7),
        ("revealed", |f, l| f.revealed(Vec3::ZERO, 0.3, RED, l), 0.7),
        ("hooked", |f, l| f.hooked(Vec3::ZERO, 1.9, 0.3, RED, l), 0.7),
        ("magic", |f, l| f.magic(Vec3::Y, RED, l), 0.8),
    ];

    /// No moment outstays its welcome, floods the sky, or is as busy with fewer particles.
    #[test]
    fn moments_are_brief_and_cheap() {
        for (name, play, longest) in ALL {
            let count = |lighter: bool| {
                let mut fx = Effects::default();
                play(&mut fx, lighter);
                for s in &fx.shapes {
                    assert!(s.life - s.age <= longest, "{name}: {:?} is there until {}", s.look, s.life - s.age);
                }
                fx.shapes.len()
            };
            let (full, few) = (count(false), count(true));
            assert!((1..=120).contains(&full), "{name}: {full} shapes");
            assert!(few <= full && few <= 12, "{name}: {few} shapes with fewer particles");
        }
    }

    /// The ingredients come together where the tower will stand, just before it does.
    #[test]
    fn a_forge_draws_its_ingredients_in() {
        let mut fx = Effects::default();
        fx.forge(Vec3::ZERO, 1.4, RED, &[RED, ICE], false);
        let far = |fx: &Effects| fx.shapes.iter().filter(|s| s.orbit.is_some() && s.age >= 0.0).map(|s| s.at.xz().length()).fold(0.0, f32::max);
        assert!(far(&fx) > 1.4);
        while fx.shapes[0].orbit.is_some() && fx.shapes[0].age < FORGE - 0.03 {
            fx.step(0.01);
        }
        assert!(fx.shapes[0].at.xz().length() < 0.2, "the first is still {} away", fx.shapes[0].at.xz().length());
    }

    #[test]
    fn a_new_tower_ends_at_its_own_size() {
        let at = |wait: f32, age: f32| Rise { wait, age }.size();
        assert!(at(FORGE, 0.2) < 0.01, "not there before the flash");
        assert!(at(0.0, 0.0) > 0.5);
        assert!((at(FORGE, FORGE + 0.28) - 1.0).abs() < 1e-3 && (at(0.0, 1.0) - 1.0).abs() < 1e-3);
        for k in 0..60 {
            assert!(at(0.0, k as f32 * 0.01) < 1.15);
        }
    }
}
