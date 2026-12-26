//! What surrounds an enemy: snowflakes, bubbles and chips from what afflicts it, wind behind a
//! sprinter, rings that show how far healing and rallying reach, an elite's crown and a breaking
//! shield. (Frost, poison and cracks on the body itself are drawn by `creature.wesl`.)

use std::f32::consts::TAU;

use bevy::prelude::*;
use facet_core::game::{Creep, HEAL_RANGE, RALLY_RANGE};

use crate::effects::{Effects, Look, Pose, Shape};
use crate::mesh::Mb;
use crate::shots::{Hue, ICE, held};

const GREEN: Vec3 = Vec3::new(0.16, 1.15, 0.30);
const ORANGE: Vec3 = Vec3::new(1.45, 0.50, 0.08);

/// An enemy as the effects see it.
pub struct Body {
    /// The spot under its feet (a flyer's own lowest point).
    pub foot: Vec3,
    pub tall: f32,
    pub size: f32,
    /// On snow, where light hardly shows and paint does.
    pub snow: bool,
    /// An elite's color.
    pub crown: Option<facet_core::color::Color>,
}

impl Effects {
    /// Everything round one visible enemy, this frame.
    pub fn surround(&mut self, c: &Creep, b: &Body, time: f32, lighter: bool) {
        let low = b.foot + Vec3::Y * 0.09;
        let own = c.id as f32 * 0.37;
        // How far it heals or rallies: a ring that spreads to there.
        for (on, reach, color, pace) in [(c.heal > 0.0, HEAL_RANGE, GREEN, 0.8), (c.rally > 0.0, RALLY_RANGE, ORANGE, 1.1)] {
            if on {
                let k = (time * pace + own).fract();
                let r = reach * (0.25 + 0.75 * k);
                let (cover, strength, color) = if b.snow { (1.0, 1.25 * (1.0 - k * k), color * 0.55) } else { (0.4, 0.75 * (1.0 - k), color) };
                self.now(Shape { pose: Pose::Flat(0.0), cover, strength: strength * (k * 8.0).min(1.0), ..held(Look::Ring, low, r * 2.0 / 0.85, color) });
            }
        }
        if let Some(color) = b.crown {
            let h = Hue::of(color);
            self.now(Shape { pose: Pose::Flat(0.0), cover: 0.25, strength: 0.7, ..held(Look::Ring, low, b.size * 3.3, h.body) });
            for j in 0..if lighter { 0 } else { 5 } {
                let out = Vec2::from_angle(time * 0.9 + own + j as f32 / 5.0 * TAU) * b.size * 1.4;
                self.now(Shape { pose: Pose::Along(Vec3::Y, 1.7), cover: 0.5, strength: 0.85, ..held(Look::Flame, low + Vec3::new(out.x, b.size * 0.32, out.y), b.size * 0.42, h.vivid) });
            }
        }
        if lighter {
            return;
        }
        if c.sprinting() {
            let back = -Vec3::new(c.dir.x, 0.0, c.dir.y).normalize_or_zero();
            let side = back.cross(Vec3::Y);
            for (j, (o, up)) in [(-0.85, 0.30), (-0.3, 0.85), (0.35, 0.55), (0.9, 0.25)].into_iter().enumerate() {
                let slip = (time * 3.5 + j as f32 * 0.37 + own).fract();
                let at = b.foot + side * o * b.size + Vec3::Y * up * b.tall + back * (b.size * 2.0 + slip * 0.8);
                self.now(Shape { pose: Pose::Along(back, 6.0), cover: 0.45, strength: 1.0 - slip * slip, ..held(Look::Beam, at, 0.30, Vec3::new(1.5, 1.45, 1.3)) });
            }
        }
        let (slow, sick, torn) = (c.effective_slow() > 0.0, c.poison_dps > 0.0 && c.poison_t > 0.0, c.shred > 0.0 && c.shred_t > 0.0);
        let near = |fx: &mut Effects, r: f32, from: f32, to: f32| {
            let (a, h) = (fx.roll() * TAU, fx.roll());
            b.foot + Vec3::new(a.cos() * r, b.tall * from.lerp(to, h), a.sin() * r)
        };
        if slow {
            if !c.air {
                self.now(Shape { pose: Pose::Flat(own * 9.0), cover: 0.4, strength: 0.38, ..held(Look::Frost, low - Vec3::Y * 0.03, b.size * 4.2, Hue::of(ICE).light * 0.8) });
            }
            if self.often(5.0) {
                let (at, turn) = (near(self, b.size * 1.15, 0.6, 1.1), self.roll() * TAU);
                let fall = Vec3::new((self.roll() - 0.5) * 0.3, -0.55, (self.roll() - 0.5) * 0.3);
                self.add(Shape { pose: Pose::Face(turn), vel: fall, cover: 0.6, lift: b.size, ..Shape::new(Look::Frost, at, 0.34, 0.9, Vec3::new(1.0, 1.35, 1.7)) });
            }
        }
        if sick && self.often(5.5) {
            let (at, s) = (near(self, b.size * 0.95, 0.15, 0.5), 0.17 + 0.15 * self.roll());
            self.add(Shape { vel: Vec3::Y * 0.75, size: (s * 0.6, s), cover: 0.6, lift: b.size, ..Shape::new(Look::Bubble, at, s, 0.7, Vec3::new(0.40, 1.15, 0.14)) });
        }
        if torn && self.often(2.5) {
            let at = near(self, b.size * 1.0, 0.4, 0.65);
            let out = (at - b.foot).with_y(0.0).normalize_or_zero();
            let turn = self.roll() * TAU;
            self.add(Shape { pose: Pose::Face(turn), vel: out * 1.1 + Vec3::Y * 1.3, fall: 6.0, cover: 0.9, lift: b.size * 0.8, color: (ORANGE, Vec3::new(0.25, 0.10, 0.07)), ..Shape::new(Look::Splinter, at, 0.27, 0.5, ORANGE) });
        }
    }

    /// The shield round an enemy gives out: its pieces fly.
    pub fn shield_bursts(&mut self, mid: Vec3, r: f32, lighter: bool) {
        let ice = Hue::of(facet_core::color::Color::new(0.45, 0.72, 1.0, 1.0));
        self.add(Shape { size: (r * 1.8, r * 3.0), lift: r, ..Shape::new(Look::Ring, mid, r, 0.28, ice.vivid) });
        for k in 0..if lighter { 0 } else { 9 } {
            let a = (k as f32 + self.roll() * 0.6) / 9.0 * TAU;
            let out = Vec3::new(a.cos(), 0.7 * self.roll() - 0.1, a.sin()).normalize();
            self.add(Shape { pose: Pose::Along(out, 1.1), vel: out * 1.7, fall: 3.0, size: (0.30, 0.14), cover: 0.6, lift: r * 0.5, ..Shape::new(Look::Splinter, mid + out * r * 0.8, 0.3, 0.42, ice.light) });
        }
    }
}

/// Three small shields standing in a circle of radius 1, for enemies nothing can slow or poison.
pub fn wards() -> Mesh {
    let mut m = Mb::default();
    // Half a shield's outline, from the top middle down to the point.
    let half = [(0.0, 0.40), (0.33, 0.33), (0.36, 0.0), (0.22, -0.28), (0.0, -0.47)];
    let outline: Vec<Vec2> = half.iter().map(|p| Vec2::new(p.0, p.1)).chain(half[1..4].iter().rev().map(|p| Vec2::new(-p.0, p.1))).collect();
    for k in 0..3 {
        let turn = Quat::from_rotation_y(k as f32 / 3.0 * TAU);
        let at = |p: Vec2, out: f32| turn * Vec3::new(p.x, p.y, 1.0 + out);
        let mid = at(Vec2::ZERO, 0.0);
        let (inner, behind) = (mid - turn * Vec3::Z * 0.2, mid + turn * Vec3::Z * 0.2);
        // A bright raised rim round a deeper face with a boss in the middle.
        let (rim, face, boss) = ([1.25, 1.2, 1.1, 1.0], [0.80, 0.42, 0.25, 1.0], [1.4, 1.35, 1.2, 1.0]);
        for (i, &a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            m.quad_out(at(a, 0.0), at(b, 0.0), at(b * 0.90, 0.08), at(a * 0.90, 0.08), inner, rim);
            m.quad_out(at(a * 0.90, 0.08), at(b * 0.90, 0.08), at(b * 0.70, 0.06), at(a * 0.70, 0.06), inner, rim);
            m.tri_out(at(a * 0.70, 0.06), at(b * 0.70, 0.06), at(Vec2::ZERO, 0.12), inner, face);
            m.tri_out(at(a * 0.28, 0.11), at(b * 0.28, 0.11), at(Vec2::ZERO, 0.19), inner, boss);
            m.tri_out(at(a, 0.0), at(b, 0.0), at(Vec2::ZERO, -0.05), behind, face);
        }
    }
    m.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three shields stay clear of the creature inside them, and are cheap.
    #[test]
    fn wards_stand_round_the_creature() {
        let m = wards();
        let at = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap();
        assert!(at.len() / 3 <= 300, "{} triangles", at.len() / 3);
        assert!(at.iter().all(|p| Vec2::new(p[0], p[2]).length() > 0.9));
    }

    /// With fewer effects only the rings that say how far something reaches are left.
    #[test]
    fn fewer_effects_keep_the_reach_rings() {
        let mut g = facet_core::game::Game::new(facet_core::data::Balance::load().0, facet_core::data::MapDef::load_all().0.remove(0), 0);
        while g.creeps.is_empty() {
            if !facet_core::bot::act_as(&mut g, facet_core::bot::Skill::Amateur, 0) {
                g.step();
            }
        }
        let mut c = g.creeps[0].clone();
        (c.heal, c.rally, c.slow, c.slow_t, c.poison_dps, c.poison_t) = (0.03, 0.2, 0.4, 9.0, 1.0, 9.0);
        let body = Body { foot: Vec3::ZERO, tall: 1.0, size: 0.3, snow: false, crown: None };
        let mut fx = Effects::default();
        fx.surround(&c, &body, 1.0, true);
        assert_eq!(fx.now.len(), 2);
        assert!(fx.now.iter().all(|s| s.look == Look::Ring) && fx.shapes.is_empty());
        fx.surround(&c, &body, 1.0, false);
        assert!(fx.now.len() > 4);
    }

    /// Whatever happens to an enemy can be seen round it, each in its own shape and color.
    #[test]
    fn every_state_has_a_look_of_its_own() {
        let mut g = facet_core::game::Game::new(facet_core::data::Balance::load().0, facet_core::data::MapDef::load_all().0.remove(0), 0);
        while g.creeps.is_empty() {
            if !facet_core::bot::act_as(&mut g, facet_core::bot::Skill::Amateur, 0) {
                g.step();
            }
        }
        let plain = g.creeps[0].clone();
        let look = |change: &dyn Fn(&mut Creep)| {
            let mut c = plain.clone();
            change(&mut c);
            // A second in one step, so that everything that shows now and then shows.
            let mut fx = Effects::default();
            fx.dt = 1.0;
            fx.surround(&c, &Body { foot: Vec3::ZERO, tall: 1.0, size: 0.3, snow: false, crown: None }, 1.0, false);
            let mut seen: Vec<String> = fx.now.iter().chain(&fx.shapes).map(|s| format!("{:?} {:?}", s.look, s.color.0)).collect();
            seen.sort();
            seen.dedup();
            seen
        };
        assert!(look(&|_| ()).is_empty(), "nothing round an enemy nothing happens to");
        let states: [(&str, &dyn Fn(&mut Creep)); 6] = [
            ("slowed", &|c| (c.slow, c.slow_t) = (0.4, 9.0)),
            ("poisoned", &|c| (c.poison_dps, c.poison_t) = (1.0, 9.0)),
            ("shredded", &|c| (c.shred, c.shred_t) = (2.0, 9.0)),
            ("healing", &|c| c.heal = 0.03),
            ("rallying", &|c| c.rally = 0.2),
            ("sprinting", &|c| {
                c.sprint = 2.4;
                while !c.sprinting() {
                    c.age += 0.05;
                }
            }),
        ];
        let looks: Vec<_> = states.iter().map(|(name, change)| (name, look(change))).collect();
        for (i, (name, seen)) in looks.iter().enumerate() {
            assert!(!seen.is_empty(), "{name} shows nothing");
            assert!(looks[..i].iter().all(|(_, other)| other != seen), "{name} looks like another state");
        }
    }
}
