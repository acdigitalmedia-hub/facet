//! The special towers: a model of its own for each, built from closed solids, tubes and turned
//! shapes. A model is a small tree of parts; each part has a surface and a way of moving that
//! follows what the tower is doing (its shots, target, kills, level and the road nearby).

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use facet_core::game::{AURA_RANGE, GROWTH_CAP, Game};

use crate::mesh::{lin, mixc, rnd, shade, Mb};
use crate::solid::{chiseled, solid};
use crate::terrain::{fbm, smoothstep};
use crate::Sim;

mod models;
use models::model;

type Col = [f32; 4];

const WHITE: Col = [1.0; 4];

/// What a part is made of. All but the glows take their color from the mesh.
#[derive(Clone, Copy, PartialEq)]
enum Surface {
    /// Painted stone.
    Stone,
    Metal,
    /// Polished stone, glass or crystal, with a little light of its own in this color.
    Gloss([f32; 3], f32),
    /// Gives off light: color and strength.
    Glow([f32; 3], f32),
    /// Gives off light in the mesh's own colors, for flames and embers.
    Bright,
    /// Clear, tinted by the mesh.
    Glass,
    /// A beam of light in the mesh's colors, added to what is behind it.
    Beam,
}

/// How a part moves. Angles are in radians, speeds per second.
#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Still,
    Spin(f32),
    /// Turns to face what the tower last shot at (it is built facing +Z), bobbing this much.
    Aim(f32),
    /// The same for an eye, which also looks up at the camera's side a little.
    Look,
    /// Closes to a slit when firing.
    Narrow,
    /// Flickers like a flame and leaps when firing.
    Flame,
    /// Shows for a moment now and then, more when firing.
    Spark(i32),
    /// Swells by this much when firing.
    Swell(f32),
    /// A wing beating: which side (-1 or 1).
    Flap(f32),
    /// Points at the nearest road.
    Needle,
    /// Shows as many of its meshes' steps as `road in range` earns.
    Milestones,
    /// Shows more of its steps the more kills the tower has.
    Coins,
    /// Slides sideways when firing: which way (-1 or 1).
    Part(f32),
    /// Jumps back along its own length when firing.
    Kick,
    /// A pulse that runs up the tower: which stage this is.
    Wave(f32),
    /// Gathers, falls and starts again: where in the cycle it begins (0 to 1).
    Drip(f32),
    /// Reaches for the nth-nearest tower this one boosts; hidden without one.
    Ray(usize),
    /// A flame that also turns.
    Whirl(f32),
    /// Tumbles round an axis of its own at this speed; lies level for a moment when firing.
    Gyro(f32),
    /// Looks about on its own.
    Glance(f32),
    /// Beats like a heart, larger the more its kills have earned.
    Beat,
    /// Comes to the surface the more its kills have earned.
    Veins,
}

struct Part {
    name: &'static str,
    surface: Surface,
    /// One mesh, or one per step for a gauge (step 0 shows nothing).
    meshes: Vec<Mb>,
    at: Transform,
    motion: Motion,
    kids: Vec<Part>,
}

impl Part {
    fn new(name: &'static str, surface: Surface, mesh: Mb) -> Part {
        Part { name, surface, meshes: vec![mesh], at: Transform::default(), motion: Motion::Still, kids: Vec::new() }
    }
    fn at(mut self, x: f32, y: f32, z: f32) -> Part {
        self.at.translation = Vec3::new(x, y, z);
        self
    }
    /// Which way it is turned: for a part that aims, where it points until it has a target.
    fn facing(mut self, yaw: f32) -> Part {
        self.at.rotation = Quat::from_rotation_y(yaw);
        self
    }
    fn moves(mut self, m: Motion) -> Part {
        self.motion = m;
        self
    }
    fn with(mut self, kids: Vec<Part>) -> Part {
        self.kids = kids;
        self
    }
}

struct Model {
    parts: Vec<Part>,
    foot: Foot,
}

/// The stone a tower stands on.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Foot {
    /// Two steps.
    Special,
    /// Three steps, edged in gold: the ascended.
    Ascended,
    /// The lowest step only, edged in gold: for an ascended tower that builds its own way up.
    Ledge,
}

// ---- Shapes ----

fn ring(r: f32, y: f32, k: usize, rot: f32) -> Vec<Vec3> {
    (0..k).map(|i| Vec3::from_angle_y(i as f32 / k as f32 * TAU + rot, r, y)).collect()
}

trait Polar {
    fn from_angle_y(a: f32, r: f32, y: f32) -> Vec3;
}

impl Polar for Vec3 {
    fn from_angle_y(a: f32, r: f32, y: f32) -> Vec3 {
        Vec3::new(a.cos() * r, y, a.sin() * r)
    }
}

/// A `k`-sided stone step, darker at the foot.
fn slab(mb: &mut Mb, r0: f32, y0: f32, r1: f32, y1: f32, k: usize, w: f32, col: Col) {
    let mut p = ring(r0, y0, k, PI / k as f32);
    p.extend(ring(r1, y1, k, PI / k as f32));
    solid(mb, &p, w, 1.35, &|q, n| shade(col, 0.55 + 0.45 * smoothstep(y0, y1, q.y) + 0.15 * n.y.max(0.0)));
}

/// A closed tube along a curve, smooth across, with a radius per point.
pub(crate) fn tube(mb: &mut Mb, pts: &[(Vec3, f32)], sides: usize, col: &dyn Fn(Vec3) -> Col) {
    // Carry the frame along the curve so the tube never twists or pinches.
    let mut frames: Vec<(Vec3, Vec3)> = Vec::new();
    for i in 0..pts.len() {
        let t = (pts[(i + 1).min(pts.len() - 1)].0 - pts[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        let prev = frames.last().map_or(if t.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }, |f| f.0);
        let u = (prev - t * prev.dot(t)).normalize_or(t.any_orthonormal_vector());
        frames.push((u, t.cross(u)));
    }
    let at = |i: usize, k: usize| {
        let a = (k % sides) as f32 / sides as f32 * TAU;
        let d = frames[i].0 * a.cos() + frames[i].1 * a.sin();
        (pts[i].0 + d * pts[i].1, d)
    };
    let last = pts.len() - 1;
    for k in 0..sides {
        for i in 0..last {
            let (a, b, c, d) = (at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k));
            for t in [[a, b, c], [a, c, d]] {
                facing(mb, t.map(|v| v.0), t.map(|v| v.1), t.map(|v| col(v.0)));
            }
        }
        for (i, j) in [(0, 1), (last, last - 1)] {
            let out = (pts[i].0 - pts[j].0).normalize_or(Vec3::Y);
            let (a, b, c) = (at(i, k).0, at(i, k + 1).0, pts[i].0);
            facing(mb, [a, b, c], [out; 3], [col(a), col(b), col(c)]);
        }
    }
}

/// A triangle wound to face the way its normals point.
fn facing(mb: &mut Mb, p: [Vec3; 3], n: [Vec3; 3], c: [Col; 3]) {
    if (p[1] - p[0]).cross(p[2] - p[0]).dot(n[0] + n[1] + n[2]) < 0.0 {
        mb.tri_n([p[0], p[2], p[1]], [n[0], n[2], n[1]], [c[0], c[2], c[1]]);
    } else {
        mb.tri_n(p, n, c);
    }
}

/// A turned shape: a closed outline of (radius, height), counter-clockwise, spun round the
/// middle. Smooth round, crisp along the outline.
fn lathe(mb: &mut Mb, outline: &[(f32, f32)], sides: usize, col: &dyn Fn(Vec3, Vec3) -> Col) {
    let at = |(r, y): (f32, f32), k: usize| Vec3::from_angle_y((k % sides) as f32 / sides as f32 * TAU, r, y);
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let slope = Vec2::new(b.1 - a.1, a.0 - b.0).normalize_or(Vec2::Y);
        for k in 0..sides {
            let n = |k: usize| Vec3::from_angle_y((k % sides) as f32 / sides as f32 * TAU, slope.x, slope.y);
            let (p, q, r, s) = (at(a, k), at(a, k + 1), at(b, k + 1), at(b, k));
            for (t, m) in [([p, q, r], [n(k), n(k + 1), n(k + 1)]), ([p, r, s], [n(k), n(k + 1), n(k)])] {
                if t[0].distance(t[1]) < 1e-5 || t[1].distance(t[2]) < 1e-5 || t[2].distance(t[0]) < 1e-5 {
                    continue;
                }
                facing(mb, t, m, [col(t[0], m[0]), col(t[1], m[1]), col(t[2], m[2])]);
            }
        }
    }
}

/// A ring of round wire.
pub(crate) fn hoop(mb: &mut Mb, r: f32, y: f32, w: f32, col: &dyn Fn(Vec3) -> Col) {
    let outline: Vec<(f32, f32)> = (0..5).map(|i| { let a = i as f32 / 5.0 * TAU; (r + a.cos() * w, y + a.sin() * w) }).collect();
    lathe(mb, &outline, 24, &|p, _| col(p));
}

/// A smooth ball. `col` gets the direction from its middle.
fn ball(mb: &mut Mb, r: f32, col: &dyn Fn(Vec3) -> Col) {
    egg(mb, Vec3::ZERO, Vec3::splat(r), (12, 20), col);
}

/// A smooth ball stretched to `size`, of (`up`, `round`) steps.
fn egg(mb: &mut Mb, c: Vec3, size: Vec3, (up, round): (usize, usize), col: &dyn Fn(Vec3) -> Col) {
    let at = |i: usize, k: usize| {
        let a = (i as f32 / up as f32 - 0.5) * PI;
        Vec3::from_angle_y((k % round) as f32 / round as f32 * TAU, if i % up == 0 { 0.0 } else { a.cos() }, a.sin())
    };
    for i in 0..up {
        for k in 0..round {
            let (a, b, c1, d) = (at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k));
            for t in [[a, b, c1], [a, c1, d]] {
                if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                    facing(mb, t.map(|v| c + v * size), t.map(|v| (v / size).normalize()), t.map(col));
                }
            }
        }
    }
}

/// A raised patch on the front (+Z) of a ball of radius `r`: `ax` by `ay` radians across.
fn lens(mb: &mut Mb, sides: usize, r: f32, ax: f32, ay: f32, lift: f32, middle: Col, edge: Col) {
    const RINGS: usize = 3;
    let at = |i: usize, k: usize, back: bool| {
        let (rho, a) = (i as f32 / RINGS as f32, (k % sides) as f32 / sides as f32 * TAU);
        let (u, v) = (ax * rho * a.cos(), ay * rho * a.sin());
        let d = Vec3::new(u.sin() * v.cos(), v.sin(), u.cos() * v.cos());
        d * (r + if i == RINGS { -0.012 } else if back { -0.012 } else { lift * (1.0 - 0.4 * rho * rho) })
    };
    let tone = |i: usize| mixc(middle, edge, (i as f32 / RINGS as f32).powi(2));
    for back in [false, true] {
        for i in 0..RINGS {
            for k in 0..sides {
                let (a, b, c, d) = (at(i, k, back), at(i, k + 1, back), at(i + 1, k + 1, back), at(i + 1, k, back));
                let n = |p: Vec3| if back { -p.normalize() } else { p.normalize() };
                if i > 0 {
                    facing(mb, [a, b, c], [n(a), n(b), n(c)], [tone(i), tone(i), tone(i + 1)]);
                }
                facing(mb, [a, c, d], [n(a), n(c), n(d)], [tone(i), tone(i + 1), tone(i + 1)]);
            }
        }
    }
}

/// A tongue of flame, `h` high, leaning and twisting: yellow at the root, red at the tip.
fn flame(mb: &mut Mb, at: Vec3, h: f32, w: f32, lean: Vec3, seed: i32) {
    let pts: Vec<(Vec3, f32)> = (0..=7).map(|i| {
        let t = i as f32 / 7.0;
        let sway = Vec3::from_angle_y(t * 4.0 + seed as f32, 0.10 * h * t, 0.0);
        (at + Vec3::Y * h * t + lean * t * t + sway, w * (t * PI * 0.82 + 0.45).sin().max(0.0).powf(1.3) + 0.002)
    }).collect();
    tube(mb, &pts, 6, &|p| {
        let t = ((p.y - at.y) / h).clamp(0.0, 1.0);
        let (root, middle, tip) = ([3.2, 1.55, 0.22, 1.0], [2.3, 0.42, 0.03, 1.0], [0.85, 0.05, 0.01, 1.0]);
        if t < 0.45 { mixc(root, middle, t / 0.45) } else { mixc(middle, tip, (t - 0.45) / 0.55) }
    });
}

/// A flat pointed blade from `a` to `b`, `w` wide along `side`, thickest along its spine.
fn blade(mb: &mut Mb, a: Vec3, b: Vec3, side: Vec3, w: f32, thick: f32, col: &dyn Fn(Vec3, Vec3) -> Col) {
    let up = (b - a).cross(side).normalize_or(Vec3::Y) * thick;
    let mid = a.lerp(b, 0.42);
    let pts = [a - side * w * 0.45, a + side * w * 0.45, mid - side * w, mid + side * w, mid + up, mid - up, a + up * 0.7, a - up * 0.7, b];
    solid(mb, &pts, w * 0.12, 1.25, col);
}

/// A six-sided crystal from `a` to its point at `b`.
fn crystal(mb: &mut Mb, a: Vec3, b: Vec3, w: f32, seed: i32, col: &dyn Fn(Vec3, Vec3) -> Col) {
    let along = (b - a).normalize_or(Vec3::Y);
    let u = along.any_orthonormal_vector();
    let v = along.cross(u);
    let mut pts = vec![b];
    for (t, k) in [(0.0, 0.72), (0.62, 1.0)] {
        for i in 0..6 {
            let g = (i as f32 + 0.35 * rnd(i, seed, 41)) / 6.0 * TAU;
            pts.push(a.lerp(b, t + 0.10 * rnd(i, seed, 43) * t) + (u * g.cos() + v * g.sin()) * w * k);
        }
    }
    solid(mb, &pts, w * 0.10, 1.4, col);
}

/// A thorn: a round spike from `a` curving to `b`.
fn thorn(mb: &mut Mb, a: Vec3, b: Vec3, w: f32, bend: Vec3, col: &dyn Fn(Vec3) -> Col) {
    let pts: Vec<(Vec3, f32)> = (0..=3).map(|i| {
        let t = i as f32 / 3.0;
        (a.lerp(b, t) + bend * (t * PI).sin(), w * (1.0 - t) + 0.002)
    }).collect();
    tube(mb, &pts, 5, col);
}

// ---- Shared plinths ----

/// The stone foot, with sockets for the level stones along the front.
fn plinth(foot: Foot, tint: Col) -> Mb {
    let stone = mixc(lin([0.40, 0.39, 0.46]), tint, 0.08);
    let mut mb = Mb::default();
    if foot != Foot::Special {
        slab(&mut mb, 0.475, -0.06, 0.465, 0.10, 12, 0.025, stone);
    }
    if foot == Foot::Ascended {
        slab(&mut mb, 0.36, 0.10, 0.33, 0.26, 12, 0.025, shade(stone, 1.12));
        slab(&mut mb, 0.27, 0.26, 0.24, 0.38, 12, 0.02, shade(stone, 1.25));
    }
    if foot == Foot::Special {
        slab(&mut mb, 0.475, -0.06, 0.455, 0.10, 10, 0.03, stone);
        slab(&mut mb, 0.34, 0.10, 0.30, 0.25, 10, 0.025, shade(stone, 1.15));
    }
    for i in 0..5 {
        let p = stud(i);
        solid(&mut mb, &[p + Vec3::new(-0.05, 0.0, -0.04), p + Vec3::new(0.05, 0.0, -0.04), p + Vec3::new(-0.05, 0.0, 0.04), p + Vec3::new(0.05, 0.0, 0.04), p + Vec3::Y * 0.022], 0.008, 1.1, &|_, _| shade(stone, 0.22));
    }
    mb
}

/// Where the front edge holds the stone for level `i + 1`.
fn stud(i: usize) -> Vec3 {
    Vec3::from_angle_y(PI / 2.0 + (2.0 - i as f32) * 0.36, 0.405, 0.095)
}

/// The lit stones for each level, 1 to 5.
fn studs() -> Vec<Mb> {
    (1..=5).map(|n| {
        let mut mb = Mb::default();
        for i in 0..n {
            let p = stud(i) + Vec3::Y * 0.02;
            let mut pts = ring(0.043, 0.0, 6, 0.0);
            pts.push(Vec3::Y * 0.040);
            pts.push(Vec3::Y * -0.01);
            let pts: Vec<Vec3> = pts.into_iter().map(|q| q + p).collect();
            solid(&mut mb, &pts, 0.006, 1.0, &|_, _| WHITE);
        }
        mb
    }).collect()
}

/// The edge round the plinth: iron, or gold for the ascended and for mastery (levels 4 and 5).
fn trim(foot: Foot, gold: bool) -> Mb {
    let c = lin(if gold { [1.0, 0.74, 0.30] } else { [0.42, 0.40, 0.44] });
    let mut mb = Mb::default();
    let w = if gold { 0.020 } else { 0.014 };
    hoop(&mut mb, 0.452, 0.095, w, &|_| c);
    if foot == Foot::Ascended {
        hoop(&mut mb, 0.332, 0.258, w, &|_| c);
        hoop(&mut mb, 0.243, 0.378, w, &|_| c);
    }
    if foot == Foot::Special {
        hoop(&mut mb, 0.303, 0.248, w, &|_| c);
    }
    mb
}

// ---- Drawing them ----

struct Built {
    name: &'static str,
    meshes: Vec<Handle<Mesh>>,
    material: Handle<StandardMaterial>,
    glows: bool,
    at: Transform,
    motion: Motion,
    kids: Vec<Built>,
}

struct Tower {
    parts: Vec<Built>,
    plinth: Handle<Mesh>,
    foot: Foot,
    /// The lit level stones, in the tower's color.
    light: Handle<StandardMaterial>,
}

/// The finished models by name, made once.
pub struct Kit {
    towers: HashMap<String, Tower>,
    studs: Vec<Handle<Mesh>>,
    /// By foot, and whether gold.
    trims: HashMap<(Foot, bool), Handle<Mesh>>,
    stone: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
}

impl Kit {
    /// `specials`: each tower's name and color.
    pub fn new(specials: impl Iterator<Item = (String, [f32; 3])>, stone: Handle<StandardMaterial>, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) -> Kit {
        let metal = mats.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.85, perceptual_roughness: 0.36, ..default() });
        let mut made: Vec<(Surface, Handle<StandardMaterial>)> = vec![(Surface::Stone, stone.clone()), (Surface::Metal, metal.clone())];
        let towers = specials
            .filter_map(|(name, col)| {
                let m = model(&name)?;
                let parts = m.parts.into_iter().map(|p| build(p, meshes, mats, &mut made)).collect();
                Some((name, Tower { parts, plinth: meshes.add(plinth(m.foot, lin(col)).build()), foot: m.foot, light: mats.add(StandardMaterial { base_color: Color::BLACK, emissive: vivid(lin(col), 2.6), ..default() }) }))
            })
            .collect();
        let trims = [(Foot::Special, false), (Foot::Special, true), (Foot::Ascended, true), (Foot::Ledge, true)].map(|k| (k, meshes.add(trim(k.0, k.1).build()))).into();
        Kit { towers, studs: studs().into_iter().map(|m| meshes.add(m.build())).collect(), trims, stone, metal }
    }

    /// Puts the model for special `name` at `level` (0-based) on a tower's root. False if it
    /// has no model.
    pub fn spawn(&self, p: &mut ChildSpawnerCommands, name: &str, level: usize, cell: usize) -> bool {
        let Some(t) = self.towers.get(name) else { return false };
        p.spawn((Mesh3d(t.plinth.clone()), MeshMaterial3d(self.stone.clone()), Transform::default()));
        p.spawn((Mesh3d(self.trims[&(t.foot, t.foot != Foot::Special || level >= 3)].clone()), MeshMaterial3d(self.metal.clone()), Transform::default(), NotShadowCaster));
        p.spawn((Mesh3d(self.studs[level.min(4)].clone()), MeshMaterial3d(t.light.clone()), Transform::default(), NotShadowCaster));
        for b in &t.parts {
            place(p, b, cell);
        }
        true
    }
}

/// A color as light: its strongest part at strength `k`, the rest kept low so it stays rich.
fn vivid(c: Col, k: f32) -> LinearRgba {
    let top = c[0].max(c[1]).max(c[2]).max(1e-3);
    let f = |v: f32| (v / top).powf(1.4) * k;
    LinearRgba::rgb(f(c[0]), f(c[1]), f(c[2]))
}

fn build(p: Part, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, made: &mut Vec<(Surface, Handle<StandardMaterial>)>) -> Built {
    let glow = |c: [f32; 3], k: f32| LinearRgba::rgb(c[0] * k, c[1] * k, c[2] * k);
    let material = match made.iter().find(|m| m.0 == p.surface) {
        Some(m) => m.1.clone(),
        None => {
            let h = mats.add(match p.surface {
                Surface::Bright => StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() },
// Unlit, or the tower's own lamp would bleach what is inside.
                Surface::Glass => StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.20), alpha_mode: AlphaMode::Blend, unlit: true, ..default() },
                Surface::Beam => StandardMaterial { base_color: Color::WHITE, alpha_mode: AlphaMode::Add, unlit: true, ..default() },
                Surface::Gloss(c, k) => StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.14, reflectance: 0.6, emissive: glow(c, k), ..default() },
                Surface::Glow(c, k) => StandardMaterial { base_color: Color::BLACK, emissive: glow(c, k), ..default() },
                Surface::Stone | Surface::Metal => unreachable!("made first"),
            });
            made.push((p.surface, h.clone()));
            h
        }
    };
    Built {
        name: p.name,
        meshes: p.meshes.into_iter().map(|m| meshes.add(m.build())).collect(),
        material,
        glows: matches!(p.surface, Surface::Glow(..) | Surface::Bright | Surface::Glass | Surface::Beam),
        at: p.at,
        motion: p.motion,
        kids: p.kids.into_iter().map(|k| build(k, meshes, mats, made)).collect(),
    }
}

fn place(p: &mut ChildSpawnerCommands, b: &Built, cell: usize) {
    let mut e = p.spawn((Name::new(b.name), Mesh3d(b.meshes[0].clone()), MeshMaterial3d(b.material.clone()), b.at));
    if b.glows {
        e.insert(NotShadowCaster);
    }
    if b.motion != Motion::Still {
        e.insert(Moves { cell, motion: b.motion, base: b.at, yaw: b.at.rotation.to_euler(EulerRot::YXZ).0, steps: if b.meshes.len() > 1 { b.meshes.clone() } else { Vec::new() } });
    }
    if !b.kids.is_empty() {
        e.with_children(|c| b.kids.iter().for_each(|k| place(c, k, cell)));
    }
}

/// Where special `name` shoots from: how far forward of its middle, and how high.
pub fn muzzle(name: &str) -> (f32, f32) {
    match name {
        "Sky Lance" => (0.46, 1.05),
        "Obsidian Eye" => (0.23, 0.95),
        "All-Seeing Eye" => (0.25, 1.20),
        "Tempest" => (0.15, 1.45),
        "Skyreaver" => (0.44, 1.42),
        "Venom Spire" => (0.30, 1.03),
        "Glacier Arc" => (0.0, 1.35),
        "Gilded Idol" => (0.18, 0.83),
        "Philosopher's Stone" => (0.0, 1.36),
        "Inferno" => (0.0, 1.15),
        "Bloodstone" => (0.0, 0.74),
        _ => (0.0, 0.88),
    }
}

/// A small picture of special `name`, `size` pixels square: straight RGBA, clear round it. Drawn
/// here on the processor, once per tower, so the interface needs no camera of its own.
pub fn picture(name: &str, size: usize) -> Option<Vec<u8>> {
    fn gather(parts: &[Part], at: Transform, out: &mut Vec<(Surface, [Vec3; 3], [Vec3; 3], [Col; 3])>) {
        for p in parts {
            let here = at * p.at;
            // Rays and the like only show in play; a gauge shows full.
            if p.surface != Surface::Beam && !matches!(p.motion, Motion::Drip(_)) {
                for (v, n, c) in p.meshes.last().unwrap().corners() {
                    out.push((p.surface, v.map(|q| here.transform_point(q)), n.map(|q| here.rotation * q), c));
                }
            }
            gather(&p.kids, here, out);
        }
    }
    let mut tris = Vec::new();
    gather(&model(name)?.parts, Transform::default(), &mut tris);
    // Seen from in front and above, like on the board.
    let turn = Quat::from_rotation_x(0.55) * Quat::from_rotation_y(-0.25);
    for (_, v, n, _) in &mut tris {
        *v = v.map(|q| turn * q);
        *n = n.map(|q| turn * q);
    }
    // Clear glass goes on last, over what is behind it.
    tris.sort_by_key(|t| t.0 == Surface::Glass);
    let sun = Vec3::new(-0.5, 0.65, 0.6).normalize();
    Some(draw(tris, size, |surface, _, n, base| {
        let base = base.truncate();
        let light = 0.45 + 0.95 * n.dot(sun).max(0.0);
        let shine = |power: f32| n.dot((sun + Vec3::Z).normalize()).max(0.0).powf(power);
        let lit = match *surface {
            Surface::Bright => base,
            Surface::Glow(c, g) => Vec3::from(c) * g.min(2.0),
            Surface::Metal => base * (light + 1.2 * shine(14.0)),
            Surface::Gloss(e, g) => base * light + Vec3::from(e) * g * 0.6 + 0.7 * shine(40.0),
            _ => base * light + 0.1 * shine(20.0),
        };
        (lit, if *surface == Surface::Glass { 0.35 } else { 1.0 })
    }))
}

/// A triangle to draw: what it is made of, its corners, their normals and colors.
type Tri<S> = (S, [Vec3; 3], [Vec3; 3], [Col; 3]);

/// Draws triangles seen from the front (+z), fitted to a picture `size` pixels square: straight
/// RGBA, clear round them. `lit` gives the light at a spot (material, place, normal, color) and
/// how solid it is.
pub(crate) fn draw<S>(tris: Vec<Tri<S>>, size: usize, lit: impl Fn(&S, Vec3, Vec3, Vec4) -> (Vec3, f32)) -> Vec<u8> {
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for q in tris.iter().flat_map(|t| t.1) {
        lo = lo.min(q.xy());
        hi = hi.max(q.xy());
    }
    const FINE: usize = 3;
    let w = size * FINE;
    let scale = w as f32 * 0.96 / (hi - lo).max_element();
    let middle = (lo + hi) / 2.0;
    let mut depth = vec![f32::MIN; w * w];
    let mut color = vec![Vec4::ZERO; w * w];
    for (surface, v, n, c) in &tris {
        let p = v.map(|q| Vec2::new((q.x - middle.x) * scale, (middle.y - q.y) * scale) + w as f32 / 2.0);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let from = p[0].min(p[1]).min(p[2]).floor().max(Vec2::ZERO).as_uvec2();
        let to = p[0].max(p[1]).max(p[2]).ceil().min(Vec2::splat(w as f32)).as_uvec2();
        for y in from.y..to.y {
            for x in from.x..to.x {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let k = Vec3::new((p[1] - q).perp_dot(p[2] - q), (p[2] - q).perp_dot(p[0] - q), (p[0] - q).perp_dot(p[1] - q)) / area;
                let z = k.x * v[0].z + k.y * v[1].z + k.z * v[2].z;
                let i = (y * w as u32 + x) as usize;
                if k.min_element() < 0.0 || z <= depth[i] {
                    continue;
                }
                let base = Vec4::from(c[0]) * k.x + Vec4::from(c[1]) * k.y + Vec4::from(c[2]) * k.z;
                let n = (n[0] * k.x + n[1] * k.y + n[2] * k.z).normalize_or(Vec3::Z);
                let (light, solid) = lit(surface, v[0] * k.x + v[1] * k.y + v[2] * k.z, n, base);
                if solid < 1.0 {
                    color[i] = color[i].lerp(light.extend(1.0), solid);
                } else {
                    depth[i] = z;
                    color[i] = light.extend(1.0);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let sum: Vec4 = (0..FINE * FINE).map(|k| {
                let c = color[(y * FINE + k / FINE) * w + x * FINE + k % FINE];
                // Bright colors roll off instead of clipping.
                (c.truncate() * 1.25 / (Vec3::ONE + c.truncate() * 0.25)).extend(1.0) * c.w
            }).sum();
            let c = Color::linear_rgb(sum.x / sum.w.max(1e-3), sum.y / sum.w.max(1e-3), sum.z / sum.w.max(1e-3)).to_srgba();
            out.extend([c.red, c.green, c.blue, sum.w / (FINE * FINE) as f32].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    out
}

/// A moving part of the tower on `cell`.
#[derive(Component)]
pub struct Moves {
    cell: usize,
    motion: Motion,
    base: Transform,
    /// Which way an aiming part faces now.
    yaw: f32,
    steps: Vec<Handle<Mesh>>,
}

/// Which way each tower with a shot in the air is shooting (the angle that turns +Z towards it).
fn aims(g: &Game) -> HashMap<usize, f32> {
    g.projectiles.iter().filter(|p| p.vel.length_squared() > 1e-6).map(|p| (p.src, p.vel.x.atan2(p.vel.y))).collect()
}

/// The way from tower `i` to the nearest road.
fn to_road(g: &Game, i: usize) -> Option<f32> {
    let c = g.center(i);
    let near = g.route.iter().map(|&q| g.center(g.idx(q)) - c).min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
    Some(near.x.atan2(near.y))
}

/// The towers this one boosts, nearest first, as offsets from it.
fn boosts(g: &Game, i: usize) -> Vec<Vec2> {
    let c = g.center(i);
    let mut out: Vec<Vec2> = (0..g.grid.len()).filter(|&j| j != i && g.tower(j).is_some()).map(|j| g.center(j) - c).map(|d| Vec2::new(d.x, d.y)).filter(|d| d.length() <= AURA_RANGE).collect();
    out.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    out
}

/// How far a tower's kills have taken it towards its limit, 0 to 1.
fn grown(g: &Game, t: &facet_core::game::Tower) -> f32 {
    (g.def(t.kind).growth * t.kills as f32 / GROWTH_CAP).clamp(0.0, 1.0)
}

/// Shows the first `n` steps of a gauge.
fn show_step(steps: &[Handle<Mesh>], n: usize, vis: &mut Mut<Visibility>, mesh: &mut Mut<Mesh3d>) {
    let n = n.min(steps.len());
    vis.set_if_neq(if n == 0 { Visibility::Hidden } else { Visibility::Inherited });
    if n > 0 && mesh.0 != steps[n - 1] {
        mesh.0 = steps[n - 1].clone();
    }
}

pub fn animate(time: Res<Time>, sim: Res<Sim>, mut q: Query<(&mut Moves, &mut Transform, &mut Visibility, &mut Mesh3d)>) {
    let Some(g) = sim.shown() else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    let calm = sim.save.settings.reduced_fx;
    let aims = aims(g);
    let mut roads: HashMap<usize, (Option<f32>, usize)> = HashMap::new();
    let mut boosted: HashMap<usize, Vec<Vec2>> = HashMap::new();
    for (mut m, mut tf, mut vis, mut mesh) in &mut q {
        let Some(tower) = g.tower(m.cell) else { continue };
        let fire = tower.flash.clamp(0.0, 1.0);
        let ph = m.cell as f32 * 1.7;
        let turn = |m: &mut Moves, to: Option<f32>, speed: f32| {
            if let Some(to) = to {
                let d = (to - m.yaw + PI).rem_euclid(TAU) - PI;
                m.yaw += d * (1.0 - (-dt * speed).exp());
            }
            m.yaw
        };
        let base = m.base;
        match m.motion {
            Motion::Still => {}
            Motion::Spin(s) => tf.rotation = Quat::from_rotation_y((t * s + ph).rem_euclid(TAU)),
            Motion::Aim(bob) => {
                let cell = m.cell;
                let yaw = turn(&mut m, aims.get(&cell).copied(), 9.0);
                tf.rotation = Quat::from_rotation_y(yaw);
                tf.translation.y = base.translation.y + bob * (t * 1.6 + ph).sin();
            }
            Motion::Look => {
                let cell = m.cell;
                let yaw = turn(&mut m, aims.get(&cell).copied(), 7.0);
                // Glances about a little when there is nothing to shoot.
                let idle = if calm { 0.0 } else { 0.12 * (t * 0.7 + ph).sin() };
                tf.rotation = Quat::from_rotation_y(yaw + idle) * Quat::from_rotation_x(-0.45);
            }
            Motion::Narrow => tf.scale = Vec3::new(1.0 - 0.6 * fire, 1.0, 1.0),
            Motion::Flame => {
                let k = if calm { 0.0 } else { 0.10 * (t * 9.0 + ph).sin() + 0.07 * (t * 15.7 + ph * 2.0).sin() };
                tf.scale = Vec3::new(1.0 - 0.3 * k, 1.0 + k + 0.35 * fire, 1.0 - 0.3 * k);
                tf.rotation = Quat::from_rotation_y(if calm { 0.0 } else { 0.25 * (t * 2.3 + ph).sin() });
            }
            Motion::Spark(n) => {
                let step = (t * 14.0) as i32;
                let on = !calm && rnd(step, n + m.cell as i32 * 7, 91) < 0.30 + 0.6 * fire;
                vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
            Motion::Swell(k) => tf.scale = Vec3::splat(1.0 + k * fire + if calm { 0.0 } else { 0.02 * (t * 2.2 + ph).sin() }),
            Motion::Flap(side) => {
                let beat = if calm { 0.0 } else { 0.16 * (t * 2.6 + ph).sin() };
                tf.rotation = Quat::from_rotation_z(side * (0.10 + beat + 0.75 * fire));
            }
            Motion::Needle | Motion::Milestones => {
                let cell = m.cell;
                let (to, cells) = *roads.entry(cell).or_insert_with(|| (to_road(g, cell), g.road_in_range(cell, g.stats(tower).range)));
                if m.motion == Motion::Needle {
                    let yaw = turn(&mut m, to, 3.0);
                    tf.rotation = Quat::from_rotation_y(yaw + if calm { 0.0 } else { 0.06 * (t * 1.9 + ph).sin() });
                } else {
                    show_step(&m.steps, cells / models::ROAD_PER_STONE, &mut vis, &mut mesh);
                }
            }
            Motion::Coins => show_step(&m.steps, models::COINS.iter().filter(|c| tower.kills >= c.0).count(), &mut vis, &mut mesh),
            Motion::Part(side) => tf.translation.x = base.translation.x + side * (0.05 * fire + if calm { 0.0 } else { 0.006 * (t * 1.8 + ph).sin() }),
            Motion::Kick => tf.translation = base.translation - base.rotation * Vec3::Z * 0.07 * fire,
            Motion::Wave(n) => {
                let k = if calm { 0.5 } else { (t * 2.4 - n * 1.1 + ph).sin().max(0.0) };
                tf.scale = Vec3::new(0.90 + 0.14 * k.max(fire), 1.0, 0.90 + 0.14 * k.max(fire));
            }
            Motion::Drip(from) => {
                vis.set_if_neq(if calm { Visibility::Hidden } else { Visibility::Inherited });
                let p = (t * 0.55 + from + ph).fract();
                let fall = ((p - 0.6) / 0.4).max(0.0);
                tf.scale = Vec3::splat((p / 0.6).min(1.0));
                tf.translation.y = base.translation.y - (base.translation.y - 0.27) * fall * fall;
            }
            Motion::Ray(n) => {
                let to = boosted.entry(m.cell).or_insert_with(|| boosts(g, m.cell)).get(n).copied();
                vis.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if let Some(d) = to {
                    // From the prism down to the edge of the other tower.
                    let flat = d.normalize_or(Vec2::Y) * (d.length() - 0.25);
                    let way = Vec3::new(flat.x, 0.55 - base.translation.y, flat.y);
                    let shimmer = if calm { 1.0 } else { 1.0 + 0.15 * (t * 2.0 + n as f32 * 1.9).sin() };
                    tf.rotation = Transform::default().looking_to(-way, Vec3::Y).rotation;
                    tf.scale = Vec3::new(shimmer, 1.0, way.length() / models::RAY);
                }
            }
            Motion::Whirl(s) => {
                let k = if calm { 0.0 } else { 0.05 * (t * 8.0 + ph).sin() };
                tf.scale = Vec3::new(1.0 + 0.12 * fire, 1.0 + k + 0.10 * fire, 1.0 + 0.12 * fire);
                tf.rotation = Quat::from_rotation_y(if calm { 0.0 } else { (t * s + ph).rem_euclid(TAU) });
            }
            Motion::Gyro(s) => {
                let tilt = Quat::from_rotation_y(s * 5.0) * Quat::from_rotation_x((t * s + ph).rem_euclid(TAU));
                tf.rotation = tilt.slerp(Quat::IDENTITY, smoothstep(0.0, 0.7, fire));
            }
            Motion::Glance(n) => {
                let (a, b) = if calm { (0.0, 0.0) } else { ((t * 0.9 + n * 2.1 + ph).sin(), (t * 0.63 + n * 3.7).sin()) };
                tf.rotation = base.rotation * Quat::from_euler(EulerRot::YXZ, 0.6 * a, 0.35 * b, 0.0);
            }
            Motion::Beat => {
                // Two quick thumps, then a rest.
                let p = (t * 0.95 + ph).fract();
                let thump = if calm { 0.0 } else { (-(p - 0.10).powi(2) * 260.0).exp() + 0.6 * (-(p - 0.30).powi(2) * 260.0).exp() };
                tf.scale = Vec3::splat((0.94 + 0.26 * grown(g, tower)) * (1.0 + 0.05 * thump + 0.05 * fire));
            }
            Motion::Veins => tf.scale = Vec3::splat(0.972 + 0.040 * grown(g, tower) + 0.012 * fire),
        }
    }
}

/// Edges that don't have a triangle on both sides (tests).
#[cfg(test)]
pub(crate) fn open_edges(mb: &Mb) -> usize {
    let key = |p: Vec3| (p * 2e4).round().as_ivec3();
    let mut n: HashMap<_, usize> = HashMap::new();
    for t in mb.triangles() {
        for i in 0..3 {
            let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
            if a != b {
                *n.entry(if a.to_array() < b.to_array() { (a, b) } else { (b, a) }).or_default() += 1;
            }
        }
    }
    n.values().filter(|&&c| c % 2 != 0).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet_core::data::Balance;

    /// Every part with its place on the tower, down the tree.
    fn walk<'a>(parts: &'a [Part], at: Transform, out: &mut Vec<(&'a Part, Transform)>) {
        for p in parts {
            let here = at * p.at;
            out.push((p, here));
            walk(&p.kids, here, out);
        }
    }

    fn each(f: impl Fn(&str, &Model, &[(&Part, Transform)])) {
        for name in models::ALL {
            let m = model(name).expect(name);
            let mut all = Vec::new();
            walk(&m.parts, Transform::default(), &mut all);
            f(name, &m, &all);
        }
    }

    /// Edges that don't close: every edge must be used by an even number of triangles.
    #[test]
    fn towers_have_no_holes() {
        each(|name, m, parts| {
            for (p, _) in parts {
                for mesh in &p.meshes {
                    assert_eq!(open_edges(mesh), 0, "{name}: {}", p.name);
                }
            }
            assert_eq!(open_edges(&plinth(m.foot, WHITE)), 0);
        });
        for m in studs().iter().chain(&[trim(Foot::Special, true), trim(Foot::Ascended, true), trim(Foot::Ledge, true)]) {
            assert_eq!(open_edges(m), 0);
        }
    }

    /// Whatever way the parts turn, a tower stays on its cell and doesn't hide the one behind.
    #[test]
    fn towers_stay_on_their_cell() {
        each(|name, m, parts| {
            let (bulk, tip) = if m.foot != Foot::Special { (2.0, 2.2) } else { (1.4, 1.7) };
            for (p, at) in parts {
                for v in p.meshes.iter().flat_map(|m| m.triangles()).flatten() {
                    let v = at.transform_point(v);
                    let r = v.xz().length();
                    assert!(v.is_finite() && r <= 0.476, "{name}: {} reaches {r:.3}", p.name);
                    assert!(v.y <= if r < 0.06 { tip } else { bulk }, "{name}: {} is {:.2} high", p.name, v.y);
                }
            }
        });
    }

    #[test]
    fn towers_are_light_enough() {
        each(|name, m, parts| {
            let tris: usize = parts.iter().map(|(p, _)| p.meshes.last().unwrap().triangles().count()).sum::<usize>() + plinth(m.foot, WHITE).triangles().count();
            let moving = parts.iter().filter(|(p, _)| p.motion != Motion::Still).count();
            println!("{name}: {tris} triangles, {} parts, {moving} moving", parts.len());
            assert!(tris <= 4000 && moving <= 6, "{name}: {tris} triangles, {moving} moving parts");
        });
    }

    /// In a real wave, the towers that aim turn to the enemy they shot at.
    #[test]
    fn aiming_towers_face_their_target() {
        use facet_core::bot;
        use facet_core::game::{Kind, Occ, Phase, Tower};
        let bal = Balance::load().0;
        let map = facet_core::data::MapDef::load_all().0.remove(0);
        for name in ["Sky Lance", "Obsidian Eye", "All-Seeing Eye", "Skyreaver"] {
            let sp = bal.specials.iter().position(|s| s.name == name).unwrap();
            let mut g = Game::with_options(bal.clone(), map.clone(), 0, 20, Vec::new(), Some(7));
            while g.phase != Phase::Wave {
                if !bot::act(&mut g) {
                    g.step();
                }
            }
            let middle = g.idx(g.route[g.route.len() / 3]);
            let near = |i: usize| g.center(i).distance(g.center(middle));
            let cell = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty) && !g.route.iter().any(|&c| g.idx(c) == i)).min_by(|&a, &b| near(a).total_cmp(&near(b))).unwrap();
            g.grid[cell] = Occ::Tower(Tower::new(Kind::Special(sp), 0, false));
            g.rebind(bal.clone()).unwrap();
            let mut shots = 0;
            for _ in 0..60 * 60 {
                let before = g.creeps.clone();
                g.step();
                if g.tower(cell).unwrap().flash < 1.0 {
                    continue;
                }
                shots += 1;
                let yaw = *aims(&g).get(&cell).unwrap_or_else(|| panic!("{name} fired without aiming"));
                let off = before.iter().map(|c| c.pos - g.center(cell)).map(|d| (yaw - d.x.atan2(d.y) + PI).rem_euclid(TAU) - PI).map(f32::abs).fold(f32::MAX, f32::min);
                assert!(off < 0.2, "{name} looks {off:.2} away from any enemy");
            }
            assert!(shots > 0, "{name} never fired");
        }
    }

    /// Every tower's picture shows something, and no two look the same.
    #[test]
    fn every_tower_has_its_own_picture() {
        let all: Vec<Vec<u8>> = models::ALL.iter().map(|n| picture(n, 48).expect(n)).collect();
        for (i, a) in all.iter().enumerate() {
            let filled = a.chunks(4).filter(|p| p[3] > 128).count();
            assert!(filled > 48 * 48 / 8, "{}: {filled} pixels", models::ALL[i]);
            assert!(all[..i].iter().all(|b| a != b));
        }
        assert!(picture("Something New", 48).is_none());
    }

    /// The models are found by name, so a renamed tower must not lose its own.
    #[test]
    fn every_model_belongs_to_a_tower() {
        let bal = Balance::load().0;
        for name in models::ALL {
            let s = bal.specials.iter().find(|s| s.name == *name).expect(name);
            assert_eq!(model(name).unwrap().foot != Foot::Special, s.ascended, "{name}");
        }
        // Anything without one falls back to the plain crystal.
        assert!(model("Something New").is_none());
    }
}
