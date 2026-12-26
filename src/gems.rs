//! The six gems: how each is cut at each quality, and the material that makes them sparkle
//! (`gem.wesl`). On Low they fall back to facets painted light and dark.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::mesh::{lin, rnd, shade, Mb};
use crate::solid::{chiseled, corners, solid};
use crate::towers::{hoop, tube};
use crate::view::Spin;

type Col = [f32; 4];

pub type GemMaterial = ExtendedMaterial<StandardMaterial, Stone>;

/// What the shader needs to know about a stone.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct Stone {
    #[uniform(100)]
    looks: [StoneLook; LOOKS],
}

/// Room for every gem at every quality (`gem.wesl` has the same number).
const LOOKS: usize = 64;

#[derive(ShaderType, Clone, Copy, Default, Debug)]
struct StoneLook {
    /// Body color, and how strongly a light burns inside.
    color: Vec4,
    /// Facets round the back, rows of them, color splitting.
    cut: Vec4,
    /// The color of the light inside.
    heart: Vec4,
}

impl MaterialExtension for Stone {
    fn fragment_shader() -> ShaderRef {
        "embedded://facet/gem.wesl".into()
    }
}

pub struct GemPlugin;

impl Plugin for GemPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "gem.wesl");
        app.add_plugins(MaterialPlugin::<GemMaterial>::default());
    }
}

/// Qualities, Rough to Radiant.
pub const TIERS: usize = 5;

/// A stone and what holds it. In the mesh colors, alpha says what a spot is: 0 rock,
/// 0.5 frosted, 1 polished; the rest is its painted color for Low.
struct Cut {
    stone: Mb,
    /// Metal claws.
    claws: Option<Mb>,
}

const ROCK: f32 = 0.0;
const FROST: f32 = 0.5;
const POLISH: f32 = 1.0;

/// How far a stone leans over, so the crown's facets turn past the light. A rough stone sits
/// upright on its crust, and crystals grow upwards.
pub fn lean(name: &str, tier: usize) -> f32 {
    match (name, tier) {
        (_, 0) => 0.22,
        ("Amethyst", _) => 0.45,
        _ => 0.85,
    }
}

/// How far out a stone's side lies in each direction, about 1 at the most.
fn outline(name: &str) -> impl Fn(f32) -> f32 {
    // The furthest any point of a curve or corner reaches that way.
    let reach = |pts: Vec<Vec2>| move |a: f32| pts.iter().map(|p| p.dot(Vec2::from_angle(a))).fold(0.0, f32::max);
    let curve = |f: &dyn Fn(f32) -> Vec2| (0..180).map(|i| f(i as f32 / 180.0 * TAU)).collect::<Vec<_>>();
    reach(match name {
        // Cushion: a rounded square.
        "Ruby" => curve(&|t| Vec2::from_angle(t) * 0.9 * (t.cos().abs().powi(3) + t.sin().abs().powi(3)).powf(-1.0 / 3.0)),
        "Sapphire" => curve(&|t| Vec2::new(t.cos(), t.sin() * 0.72)),
        // A long block with clipped corners.
        "Emerald" => {
            let (w, h, k) = (1.0, 0.68, 0.24);
            [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().flat_map(|(x, z)| [Vec2::new(x * w, z * (h - k)), Vec2::new(x * (w - k), z * h)]).collect()
        }
        // Pear: narrow at +x.
        "Topaz" => curve(&|t| Vec2::new(t.cos(), t.sin() * (0.74 - 0.40 * t.cos()))),
        // Round.
        _ => curve(&|t| Vec2::from_angle(t)),
    })
}

/// A gem's shape at a quality. Gems this file doesn't know are cut like a Diamond.
fn cut(name: &str, tier: usize, col: Col) -> Cut {
    let mut stone = Mb::default();
    if name == "Amethyst" {
        cluster(&mut stone, tier, col);
        return Cut { stone, claws: None };
    }
    if tier == 0 {
        let (size, seed) = match name {
            "Ruby" => (Vec3::new(0.86, 0.92, 0.80), 11),
            "Sapphire" => (Vec3::new(0.94, 0.80, 0.72), 23),
            "Emerald" => (Vec3::new(0.66, 1.05, 0.62), 31),
            "Topaz" => (Vec3::new(0.74, 1.00, 0.68), 47),
            _ => (Vec3::new(0.84, 0.94, 0.84), 59),
        };
        rough(&mut stone, size, col, seed);
        return Cut { stone, claws: None };
    }
    let side = outline(name);
    let planes = match (name, tier) {
        ("Emerald", _) => steps(&side, tier),
        (_, 1) => simple(&side),
        (_, 2) => faceted(&side),
        _ => brilliant(&side),
    };
    solid(&mut stone, &corners(&planes, 0.012), 0.016, 1.5, &|p, n| painted(p, n, col));
    let claws = (tier == 3).then(|| claws(&side));
    Cut { stone, claws }
}

/// What the shader is told about a stone.
fn look(name: &str, tier: usize, col: Col) -> StoneLook {
    let glow = if tier == TIERS - 1 { 1.0 } else { 0.0 };
    let (sides, rows) = match name {
        "Emerald" => [(4.0, 3.0), (4.0, 3.0), (4.0, 5.0), (4.0, 7.0), (4.0, 7.0)][tier],
        "Amethyst" => (6.0, 3.0),
        _ => [(6.0, 3.0), (8.0, 3.0), (8.0, 4.0), (12.0, 5.0), (12.0, 5.0)][tier],
    };
    let fire = if name == "Diamond" && tier > 0 { 0.17 } else { 0.0 };
    // Light darkens as it crosses a stone, so these two start brighter to end up golden and clear.
    let col = match name {
        "Topaz" if tier == 0 => [1.0, 0.56, 0.02, 1.0],
        "Topaz" => [1.0, 0.70, 0.07, 1.0],
        "Diamond" => [0.93, 0.97, 1.0, 1.0],
        _ => col,
    };
    StoneLook { color: Vec4::new(col[0], col[1], col[2], glow), cut: Vec4::new(sides, rows, fire, 0.0), heart: heart(name) }
}

/// The light that burns in a Radiant stone.
fn heart(name: &str) -> Vec4 {
    match name {
        "Ruby" => Vec4::new(1.0, 0.36, 0.05, 1.0),
        "Sapphire" => Vec4::new(0.20, 0.75, 1.0, 1.0),
        "Emerald" => Vec4::new(0.60, 1.0, 0.20, 1.0),
        "Topaz" => Vec4::new(1.0, 0.85, 0.35, 1.0),
        "Amethyst" => Vec4::new(1.0, 0.40, 1.0, 1.0),
        _ => Vec4::ONE,
    }
}

/// A facet for Low: light or dark by where it faces, the way the shader would have it.
fn painted(p: Vec3, n: Vec3, col: Col) -> Col {
    let k = rnd((n.x * 61.0) as i32, (n.z * 53.0 + n.y * 17.0) as i32, 5);
    let c = shade(col, 0.35 + 1.0 * k * k + 0.25 * (1.0 - p.length()).max(0.0));
    let white = if k > 0.86 { 0.35 } else { 0.0 };
    [c[0] + white, c[1] + white, c[2] + white, POLISH]
}

// ---- Cuts ----

type Plane = (Vec3, f32);

/// A facet facing direction `a`, through two points of the stone's profile: (how far out, as a
/// part of the way to the side; height).
fn facet(side: &dyn Fn(f32) -> f32, a: f32, from: (f32, f32), to: (f32, f32)) -> Plane {
    let h = side(a);
    let (r0, r1) = (from.0 * h, to.0 * h);
    // Crown facets lean up, back facets down.
    let n = Vec2::new((to.1 - from.1).abs(), (r0 - r1).abs() * ((to.1 - from.1) * (r0 - r1)).signum()).normalize();
    (Vec3::new(a.cos() * n.x, n.y, a.sin() * n.x), n.x * r0 + n.y * from.1)
}

/// `n` directions, starting `turn` steps round.
fn round(n: usize, turn: f32) -> impl Iterator<Item = f32> {
    (0..n).map(move |i| (i as f32 + turn) / n as f32 * TAU)
}

fn wall(side: &dyn Fn(f32) -> f32, a: f32) -> Plane {
    (Vec3::new(a.cos(), 0.0, a.sin()), side(a))
}

/// A few large facets.
fn simple(side: &dyn Fn(f32) -> f32) -> Vec<Plane> {
    let mut p = vec![(Vec3::Y, 0.36)];
    for a in round(8, 0.0) {
        p.push(wall(side, a));
        p.push(facet(side, a, (1.0, 0.08), (0.62, 0.36)));
        p.push(facet(side, a, (1.0, -0.04), (0.0, -0.85)));
    }
    p
}

/// The full outline, with about twice the facets.
fn faceted(side: &dyn Fn(f32) -> f32) -> Vec<Plane> {
    let mut p = vec![(Vec3::Y, 0.40)];
    for a in round(8, 0.0) {
        p.push(wall(side, a));
        p.push(facet(side, a, (1.0, 0.06), (0.60, 0.40)));
        p.push(facet(side, a, (1.0, -0.02), (0.55, -0.55)));
    }
    for a in round(8, 0.5) {
        p.push(wall(side, a));
        p.push(facet(side, a, (0.56, 0.40), (0.88, 0.20)));
        p.push(facet(side, a, (0.62, -0.50), (0.0, -0.92)));
    }
    p
}

/// The full brilliant cut: table, stars, kites and split girdle facets, and a deep back. The
/// points are chosen so neighbouring facets meet in corners.
fn brilliant(side: &dyn Fn(f32) -> f32) -> Vec<Plane> {
    let (table, top, band, deep) = (0.56, 0.42, 0.05, -0.95);
    let (c8, c16) = ((PI / 8.0).cos(), (PI / 16.0).cos());
    let edge = 1.0 / c16;
    // Where two kites and a star meet, and where two back facets part.
    let meet = 0.25;
    let kite = |y: f32| edge + (table - edge) * (y - band) / (top - band);
    let part = -0.70;
    let main = |y: f32| edge * (1.0 - y / deep);
    let mut p = vec![(Vec3::Y, top)];
    for a in round(8, 0.0) {
        p.push(facet(side, a, (edge, band), (table, top)));
        p.push(facet(side, a, (edge, 0.0), (0.0, deep)));
    }
    for a in round(8, 0.5) {
        p.push(facet(side, a, (kite(meet) / c8, meet), (table * c8, top)));
    }
    for a in round(16, 0.5) {
        p.push(wall(side, a));
        p.push(facet(side, a, (1.0, band), (kite(meet) / c8 * c16, meet)));
        p.push(facet(side, a, (1.0, 0.0), (main(part) / c8 * c16, part)));
    }
    p
}

/// The Emerald's step cut: long parallel facets, one more row of them front and back with each
/// quality, meeting in a ridge underneath.
fn steps(side: &dyn Fn(f32) -> f32, tier: usize) -> Vec<Plane> {
    // Each row runs from one of these to the next: (how far in from the side, height).
    let (crown, back): (&[(f32, f32)], &[(f32, f32)]) = match tier {
        1 => (&[(0.0, 0.06), (0.26, 0.34)], &[(0.0, -0.02), (0.68, -0.64)]),
        2 => (&[(0.0, 0.05), (0.13, 0.24), (0.30, 0.38)], &[(0.0, 0.0), (0.26, -0.38), (0.68, -0.68)]),
        _ => (&[(0.0, 0.05), (0.09, 0.20), (0.20, 0.32), (0.35, 0.41)], &[(0.0, 0.0), (0.18, -0.30), (0.40, -0.54), (0.68, -0.72)]),
    };
    let mut p = vec![(Vec3::Y, crown[crown.len() - 1].1)];
    // Four sides, and the four clipped corners between them.
    for a in round(8, 0.0) {
        let h = side(a);
        p.push(wall(side, a));
        for w in crown.windows(2).chain(back.windows(2)) {
            let part = |q: (f32, f32)| ((h - q.0) / h, q.1);
            p.push(facet(side, a, part(w[0]), part(w[1])));
        }
    }
    p
}

/// The Amethyst: six-sided crystals growing from one foot. One dull point in its rock, then two,
/// three and five clear ones.
fn cluster(mb: &mut Mb, tier: usize, col: Col) {
    // (which way it leans, how long, how thick)
    const POINTS: [(f32, f32, f32, f32); 5] = [(0.05, -0.03, 1.85, 0.34), (0.80, 0.30, 1.40, 0.26), (-0.72, 0.52, 1.26, 0.24), (0.10, -0.88, 1.22, 0.24), (-0.62, -0.52, 0.98, 0.20)];
    let n = [1, 2, 3, 5, 5][tier.min(TIERS - 1)];
    let foot = Vec3::new(0.0, -0.78, 0.0);
    for (i, &(dx, dz, len, r)) in POINTS.iter().take(n).enumerate() {
        let (len, r) = if tier == 0 { (1.62, 0.50) } else { (len, r) };
        let dir = Vec3::new(dx, 1.0, dz).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, dir) * Quat::from_rotation_y(i as f32 * 0.7 + 0.3);
        // Six walls, a point cut slightly off centre, and a tapering foot.
        let mut planes = Vec::new();
        for (k, a) in round(6, 0.0).enumerate() {
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let uneven = |s: i32| rnd(i as i32 * 6 + k as i32, s, 71) - 0.5;
            planes.push(((out + Vec3::Y * 0.05).normalize(), r * (1.0 + 0.14 * uneven(1))));
            let tip = (out * 0.86 + Vec3::Y * 0.56).normalize();
            planes.push((tip, tip.y * len * (1.0 + 0.05 * uneven(2))));
            planes.push(((out - Vec3::Y * 0.7).normalize(), r * 0.72));
        }
        // Cut at half size: `corners` drops anything far out.
        planes.iter_mut().for_each(|p| p.1 *= 0.5);
        let pts: Vec<Vec3> = corners(&planes, 0.006).into_iter().map(|p| foot + turn * p * 2.0).collect();
        solid(mb, &pts, 0.018, 1.5, &|p, n| {
            // Pale at the foot, deep at the tip.
            let deep = ((p - foot).dot(dir) / len).clamp(0.0, 1.0);
            let c = painted(p, n, shade(col, 0.7 + 0.5 * deep));
            [c[0], c[1], c[2], if tier == 0 { FROST } else { POLISH }]
        });
    }
    if tier == 0 {
        crust(mb, 71);
    }
}

/// Uncut: a lumpy frosted stone with its foot still in the rock, and one polished window.
fn rough(mb: &mut Mb, size: Vec3, col: Col, seed: u32) {
    let window = Vec3::new(0.25, 0.72, 0.65).normalize();
    let body: Vec<Vec3> = chiseled(Vec3::new(0.0, 0.05, 0.0), size, 17, seed)
        .into_iter()
        .map(|p| p - window * (p.dot(window) - 0.62).max(0.0))
        .collect();
    solid(mb, &body, 0.05, 1.25, &|_, n| {
        if n.dot(window) > 0.995 {
            let c = shade(col, 1.15);
            [c[0] + 0.05, c[1] + 0.05, c[2] + 0.05, POLISH]
        } else {
            let k = rnd((n.x * 40.0) as i32, (n.z * 40.0 + n.y * 13.0) as i32, seed);
            let c = shade(col, 0.55 + 0.35 * k);
            [c[0] + 0.05, c[1] + 0.05, c[2] + 0.05, FROST]
        }
    });
    crust(mb, seed);
}

/// The grey rock an uncut stone still sits in.
fn crust(mb: &mut Mb, seed: u32) {
    let stone = lin([0.50, 0.48, 0.47]);
    for (at, r, s) in [
        (Vec3::new(0.0, -0.58, 0.0), Vec3::new(0.78, 0.42, 0.74), 3),
        (Vec3::new(-0.52, -0.40, 0.30), Vec3::new(0.36, 0.40, 0.34), 8),
        (Vec3::new(0.48, -0.44, -0.34), Vec3::new(0.38, 0.34, 0.36), 5),
    ] {
        solid(mb, &chiseled(at, r, 12, seed + s), 0.05, 1.25, &|p, n| {
            let k = rnd((n.x * 40.0) as i32, (n.z * 40.0 + n.y * 13.0) as i32, seed + s);
            let c = shade(stone, 0.60 + 0.35 * k + 0.25 * (p.y + 0.8).clamp(0.0, 1.0));
            [c[0], c[1], c[2], ROCK]
        });
    }
}

/// Four claws from a small ring under the stone, up its back and over the edge.
fn claws(side: &dyn Fn(f32) -> f32) -> Mb {
    let white = |_: Vec3| [1.0, 1.0, 1.0, 1.0];
    let mut mb = Mb::default();
    hoop(&mut mb, 0.36, -0.66, 0.045, &white);
    for a in round(4, 0.5) {
        // The side is measured square to the facets; at a corner that is the corner itself.
        let r = side(a);
        let at = |k: f32, y: f32| Vec3::new(a.cos() * k * r, y, a.sin() * k * r);
        let bend = [(0.35, -0.68, 0.045), (0.56, -0.48, 0.045), (0.82, -0.23, 0.048), (1.04, -0.02, 0.052), (1.04, 0.09, 0.055), (0.94, 0.16, 0.050), (0.84, 0.21, 0.034)];
        tube(&mut mb, &bend.map(|(k, y, w)| (at(k, y), w)), 6, &white);
    }
    mb
}

// ---- Small pictures ----

/// The same light as `gem.wesl`, worked out here for the small pictures. Keep the two in step.
fn gleam(look: &StoneLook, p: Vec3, n: Vec3, turn: Quat, gemness: f32) -> Vec3 {
    let ease = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let light = |d: Vec3| {
        let d = (turn * d).normalize();
        let lamp = |x: f32, y: f32, z: f32, inner: f32, outer: f32| ease(outer, inner, d.dot(Vec3::new(x, y, z).normalize()));
        0.10 + 0.22 * ease(-0.2, 1.0, d.y)
            + 1.50 * lamp(-0.55, 0.75, 0.40, 0.93, 0.80)
            + 0.75 * lamp(0.75, 0.45, 0.45, 0.92, 0.80)
            + 0.80 * lamp(0.15, 0.55, -0.80, 0.90, 0.76)
            + 0.45 * lamp(-0.80, 0.10, -0.45, 0.95, 0.84)
            + 0.35 * lamp(0.20, -0.35, 0.90, 0.95, 0.80)
    };
    let far = |p: Vec3, d: Vec3| { let b = p.dot(d); let t = (-b + (b * b - p.dot(p) + 1.0).max(0.0).sqrt()).max(0.02); (p + d * t, t) };
    let facet = |q: Vec3| {
        let row = (q.normalize().y.clamp(-1.0, 1.0).asin() / (TAU / 4.0) * look.cut.y).floor();
        let half = 0.5 * row.rem_euclid(2.0);
        let side = (q.z.atan2(q.x) / TAU * look.cut.x + half).floor();
        let a = (side + 0.5 - half) / look.cut.x * TAU;
        let e = ((row + 0.5) / look.cut.y + 0.10 * (rnd(side as i32, row as i32, 9) - 0.5)) * TAU / 4.0;
        Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos())
    };
    let v = turn.inverse() * Vec3::Z;
    let body = look.color.truncate();
    let facing = n.dot(v).clamp(0.0, 1.0);
    let d0 = (-v).refract(n, 0.60);
    let (q1, t1) = far(p, d0);
    let f1 = facet(q1);
    let d1 = d0.reflect(f1);
    let (q2, t2) = far(q1, d1);
    let f2 = facet(q2);
    let d2 = d1.reflect(f2);
    let kept = 1.0 - 0.75 * ease(0.80, 0.95, d0.dot(f1));
    let k = look.cut.z;
    let back = Vec3::new(light(d2 + f2 * k), light(d2), light(d2 - f2 * k)) * kept;
    let deep = body.powf(0.55 + 0.75 * (t1 + 0.5 * t2));
    let mut c = deep * back * 2.0 + body * 0.17;
    c = c.lerp(body.lerp(Vec3::ONE, 0.55) * 1.2, ease(1.25, 1.85, back.max_element()) * 0.45);
    if look.color.w > 0.0 {
        let near = (p - d0 * p.dot(d0)).length_squared();
        let lit = look.color.w * (0.55 + 0.75 * back.x);
        c += lit * (3.4 * (-near * 27.0).exp() * look.heart.truncate() + 0.9 * (-near * 5.0).exp() * body);
    }
    let mirror = light((-v).reflect(n));
    let edge = 0.03 + 0.42 * (1.0 - facing).powi(4);
    c = c * (1.0 - edge) + Vec3::ONE.lerp(body, 0.35) * mirror * edge + 0.60 * ease(1.45, 1.78, mirror);
    let day = (0.5 + 0.5 * (turn * n).dot(Vec3::new(-0.45, 0.8, 0.35).normalize())).clamp(0.0, 1.0);
    let frost = body.lerp(Vec3::splat(0.75), 0.16) * (0.26 + 0.92 * day * day) + 0.10 * (1.0 - facing).powi(2);
    frost.lerp(c, ease(0.55, 0.95, gemness))
}

/// A small picture of a gem at a quality, `size` pixels square, turned so its outline shows.
pub fn picture(name: &str, rgb: [f32; 3], tier: usize, size: usize) -> Vec<u8> {
    let (col, tier) = (lin(rgb), tier.min(TIERS - 1));
    let look = look(name, tier, col);
    let c = cut(name, tier, col);
    let turn = Quat::from_rotation_x(if tier == 0 || name == "Amethyst" { 0.45 } else { 1.12 }) * Quat::from_rotation_y(PI / 2.0 - 0.12);
    let gold = Vec3::new(1.0, 0.56, 0.12);
    let sun = Vec3::new(-0.5, 0.65, 0.6).normalize();
    let parts = c.stone.corners().map(|t| (false, t)).chain(c.claws.iter().flat_map(|m| m.corners().map(|t| (true, t))));
    let tris = parts.map(|(metal, (p, n, c))| (metal, p.map(|q| turn * q), n.map(|q| turn * q), c))
        // Only the side that shows: working out the light is the slow part.
        .filter(|(_, p, _, _)| (p[1] - p[0]).cross(p[2] - p[0]).z > 0.0)
        .collect();
    crate::towers::draw(tris, size, |&metal, at, n, base| {
        let day = 0.45 + 0.95 * n.dot(sun).max(0.0);
        let lit = if metal {
            gold * (day * 0.8 + 1.2 * n.dot((sun + Vec3::Z).normalize()).max(0.0).powf(14.0))
        } else if base.w < 0.25 {
            base.truncate() * day
        } else {
            gleam(&look, turn.inverse() * at, turn.inverse() * n, turn, base.w)
        };
        (lit, 1.0)
    })
}

// ---- Putting them on the board ----

struct Ready {
    lean: f32,
    mesh: Handle<Mesh>,
    claws: Option<Handle<Mesh>>,
    /// Which of the material's looks it has.
    tag: MeshTag,
}

/// The finished stones, made once.
pub struct Kit {
    ready: HashMap<(usize, usize), Ready>,
    /// One material for all of them, so they are drawn together.
    fine: Handle<GemMaterial>,
    plain: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
    /// Low quality: painted facets instead of the shader.
    pub low: bool,
}

/// A stone on the board: a change of graphics quality swaps its material.
#[derive(Component)]
pub struct Skin;

impl Kit {
    /// `gems`: each gem's name and color.
    pub fn new<'a>(gems: impl Iterator<Item = (&'a str, [f32; 3])>, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, fine: &mut Assets<GemMaterial>) -> Kit {
        let mut ready = HashMap::new();
        let mut looks = [StoneLook::default(); LOOKS];
        for (n, (name, rgb)) in gems.enumerate() {
            let col = lin(rgb);
            for tier in 0..TIERS {
                let c = cut(name, tier, col);
                let tag = (n * TIERS + tier).min(LOOKS - 1);
                looks[tag] = look(name, tier, col);
                ready.insert((n, tier), Ready {
                    lean: lean(name, tier),
                    mesh: meshes.add(c.stone.build()),
                    claws: c.claws.map(|m| meshes.add(m.build())),
                    tag: MeshTag::new(tag as u32),
                });
            }
        }
        Kit {
            ready,
            fine: fine.add(GemMaterial {
                base: StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.25, ..default() },
                extension: Stone { looks },
            }),
            plain: mats.add(StandardMaterial { perceptual_roughness: 0.18, reflectance: 0.5, ..default() }),
            gold: mats.add(StandardMaterial { base_color: Color::srgb(1.0, 0.78, 0.34), metallic: 0.85, perceptual_roughness: 0.3, ..default() }),
            low: false,
        }
    }

    /// Adds the stone to a tower's root: a turning, bobbing `holder` of radius `size`.
    pub fn spawn(&self, p: &mut ChildSpawnerCommands, gem: usize, tier: usize, size: f32, y: f32, holder: impl Bundle) -> Option<Entity> {
        let tier = tier.min(TIERS - 1);
        let r = self.ready.get(&(gem, tier))?;
        let at = Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::splat(size)).with_rotation(Quat::from_rotation_x(r.lean));
        let mut stone = p.spawn((Mesh3d(r.mesh.clone()), at, holder));
        self.dress(&mut stone, r);
        if let Some(c) = &r.claws {
            stone.with_child((Mesh3d(c.clone()), MeshMaterial3d(self.gold.clone())));
        }
        let id = stone.id();
        // Radiant: three small stones circle the big one.
        if tier == TIERS - 1 {
            p.spawn((Transform::from_xyz(0.0, y + size * ORBIT_UP, 0.0), Visibility::default(), Spin(1.3))).with_children(|o| {
                for a in round(3, 0.0) {
                    let mut small = o.spawn((
                        Mesh3d(r.mesh.clone()),
                        Transform::from_xyz(a.cos() * ORBIT, 0.0, a.sin() * ORBIT).with_scale(Vec3::splat(0.075)).with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_z(-0.9)),
                        NotShadowCaster,
                    ));
                    self.dress(&mut small, r);
                }
            });
        }
        Some(id)
    }

    fn dress(&self, e: &mut EntityCommands, r: &Ready) {
        e.insert((Skin, r.tag.clone()));
        if self.low {
            e.insert(MeshMaterial3d(self.plain.clone()));
        } else {
            e.insert(MeshMaterial3d(self.fine.clone()));
        }
    }
}

/// How far out the small stones circle, and how high above the big one's middle (in its size).
const ORBIT: f32 = 0.40;
const ORBIT_UP: f32 = 0.85;

/// Swaps every stone's material when the graphics quality crosses Low.
pub fn reskin(mut commands: Commands, sim: Res<crate::Sim>, mut gfx: ResMut<crate::view::Gfx>, stones: Query<Entity, With<Skin>>) {
    let low = sim.save.settings.quality == facet_core::save::Quality::Low;
    if gfx.gem_kit.low == low {
        return;
    }
    gfx.gem_kit.low = low;
    for e in &stones {
        let mut e = commands.entity(e);
        if low {
            e.remove::<MeshMaterial3d<GemMaterial>>().insert(MeshMaterial3d(gfx.gem_kit.plain.clone()));
        } else {
            e.remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(gfx.gem_kit.fine.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 6] = ["Ruby", "Sapphire", "Emerald", "Topaz", "Amethyst", "Diamond"];

    fn each(f: impl Fn(&str, usize, &Cut)) {
        for name in NAMES {
            for tier in 0..TIERS {
                f(name, tier, &cut(name, tier, [0.8, 0.03, 0.05, 1.0]));
            }
        }
    }

    #[test]
    fn stones_have_no_holes() {
        each(|name, tier, c| {
            for mb in std::iter::once(&c.stone).chain(&c.claws) {
                assert_eq!(crate::towers::open_edges(mb), 0, "{name} {tier}");
            }
        });
    }

    #[test]
    fn stones_stay_light() {
        each(|name, tier, c| {
            let n = c.stone.triangles().count();
            println!("{name} {tier}: {n} triangles, {} for claws", c.claws.as_ref().map_or(0, |m| m.triangles().count()));
            assert!((60..=1_500).contains(&n), "{name} {tier}: {n}");
        });
    }

    /// A stone turns within its own cell at every quality.
    #[test]
    fn stones_stay_on_their_cell() {
        each(|name, tier, c| {
            let size = crate::view::gem_size(tier);
            let lean = Quat::from_rotation_x(lean(name, tier));
            for mb in std::iter::once(&c.stone).chain(&c.claws) {
                let reach = mb.triangles().flatten().map(|p| (lean * p * size).xz().length()).fold(0.0, f32::max);
                assert!(reach < 0.60, "{name} {tier} reaches {reach}");
            }
        });
        assert!(ORBIT + 0.08 < 0.5);
    }

    /// Each quality has clearly more facets than the one before (Radiant shares Brilliant's cut).
    #[test]
    fn better_stones_have_more_facets() {
        for name in NAMES {
            // Flat faces, told apart by which way they look and how far out they lie.
            let n: Vec<usize> = (1..4)
                .map(|t| {
                    let faces: std::collections::HashSet<_> = cut(name, t, [1.0; 4]).stone.triangles().filter_map(|[a, b, c]| {
                        let n = (b - a).cross(c - a);
                        // Slivers have no clear direction.
                        (n.length() > 1e-3).then(|| n.normalize()).map(|n| (n.extend(n.dot(a)) * 12.0).round().as_ivec4())
                    }).collect();
                    faces.len()
                })
                .collect();
            println!("{name}: {n:?} facets");
            assert!(n[1] as f32 > n[0] as f32 * 1.3 && n[2] as f32 > n[1] as f32 * 1.15, "{name}: {n:?}");
        }
    }

    /// The picture on the panel tells gems and qualities apart, even without their colors.
    #[test]
    fn no_two_gems_share_a_picture() {
        let grey = |name: &str, tier| -> Vec<u8> { picture(name, [0.6; 3], tier, 32) };
        let start = std::time::Instant::now();
        picture("Ruby", [0.9, 0.2, 0.3], 3, 96);
        println!("one picture takes {:?}", start.elapsed());
        let all: Vec<(String, Vec<u8>)> = NAMES.iter().flat_map(|n| (0..TIERS).map(move |t| (format!("{n} {t}"), grey(n, t)))).collect();
        for (i, (name, a)) in all.iter().enumerate() {
            assert!(a.chunks(4).filter(|p| p[3] > 128).count() > 32 * 32 / 6, "{name} is mostly empty");
            for (other, b) in &all[..i] {
                let apart = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as usize).sum::<usize>() / (32 * 32);
                assert!(apart > 8, "{name} and {other} look alike: {apart}");
            }
        }
    }
}
