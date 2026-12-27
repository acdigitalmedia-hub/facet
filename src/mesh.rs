//! Procedural low-poly meshes: gems, pedestals, boulders, trees, creatures.
//! Everything is flat shaded (each triangle has its own normal) so facets catch the light,
//! and colored per vertex so one material can serve many props.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::solid;

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

/// Deterministic pseudo-random number in [0, 1).
pub fn rnd(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xffff) as f32 / 65536.0
}

/// sRGB color to the linear RGBA that vertex colors use.
pub fn lin(c: [f32; 3]) -> [f32; 4] {
    Color::srgb(c[0], c[1], c[2]).to_linear().to_f32_array()
}

pub fn shade(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

pub fn mixc(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// Repeats of the ground's painted texture per world unit.
pub const GROUND_UV: f32 = 0.2;

/// Flat-shaded triangle soup builder.
#[derive(Default)]
pub struct Mb {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl Mb {
    /// Adds a copy of `other`, moved and turned.
    pub fn add(&mut self, other: &Mb, at: Transform) {
        self.p.extend(other.p.iter().map(|&p| at.transform_point(p.into()).to_array()));
        self.n.extend(other.n.iter().map(|&n| (at.rotation * Vec3::from(n)).to_array()));
        self.c.extend(&other.c);
    }

    /// Each triangle's corners, normals and colors.
    pub fn corners(&self) -> impl Iterator<Item = ([Vec3; 3], [Vec3; 3], [[f32; 4]; 3])> {
        (0..self.p.len() / 3).map(|t| {
            let i = [t * 3, t * 3 + 1, t * 3 + 2];
            (i.map(|k| self.p[k].into()), i.map(|k| self.n[k].into()), i.map(|k| self.c[k]))
        })
    }

    pub fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        self.p.chunks_exact(3).map(|t| [Vec3::from(t[0]), Vec3::from(t[1]), Vec3::from(t[2])])
    }

    /// Triangle with its own normal and color at each corner.
    pub fn tri_n(&mut self, p: [Vec3; 3], n: [Vec3; 3], c: [[f32; 4]; 3]) {
        for i in 0..3 {
            self.p.push(p[i].to_array());
            self.n.push(n[i].normalize_or(Vec3::Y).to_array());
            self.c.push(c[i]);
        }
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        for v in [a, b, c] {
            self.p.push(v.to_array());
            self.n.push(n.to_array());
            self.c.push(col);
        }
    }

    /// Triangle wound so it faces away from `center` (for convex or star-shaped solids).
    pub fn tri_out(&mut self, a: Vec3, b: Vec3, c: Vec3, center: Vec3, col: [f32; 4]) {
        let n = (b - a).cross(c - a);
        if n.dot((a + b + c) / 3.0 - center) < 0.0 {
            self.tri(a, c, b, col);
        } else {
            self.tri(a, b, c, col);
        }
    }

    pub fn quad_out(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, center: Vec3, col: [f32; 4]) {
        self.tri_out(a, b, c, center, col);
        self.tri_out(a, c, d, center, col);
    }

    /// Triangle that faces the given direction.
    pub fn tri_facing(&mut self, a: Vec3, b: Vec3, c: Vec3, dir: Vec3, col: [f32; 4]) {
        let n = (b - a).cross(c - a);
        if n.dot(dir) < 0.0 {
            self.tri(a, c, b, col);
        } else {
            self.tri(a, b, c, col);
        }
    }

    pub fn build(self) -> Mesh {
        // The painted texture is projected along each triangle's main axis.
        let mut uv = Vec::with_capacity(self.p.len());
        for t in self.p.chunks_exact(3) {
            let v = [Vec3::from(t[0]), Vec3::from(t[1]), Vec3::from(t[2])];
            let n = (v[1] - v[0]).cross(v[2] - v[0]).abs();
            uv.extend(v.map(|q| if n.y >= n.x && n.y >= n.z { [q.x, q.z] } else if n.x >= n.z { [q.z, q.y] } else { [q.x, q.y] }));
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    }

    /// A tapered n-sided prism from `a` to `b` (trunks, crystals, legs). `tip` > 0 adds a
    /// pyramid point beyond `b`.
    #[allow(clippy::too_many_arguments)]
    pub fn prism(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: usize, tip: f32, col: [f32; 4], seed: u32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let side = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = axis.cross(side).normalize();
        let v = axis.cross(u);
        let center = (a + b) / 2.0;
        let ring = |c: Vec3, r: f32, i: usize| {
            let t = i as f32 / sides as f32 * TAU;
            c + (u * t.cos() + v * t.sin()) * r
        };
        let apex = b + axis * tip;
        for i in 0..sides {
            let j = (i + 1) % sides;
            let k = 0.8 + 0.35 * rnd(i as i32, 7, seed);
            let (a0, a1, b0, b1) = (ring(a, r0, i), ring(a, r0, j), ring(b, r1, i), ring(b, r1, j));
            self.quad_out(a0, a1, b1, b0, center, shade(col, k));
            if tip > 0.0 {
                self.tri_out(b0, b1, apex, center, shade(col, k * 1.1));
            } else {
                self.tri_out(b0, b1, b, center, shade(col, k * 1.05));
            }
            self.tri_out(a0, a1, a, center, shade(col, 0.6));
        }
    }

    /// A lumpy low-poly blob (boulders, canopies, creature bodies).
    pub fn blob(&mut self, c: Vec3, r: Vec3, lump: f32, col: [f32; 4], seed: u32) {
        let (verts, faces) = icosphere(1);
        let pts: Vec<Vec3> = verts
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let k = 1.0 + lump * (rnd(i as i32, 3, seed) - 0.5) * 2.0;
                c + *v * r * k
            })
            .collect();
        for (fi, f) in faces.iter().enumerate() {
            let k = 0.82 + 0.3 * rnd(fi as i32, 11, seed);
            // Faces pointing up are lit by the sky; darken the undersides a little.
            let up = ((verts[f[0]] + verts[f[1]] + verts[f[2]]).normalize().y * 0.5 + 0.5) * 0.25 + 0.8;
            self.tri_out(pts[f[0]], pts[f[1]], pts[f[2]], c, shade(col, k * up));
        }
    }
}

/// Unit icosphere (vertices, triangle indices).
pub fn icosphere(subdiv: usize) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<Vec3> = [
        (-1.0, t, 0.0), (1.0, t, 0.0), (-1.0, -t, 0.0), (1.0, -t, 0.0),
        (0.0, -1.0, t), (0.0, 1.0, t), (0.0, -1.0, -t), (0.0, 1.0, -t),
        (t, 0.0, -1.0), (t, 0.0, 1.0), (-t, 0.0, -1.0), (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut f: Vec<[usize; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2],
        [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5],
        [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    for _ in 0..subdiv {
        let mut cache = std::collections::HashMap::new();
        let mut mid = |a: usize, b: usize, v: &mut Vec<Vec3>| {
            *cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
                v.push(((v[a] + v[b]) / 2.0).normalize());
                v.len() - 1
            })
        };
        let mut nf = Vec::new();
        for [a, b, c] in f {
            let ab = mid(a, b, &mut v);
            let bc = mid(b, c, &mut v);
            let ca = mid(c, a, &mut v);
            nf.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = nf;
    }
    (v, f)
}

/// The floating crystal of a special tower: a long hexagonal bipyramid with shards.
pub fn special_crystal() -> Mesh {
    let mut mb = Mb::default();
    let white = [1.0, 1.0, 1.0, 1.0];
    let c = Vec3::ZERO;
    let top = Vec3::new(0.0, 1.0, 0.0);
    let bot = Vec3::new(0.0, -0.75, 0.0);
    let ring: Vec<Vec3> = (0..6).map(|i| {
        let t = i as f32 / 6.0 * TAU;
        Vec3::new(t.cos() * 0.38, 0.05, t.sin() * 0.38)
    }).collect();
    let ring2: Vec<Vec3> = ring.iter().map(|p| *p + Vec3::Y * 0.35).collect();
    for i in 0..6 {
        let j = (i + 1) % 6;
        let k = 0.75 + 0.45 * rnd(i as i32, 1, 9);
        mb.quad_out(ring[i], ring[j], ring2[j], ring2[i], c, shade(white, k));
        mb.tri_out(ring2[i], ring2[j], top, c, shade(white, k * 1.1));
        mb.tri_out(ring[i], ring[j], bot, c, shade(white, k * 0.85));
    }
    mb.build()
}

pub fn shard() -> Mesh {
    let mut mb = Mb::default();
    mb.prism(Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.0, 0.3, 0.0), 0.16, 0.14, 5, 0.3, [1.0; 4], 77);
    mb.build()
}

// ---------------------------------------------------------------------------------------------
// Stonework

fn ring_pts(r: f32, y: f32, sides: usize, rot: f32) -> Vec<Vec3> {
    (0..sides).map(|i| {
        let t = i as f32 / sides as f32 * TAU + rot;
        Vec3::new(t.cos() * r, y, t.sin() * r)
    }).collect()
}

/// Stacked octagonal frustums: [(radius, y)] from bottom to top, capped.
fn stack(mb: &mut Mb, profile: &[(f32, f32)], sides: usize, col: [f32; 4], seed: u32) {
    let rot = PI / sides as f32;
    let rings: Vec<Vec<Vec3>> = profile.iter().map(|&(r, y)| ring_pts(r, y, sides, rot)).collect();
    let center = Vec3::new(0.0, profile[0].1 - 10.0, 0.0);
    for l in 0..rings.len() - 1 {
        for i in 0..sides {
            let j = (i + 1) % sides;
            let k = 0.78 + 0.3 * rnd(i as i32, l as i32, seed);
            let (a, b, c, d) = (rings[l][i], rings[l][j], rings[l + 1][j], rings[l + 1][i]);
            // Each face gets its own outward direction (the profile isn't convex).
            let mid = (a + b) / 2.0;
            let out = Vec3::new(mid.x, 0.0, mid.z) + Vec3::Y * (profile[l].0 - profile[l + 1].0).max(0.0) * 4.0;
            mb.tri_facing(a, b, c, out, shade(col, k));
            mb.tri_facing(a, c, d, out, shade(col, k));
        }
    }
    let _ = center;
    let top = rings.last().unwrap();
    let y = profile.last().unwrap().1;
    for i in 0..sides {
        let j = (i + 1) % sides;
        mb.tri_facing(top[i], top[j], Vec3::new(0.0, y, 0.0), Vec3::Y, shade(col, 1.02 - 0.06 * rnd(i as i32, 99, seed)));
    }
}

/// A gem tower's stone pedestal. Top surface at y = 0.24.
pub fn pedestal() -> Mesh {
    let mut mb = Mb::default();
    let stone = lin([0.55, 0.52, 0.48]);
    stack(&mut mb, &[(0.47, -0.05), (0.47, 0.05), (0.42, 0.08), (0.36, 0.1), (0.36, 0.2), (0.32, 0.24)], 8, stone, 3);
    mb.build()
}

/// The metal band on a pedestal; its material shows the tier.
pub fn rim() -> Mesh {
    let mut mb = Mb::default();
    let white = [1.0; 4];
    let sides = 8;
    let rot = PI / sides as f32;
    let (lo, hi, ro, ri) = (0.17, 0.215, 0.385, 0.3);
    let ob = ring_pts(ro, lo, sides, rot);
    let ot = ring_pts(ro, hi, sides, rot);
    let it = ring_pts(ri, hi + 0.01, sides, rot);
    for i in 0..sides {
        let j = (i + 1) % sides;
        let out = Vec3::new(ob[i].x + ob[j].x, 0.0, ob[i].z + ob[j].z);
        mb.tri_facing(ob[i], ob[j], ot[j], out, white);
        mb.tri_facing(ob[i], ot[j], ot[i], out, white);
        mb.tri_facing(ot[i], ot[j], it[j], Vec3::Y, white);
        mb.tri_facing(ot[i], it[j], it[i], Vec3::Y, white);
    }
    mb.build()
}

/// A special tower's taller, ornate base. Top at y = 0.42.
pub fn special_base() -> Mesh {
    let mut mb = Mb::default();
    let stone = lin([0.36, 0.34, 0.38]);
    stack(&mut mb, &[(0.49, -0.05), (0.49, 0.07), (0.43, 0.1), (0.3, 0.16), (0.27, 0.34), (0.37, 0.38), (0.37, 0.42), (0.3, 0.44)], 6, stone, 5);
    // Four small horns of stone around the top.
    for i in 0..3 {
        let t = i as f32 / 3.0 * TAU + 0.5;
        let p = Vec3::new(t.cos() * 0.33, 0.4, t.sin() * 0.33);
        mb.prism(p, p + Vec3::new(t.cos() * 0.05, 0.16, t.sin() * 0.05), 0.06, 0.04, 4, 0.08, shade(stone, 0.9), 40 + i);
    }
    mb.build()
}

/// A lumpy boulder (the rocks left by unkept gems, cliff stones).
pub fn boulder(seed: u32, col: [f32; 3], cap: [f32; 3]) -> Mesh {
    let mut mb = Mb::default();
    let (c, cap) = (lin(col), lin(cap));
    solid::rock(&mut mb, Vec3::new(0.0, 0.16, 0.0), Vec3::new(0.40, 0.35, 0.38), c, cap, 0.75, seed);
    // A smaller stone leaning on it.
    let a = rnd(1, 1, seed) * TAU;
    solid::rock(&mut mb, Vec3::new(a.cos() * 0.32, 0.07, a.sin() * 0.32), Vec3::new(0.19, 0.16, 0.18), shade(c, 0.95), cap, 0.4, seed + 7);
    mb.build()
}

/// A standing stone for checkpoint circles.
pub fn standing_stone(seed: u32) -> Mesh {
    let mut mb = Mb::default();
    mb.prism(Vec3::ZERO, Vec3::new(0.0, 0.42, 0.0), 0.08, 0.06, 5, 0.06, lin([0.55, 0.53, 0.5]), seed);
    mb.build()
}

/// A flat annulus (portal swirls, rune circles), facing up.
pub fn annulus(r_in: f32, r_out: f32, segments: usize, gaps: bool) -> Mesh {
    let mut mb = Mb::default();
    for i in 0..segments {
        if gaps && i % 3 == 2 {
            continue;
        }
        let a = i as f32 / segments as f32 * TAU;
        let b = (i + 1) as f32 / segments as f32 * TAU;
        let p = |r: f32, t: f32| Vec3::new(t.cos() * r, 0.0, t.sin() * r);
        mb.tri_facing(p(r_in, a), p(r_out, a), p(r_out, b), Vec3::Y, [1.0; 4]);
        mb.tri_facing(p(r_in, a), p(r_out, b), p(r_in, b), Vec3::Y, [1.0; 4]);
    }
    mb.build()
}

// ---------------------------------------------------------------------------------------------
// Vegetation

#[derive(Clone, Copy)]
pub enum TreeKind {
    Broadleaf([f32; 3]),
    Pine { snowy: bool },
    Dead,
    Reeds,
    /// The desert's: a ribbed trunk with arms.
    Cactus,
    Palm,
    /// A pillar of rock.
    Spire([f32; 3]),
    /// The cave's: crystals that give light (see `TreeKind::glows`), and giant mushrooms.
    Crystal([f32; 3]),
    Mushroom([f32; 3]),
}

impl TreeKind {
    /// Drawn with its own light rather than the sun's.
    pub fn glows(self) -> bool {
        matches!(self, TreeKind::Crystal(_))
    }
}

/// A ribbed length of cactus from `a` to `b`, rounded off at the end.
fn cactus_limb(mb: &mut Mb, a: Vec3, b: Vec3, r: f32, seed: u32) {
    let green = lin([0.33, 0.47, 0.27]);
    mb.prism(a, b, r, r * 0.92, 7, r * 0.55, green, seed);
    // Pale ribs along it.
    let axis = (b - a).normalize_or(Vec3::Y);
    let side = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let (u, v) = (axis.cross(side).normalize(), axis.cross(axis.cross(side).normalize()));
    for i in 0..7 {
        let t = i as f32 / 7.0 * TAU;
        let out = (u * t.cos() + v * t.sin()) * r;
        mb.prism(a + out, b + out * 0.92, r * 0.13, r * 0.11, 3, 0.0, lin([0.52, 0.62, 0.38]), seed + 9);
    }
}

pub fn tree(kind: TreeKind, seed: u32) -> Mesh {
    let mut mb = Mb::default();
    let bark = lin([0.33, 0.24, 0.16]);
    let s = 0.8 + 0.5 * rnd(0, 0, seed);
    match kind {
        TreeKind::Broadleaf(leaf) => {
            let h = 1.1 * s;
            mb.prism(Vec3::ZERO, Vec3::new(0.0, h, 0.0), 0.12 * s, 0.08 * s, 5, 0.0, bark, seed);
            let leaf = lin(leaf);
            for i in 0..4 {
                let a = rnd(i, 1, seed) * TAU;
                let d = if i == 0 { 0.0 } else { 0.35 * s };
                let c = Vec3::new(a.cos() * d, h + 0.2 * s + rnd(i, 2, seed) * 0.4 * s, a.sin() * d);
                let r = (0.55 - 0.08 * i as f32) * s;
                let tint = 0.85 + 0.3 * rnd(i, 3, seed);
                solid::leaves(&mut mb, c, Vec3::new(r, r * 0.85, r) * 1.12, shade(leaf, tint), if i == 0 { 13 } else { 10 }, seed * 7 + i as u32);
            }
        }
        TreeKind::Pine { snowy } => {
            let h = 2.0 * s;
            mb.prism(Vec3::ZERO, Vec3::new(0.0, 0.5 * s, 0.0), 0.1 * s, 0.08 * s, 5, 0.0, bark, seed);
            let needles = lin(if snowy { [0.18, 0.3, 0.26] } else { [0.16, 0.32, 0.18] });
            let snow = lin([0.92, 0.95, 1.0]);
            for l in 0..3 {
                let y0 = 0.35 * s + l as f32 * 0.45 * s;
                let r = (0.75 - l as f32 * 0.18) * s;
                let tip = (h - y0).min(0.9 * s);
                let sides = 7;
                let apex = Vec3::new(0.0, y0 + tip, 0.0);
                let c = Vec3::new(0.0, y0 + tip * 0.3, 0.0);
                for i in 0..sides {
                    let a = i as f32 / sides as f32 * TAU;
                    let b = (i + 1) as f32 / sides as f32 * TAU;
                    let p = |t: f32| Vec3::new(t.cos() * r, y0, t.sin() * r);
                    let k = 0.8 + 0.3 * rnd(i, l, seed);
                    let col = if snowy && (l == 2 || (i + l) % 3 == 0) { mixc(needles, snow, 0.75) } else { needles };
                    mb.tri_out(p(a), p(b), apex, c, shade(col, k));
                    mb.tri_facing(p(a), p(b), Vec3::new(0.0, y0, 0.0), Vec3::NEG_Y, shade(needles, 0.5));
                }
            }
        }
        TreeKind::Dead => {
            let h = 1.4 * s;
            let dark = lin([0.16, 0.13, 0.12]);
            mb.prism(Vec3::ZERO, Vec3::new(0.05, h, 0.0), 0.1 * s, 0.03 * s, 5, 0.0, dark, seed);
            for i in 0..4 {
                let a = rnd(i, 5, seed) * TAU;
                let y = h * (0.45 + 0.13 * i as f32);
                let from = Vec3::new(0.0, y, 0.0);
                let to = from + Vec3::new(a.cos() * 0.5 * s, 0.35 * s, a.sin() * 0.5 * s);
                mb.prism(from, to, 0.04 * s, 0.015 * s, 4, 0.0, dark, seed + i as u32);
            }
        }
        TreeKind::Reeds => {
            let green = lin([0.38, 0.45, 0.22]);
            let brown = lin([0.45, 0.33, 0.18]);
            for i in 0..9 {
                let a = rnd(i, 1, seed) * TAU;
                let d = rnd(i, 2, seed) * 0.3;
                let base = Vec3::new(a.cos() * d, 0.0, a.sin() * d);
                let top = base + Vec3::new(a.cos() * 0.12, (0.6 + rnd(i, 3, seed) * 0.5) * s, a.sin() * 0.12);
                mb.prism(base, top, 0.025, 0.01, 3, 0.0, green, seed + i as u32);
                if i % 3 == 0 {
                    mb.prism(top - Vec3::Y * 0.18, top, 0.04, 0.035, 4, 0.03, brown, seed + 50 + i as u32);
                }
            }
        }
        TreeKind::Cactus => {
            let h = 1.25 * s;
            let r = 0.17 * s;
            cactus_limb(&mut mb, Vec3::NEG_Y * 0.05, Vec3::Y * h, r, seed);
            let turn = rnd(0, 6, seed) * TAU;
            for i in 0..1 + (rnd(1, 6, seed) * 2.6) as i32 {
                let a = turn + i as f32 * (2.3 + rnd(i, 7, seed));
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let from = Vec3::Y * h * (0.38 + 0.2 * rnd(i, 8, seed));
                let elbow = from + out * 0.42 * s;
                cactus_limb(&mut mb, from, elbow, r * 0.62, seed + 20 + i as u32);
                cactus_limb(&mut mb, elbow - Vec3::Y * r * 0.4, elbow + Vec3::Y * (0.35 + 0.25 * rnd(i, 9, seed)) * s, r * 0.66, seed + 30 + i as u32);
            }
        }
        TreeKind::Palm => {
            // A leaning trunk in rings, then a crown of drooping fronds.
            let bark = lin([0.47, 0.35, 0.23]);
            let lean = Vec3::new(0.32 * s, 0.0, 0.12 * s);
            let on = |t: f32| lean * t * t + Vec3::Y * 1.9 * s * t;
            for k in 0..6 {
                let (t0, t1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                mb.prism(on(t0), on(t1), (0.12 - 0.045 * t0) * s, (0.10 - 0.045 * t0) * s, 6, 0.0, shade(bark, 0.9 + 0.2 * rnd(k, 3, seed)), seed + k as u32);
            }
            let top = on(1.0);
            let green = lin([0.36, 0.50, 0.20]);
            for k in 0..9 {
                let a = (k as f32 + 0.5 * rnd(k, 4, seed)) / 9.0 * TAU;
                let (out, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
                let long = (0.85 + 0.3 * rnd(k, 5, seed)) * s;
                let rib = |t: f32| top + out * long * t + Vec3::Y * long * (0.42 * t - 0.85 * t * t);
                let wide = |t: f32| 0.17 * s * (t * 3.0).min(1.0) * (1.05 - t);
                for j in 0..4 {
                    let (t0, t1) = (j as f32 / 4.0, (j + 1) as f32 / 4.0);
                    let c = shade(green, 0.72 + 0.12 * j as f32 + 0.16 * rnd(k, 6, seed));
                    for d in [-1.0, 1.0] {
                        let edge = |t: f32| rib(t) + side * d * wide(t) - Vec3::Y * wide(t) * 0.55;
                        // Both faces: from below it is a dark leaf.
                        for (dir, k) in [(Vec3::Y, 1.0), (Vec3::NEG_Y, 0.55)] {
                            mb.tri_facing(rib(t0), rib(t1), edge(t1), dir, shade(c, k));
                            mb.tri_facing(rib(t0), edge(t1), edge(t0), dir, shade(c, k));
                        }
                    }
                }
            }
        }
        TreeKind::Spire(rock) => {
            // Stacked, narrowing stones.
            let (c, cap) = (lin(rock), shade(lin(rock), 1.35));
            let mut y = 0.0;
            let mut r = 0.46 * s;
            for k in 0..3 {
                let h = r * (1.7 + 0.8 * rnd(k, 2, seed));
                let off = Vec3::new(rnd(k, 3, seed) - 0.5, 0.0, rnd(k, 4, seed) - 0.5) * r * 0.35;
                solid::rock(&mut mb, off + Vec3::Y * (y + h * 0.4), Vec3::new(r, h * 0.75, r * 0.9), shade(c, 0.9 + 0.12 * k as f32), cap, 0.5, seed * 5 + k as u32);
                y += h * 0.78;
                r *= 0.66;
            }
        }
        TreeKind::Crystal(col) => {
            // Shards leaning out of one foot. Lit by themselves: brighter towards the tip.
            let c = lin(col);
            for k in 0..5 {
                let a = (k as f32 + rnd(k, 1, seed)) / 4.0 * TAU;
                let tilt = if k == 0 { 0.1 } else { 0.3 + 0.35 * rnd(k, 2, seed) };
                let dir = Vec3::new(a.cos() * tilt, 1.0, a.sin() * tilt).normalize();
                let (long, r) = if k == 0 { (1.25 * s, 0.17 * s) } else { ((0.45 + 0.4 * rnd(k, 3, seed)) * s, 0.11 * s) };
                let foot = Vec3::new(a.cos(), 0.0, a.sin()) * if k == 0 { 0.0 } else { 0.15 * s } - Vec3::Y * 0.05;
                let mid = foot + dir * long * 0.55;
                mb.prism(foot, mid, r * 0.75, r, 6, 0.0, shade(c, 0.42), seed + k as u32);
                mb.prism(mid, foot + dir * long * 0.8, r, r * 0.92, 6, r * 1.6, shade(c, 0.95), seed + 10 + k as u32);
            }
        }
        TreeKind::Mushroom(cap) => {
            let c = lin(cap);
            for k in 0..3 {
                let a = rnd(k, 1, seed) * TAU;
                let size = if k == 0 { s } else { (0.3 + 0.25 * rnd(k, 2, seed)) * s };
                let foot = Vec3::new(a.cos(), 0.0, a.sin()) * if k == 0 { 0.0 } else { 0.42 * s };
                let top = foot + Vec3::Y * 0.95 * size + Vec3::new(a.cos(), 0.0, a.sin()) * 0.08 * size;
                mb.prism(foot, top, 0.12 * size, 0.08 * size, 6, 0.0, lin([0.62, 0.62, 0.68]), seed + k as u32);
                // The cap: a low dome over a pale underside.
                let ring = |r: f32, y: f32, i: usize| { let t = i as f32 / 9.0 * TAU; top + Vec3::new(t.cos() * r, y, t.sin() * r) * size };
                for i in 0..9 {
                    let j = i + 1;
                    let k = 0.85 + 0.25 * rnd(i as i32, 3, seed);
                    mb.tri_out(ring(0.52, -0.05, i), ring(0.52, -0.05, j), top + Vec3::Y * 0.02 * size, top + Vec3::Y * 0.1 * size, shade(lin([0.50, 0.62, 0.66]), k));
                    mb.quad_out(ring(0.52, -0.05, i), ring(0.52, -0.05, j), ring(0.36, 0.20, j), ring(0.36, 0.20, i), top, shade(c, k * 0.85));
                    mb.tri_out(ring(0.36, 0.20, i), ring(0.36, 0.20, j), top + Vec3::Y * 0.32 * size, top, shade(c, k * 1.15));
                }
            }
        }
    }
    mb.build()
}

/// A tree far beyond the board, in the mist: a few dozen triangles.
pub fn far_tree(kind: TreeKind, seed: u32) -> Mesh {
    let s = 0.8 + 0.5 * rnd(0, 0, seed);
    let bark = lin([0.28, 0.22, 0.17]);
    let mut mb = Mb::default();
    match kind {
        TreeKind::Broadleaf(leaf) => {
            mb.prism(Vec3::ZERO, Vec3::Y * 1.1 * s, 0.12 * s, 0.09 * s, 4, 0.0, bark, seed);
            solid::leaves(&mut mb, Vec3::Y * 1.45 * s, Vec3::new(0.82, 0.72, 0.82) * s, lin(leaf), 11, seed);
        }
        TreeKind::Pine { snowy } => {
            let col = lin(if snowy { [0.20, 0.33, 0.28] } else { [0.16, 0.32, 0.18] });
            let top = if snowy { lin([0.86, 0.90, 0.95]) } else { shade(col, 1.15) };
            mb.prism(Vec3::Y * 0.3 * s, Vec3::Y * 0.31 * s, 0.75 * s, 0.75 * s, 6, 1.0 * s, col, seed);
            mb.prism(Vec3::Y * 1.0 * s, Vec3::Y * 1.01 * s, 0.56 * s, 0.56 * s, 6, 1.0 * s, top, seed + 1);
        }
        TreeKind::Dead | TreeKind::Reeds => return tree(TreeKind::Dead, seed),
        TreeKind::Cactus => {
            let col = lin([0.33, 0.47, 0.27]);
            mb.prism(Vec3::ZERO, Vec3::Y * 1.25 * s, 0.17 * s, 0.16 * s, 5, 0.1 * s, col, seed);
            let elbow = Vec3::new(0.40, 0.6, 0.0) * s;
            mb.prism(Vec3::Y * 0.6 * s, elbow, 0.10 * s, 0.10 * s, 4, 0.0, col, seed + 1);
            mb.prism(elbow, elbow + Vec3::Y * 0.45 * s, 0.11 * s, 0.10 * s, 4, 0.07 * s, col, seed + 2);
        }
        // (The far desert has no water for palms.)
        TreeKind::Palm => return far_tree(TreeKind::Cactus, seed),
        TreeKind::Spire(rock) => {
            let c = lin(rock);
            solid::rock(&mut mb, Vec3::Y * 0.55 * s, Vec3::new(0.75, 1.0, 0.65) * s, c, shade(c, 1.35), 0.4, seed);
            solid::rock(&mut mb, Vec3::Y * 1.65 * s, Vec3::new(0.42, 0.85, 0.40) * s, shade(c, 1.08), shade(c, 1.35), 0.4, seed + 1);
        }
        TreeKind::Crystal(_) | TreeKind::Mushroom(_) => return tree(kind, seed),
    }
    mb.build()
}

/// A small tuft or bush for ground cover.
pub fn bush(col: [f32; 3], seed: u32) -> Mesh {
    let mut mb = Mb::default();
    let c = lin(col);
    for i in 0..3 {
        let a = rnd(i, 1, seed) * TAU;
        let p = Vec3::new(a.cos() * 0.15, 0.08, a.sin() * 0.15);
        solid::leaves(&mut mb, p, Vec3::new(0.22, 0.18, 0.22), shade(c, 0.85 + 0.25 * rnd(i, 2, seed)), 12, seed + i as u32);
    }
    mb.build()
}

// ---------------------------------------------------------------------------------------------
// Creatures (placeholders until real models arrive). They face +Z.

pub struct CreatureMeshes {
    pub body: Mesh,
    pub head: Mesh,
    pub eye: Mesh,
    pub wing: Mesh,
    pub leg: Mesh,
    pub horn: Mesh,
}

pub fn creature_parts() -> CreatureMeshes {
    let white = [1.0; 4];
    let mut body = Mb::default();
    body.blob(Vec3::ZERO, Vec3::new(0.5, 0.42, 0.6), 0.12, white, 5);
    let mut head = Mb::default();
    head.blob(Vec3::ZERO, Vec3::new(0.3, 0.27, 0.3), 0.1, white, 9);
    let mut eye = Mb::default();
    eye.blob(Vec3::ZERO, Vec3::splat(0.07), 0.0, white, 1);
    let mut wing = Mb::default();
    // A bat-like wing in the XZ plane, extending to +X.
    let pts = [Vec3::new(0.0, 0.0, 0.15), Vec3::new(0.9, 0.05, 0.25), Vec3::new(0.75, 0.0, -0.2), Vec3::new(0.45, 0.0, -0.05), Vec3::new(0.0, 0.0, -0.2)];
    for i in 1..pts.len() - 1 {
        wing.tri_facing(pts[0], pts[i], pts[i + 1], Vec3::Y, white);
        wing.tri_facing(pts[0], pts[i], pts[i + 1], Vec3::NEG_Y, shade(white, 0.7));
    }
    let mut leg = Mb::default();
    leg.prism(Vec3::ZERO, Vec3::new(0.0, -0.3, 0.0), 0.07, 0.05, 4, 0.0, white, 3);
    let mut horn = Mb::default();
    horn.prism(Vec3::ZERO, Vec3::new(0.0, 0.25, 0.05), 0.06, 0.02, 4, 0.08, white, 8);
    CreatureMeshes { body: body.build(), head: head.build(), eye: eye.build(), wing: wing.build(), leg: leg.build(), horn: horn.build() }
}

/// Smooth indexed mesh from a height grid (terrain).
pub fn grid_mesh(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, nx: usize, nz: usize) -> Mesh {
    let mut idx = Vec::with_capacity((nx - 1) * (nz - 1) * 6);
    for z in 0..nz - 1 {
        for x in 0..nx - 1 {
            let i = (z * nx + x) as u32;
            let n = nx as u32;
            // Counter-clockwise when seen from above (+Y), with +Z pointing towards the viewer.
            idx.extend([i, i + n, i + 1, i + 1, i + n, i + n + 1]);
        }
    }
    let uvs: Vec<[f32; 2]> = positions.iter().map(|p| [p[0] * GROUND_UV, p[2] * GROUND_UV]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(idx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    /// Trees, bushes and rocks: every corner is a real place with a real direction.
    #[test]
    fn every_prop_is_finite() {
        let kinds = [TreeKind::Broadleaf([0.3, 0.5, 0.2]), TreeKind::Pine { snowy: true }, TreeKind::Pine { snowy: false }, TreeKind::Dead, TreeKind::Reeds,
            TreeKind::Cactus, TreeKind::Palm, TreeKind::Spire([0.6, 0.3, 0.2]), TreeKind::Crystal([0.2, 0.7, 0.8]), TreeKind::Mushroom([0.3, 0.5, 0.6])];
        for seed in 0..60 {
            let mut all = vec![bush([0.3, 0.45, 0.2], seed), boulder(seed, [0.5; 3], [0.3, 0.4, 0.1])];
            all.extend(kinds.iter().flat_map(|&k| [tree(k, seed), far_tree(k, seed)]));
            for m in all {
                assert!(m.count_vertices() > 0);
                for a in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
                    let Some(VertexAttributeValues::Float32x3(v)) = m.attribute(a) else { panic!("no attribute") };
                    assert!(v.iter().flatten().all(|x| x.is_finite()), "seed {seed}");
                }
            }
        }
    }
}
