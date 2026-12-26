//! Small things on the ground: drifts of grass, flowers, fallen leaves, pebbles, snow mounds.
//! One mesh for the whole board, so it costs one draw call.

use std::f32::consts::TAU;

use bevy::prelude::*;
use facet_core::data::MapDef;

use crate::mesh::{lin, mixc, rnd, shade, Mb};
use crate::solid;
use crate::terrain::{fbm, smoothstep, Shore, Terrain};
use crate::theme::Theme;

/// Marks the plants (hidden on Low).
#[derive(Component)]
pub struct Plants;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Grass,
    Flower,
    Leaf,
    Pebble,
    Mound,
}

/// How much of each thing a setting has (0 to 1), and how tall its grass grows.
#[derive(Clone, Copy)]
pub struct Growth {
    pub grass: f32,
    pub tall: f32,
    pub flowers: f32,
    pub leaves: f32,
    pub pebbles: f32,
    pub mounds: f32,
}

/// Half the width of road kept bare.
const ROAD: f32 = 0.52;
/// Board units past the edge that plants still reach.
const OUT: f32 = 4.0;

/// Where everything goes. Drifts, never an even sprinkle; nothing on the road or in water.
pub fn spots(map: &MapDef, road: &[Vec2], g: &Growth) -> Vec<(Vec2, Thing, i32, i32)> {
    const STEP: f32 = 0.2;
    let shore = Shore::new(map);
    let (nx, nz) = (((map.w as f32 + 2.0 * OUT) / STEP) as i32, ((map.h as f32 + 2.0 * OUT) / STEP) as i32);
    let mut out = Vec::new();
    for j in 0..nz {
        for i in 0..nx {
            let r = |q: u32| rnd(i, j, 300 + q);
            let p = Vec2::new((i as f32 + r(1)) * STEP - OUT, (j as f32 + r(2)) * STEP - OUT);
            let drift = smoothstep(0.52, 0.66, fbm(p.x * 0.45, p.y * 0.45, 61));
            let roll = r(5);
            // Cheap test first: most spots stay bare wherever they are.
            if roll > 0.9 {
                continue;
            }
            let d = road.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
            if d < ROAD || shore.at(p.x, p.y) < 0.12 {
                continue;
            }
            let near = if d < 0.75 { 1.0 } else { 0.0 };
            let fringe = near * smoothstep(0.4, 0.6, fbm(p.x * 1.3, p.y * 1.3, 62));
            let kind = if r(3) < g.pebbles * (0.05 * near + 0.003) {
                Thing::Pebble
            } else if r(4) < g.mounds * 0.05 * smoothstep(0.55, 0.7, fbm(p.x * 0.3, p.y * 0.3, 63)) {
                Thing::Mound
            } else if r(6) < g.leaves * (0.05 + 0.25 * smoothstep(0.5, 0.65, fbm(p.x * 0.5, p.y * 0.5, 64))) {
                Thing::Leaf
            } else if roll < g.grass * (drift * 0.75 + 0.35 * fringe + 0.004) {
                let bed = fbm(p.x * 0.3 + 40.0, p.y * 0.3, 77);
                if bed > 0.52 && r(9) < g.flowers * 0.14 { Thing::Flower } else { Thing::Grass }
            } else {
                continue;
            };
            out.push((p, kind, i, j));
        }
    }
    out
}

pub fn mesh(t: &Terrain, map: &MapDef, road: &[Vec2], th: &Theme) -> Mesh {
    let g = &th.growth;
    let mut mb = Mb::default();
    for (p, kind, i, j) in spots(map, road, g) {
        let r = |q: u32| rnd(i, j, 300 + q);
        let at = Vec3::new(p.x, t.height(p.x, p.y), p.y);
        match kind {
            Thing::Pebble => {
                let s = 0.03 + 0.045 * r(7);
                solid::rock(&mut mb, at + Vec3::Y * s * 0.3, Vec3::new(s * 1.2, s, s), lin(th.rock), lin(th.cap), 0.0, (i * 31 + j) as u32);
            }
            Thing::Mound => {
                let s = 0.12 + 0.16 * r(7);
                let c = shade(lin(th.ground), 1.06);
                solid::solid(&mut mb, &solid::chiseled(at, Vec3::new(s * 1.5, s * 0.5, s), 12, (i * 31 + j) as u32), s * 0.25, 1.0, &|_, n| shade(c, 0.86 + 0.14 * n.y.max(0.0)));
            }
            Thing::Leaf => {
                let c = lin([[0.86, 0.40, 0.12], [0.80, 0.24, 0.12], [0.90, 0.66, 0.22], [0.55, 0.32, 0.18]][(r(8) * 4.0) as usize % 4]);
                let (a, s) = (r(7) * TAU, 0.05 + 0.03 * r(9));
                let (u, v) = (Vec3::new(a.cos(), 0.25 * r(10), a.sin()) * s, Vec3::new(-a.sin(), 0.2, a.cos()) * s * 0.55);
                let c0 = at + Vec3::Y * 0.02;
                mb.tri_n([c0 - u, c0 + v, c0 + u], [Vec3::Y; 3], [shade(c, 0.8), c, shade(c, 1.15)]);
                mb.tri_n([c0 - u, c0 + u, c0 - v], [Vec3::Y; 3], [shade(c, 0.7), c, shade(c, 0.85)]);
            }
            Thing::Grass | Thing::Flower => {
                let tone = mixc(lin(th.ground), lin(th.ground_alt), smoothstep(0.35, 0.7, fbm(p.x * 0.25, p.y * 0.25, 5)));
                let tone = if th.ice { lin([0.42, 0.44, 0.36]) } else { tone };
                let (low, tip) = (shade(tone, 0.8), [tone[0] * 1.5 + 0.01, tone[1] * 1.5 + 0.01, tone[2] * 1.1, 1.0]);
                let mid_col = mixc(low, tip, 0.55);
                let drift = smoothstep(0.5, 0.7, fbm(p.x * 0.45, p.y * 0.45, 61));
                let tall = (0.09 + 0.09 * r(7) * drift) * g.tall;
                let blades = 4 + (r(8) * 4.0) as i32;
                for b in 0..blades {
                    let a = (b as f32 / blades as f32 + r(10)) * TAU;
                    let rb = |q: u32| rnd(i * 9 + b, j, 320 + q);
                    let (lean, hgt) = (0.03 + 0.06 * rb(0), tall * (0.6 + 0.5 * rb(1)));
                    let dir = Vec3::new(a.cos(), 0.0, a.sin());
                    let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.017;
                    let foot = at - Vec3::Y * 0.01 + dir * 0.02;
                    let mid = foot + dir * lean * 0.45 + Vec3::Y * hgt * 0.6;
                    let top = foot + dir * lean * 1.3 + Vec3::Y * hgt;
                    let n = [Vec3::Y * 2.0 + dir; 3];
                    mb.tri_n([foot - side, foot + side, mid + side * 0.8], n, [low, low, mid_col]);
                    mb.tri_n([foot - side, mid + side * 0.8, mid - side * 0.8], n, [low, mid_col, mid_col]);
                    mb.tri_n([mid - side * 0.8, mid + side * 0.8, top], n, [mid_col, mid_col, tip]);
                }
                if kind == Thing::Flower {
                    // Pale, so a flower never looks like a gem.
                    let c = at + Vec3::new(0.05, tall + 0.02, 0.0);
                    let petal = if r(11) < 0.7 { lin([0.93, 0.92, 0.85]) } else { lin([0.93, 0.84, 0.50]) };
                    let ring = |t: f32| c + Vec3::new((t * TAU).cos() * 0.042, 0.012, (t * TAU).sin() * 0.042);
                    for q in 0..5 {
                        let t = q as f32 / 5.0;
                        mb.tri_n([c, ring(t), ring(t + 0.15)], [Vec3::Y; 3], [lin([0.9, 0.7, 0.2]), petal, petal]);
                    }
                }
            }
        }
    }
    mb.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_keep_off_road_and_water() {
        for map in MapDef::load_all().0 {
            let th = crate::theme::theme(&map.theme);
            let cells = facet_core::path::full_route(map.w, map.h, &map.waypoints, &|x, y| map.is_wall(x, y)).unwrap();
            let road = crate::terrain::smooth_road(&map, &cells);
            let all = spots(&map, &road, &th.growth);
            assert!(all.len() > 200, "{} is bare: {}", map.name, all.len());
            for (p, ..) in all {
                assert!(road.iter().all(|q| q.distance(p) >= 0.5), "{}: on the road at {p}", map.name);
                assert!(!map.is_wall(p.x.floor() as i32, p.y.floor() as i32) || Shore::new(&map).at(p.x, p.y) > 0.0, "{}: in a wall at {p}", map.name);
            }
        }
    }
}
