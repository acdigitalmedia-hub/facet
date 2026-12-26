//! Terrain: a height-mapped ground mesh covering the board plus a margin of hills.
//! Grid cell (x, y) occupies world [x, x+1] × [y, y+1] on the XZ plane.

use bevy::prelude::*;
use facet_core::data::MapDef;
use facet_core::path::Cell;

use crate::mesh::{grid_mesh, hash, lin, mixc, shade};
use crate::theme::Theme;

/// World units of scenery beyond each board edge.
pub const MARGIN: f32 = 16.0;
/// Vertices per grid cell.
const RES: usize = 5;
/// World units of land beyond each board edge before it stops, far inside the mist.
pub const FAR: f32 = 170.0;
/// Grid spacing of the far land.
const COARSE: f32 = 4.0;
/// Height of the water surface (below the board's ground level).
pub const WATER_Y: f32 = -0.14;

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let r = |a, b| (hash(a, b, seed) & 0xffff) as f32 / 65535.0;
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = r(xi, yi) + (r(xi + 1, yi) - r(xi, yi)) * sx;
    let bot = r(xi, yi + 1) + (r(xi + 1, yi + 1) - r(xi, yi + 1)) * sx;
    top + (bot - top) * sy
}

/// Fractal noise in [0, 1].
pub fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..4 {
        sum += value_noise(x * freq, y * freq, seed + o) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Signed distance to the walls (cliffs or lakes) of a map, with rounded corners: negative
/// inside. Only for looks; what blocks building is still the cells.
pub struct Shore {
    w: i32,
    h: i32,
    wall: Vec<bool>,
}

impl Shore {
    pub fn new(map: &MapDef) -> Shore {
        Shore { w: map.w, h: map.h, wall: (0..map.w * map.h).map(|i| map.is_wall(i % map.w, i / map.w)).collect() }
    }

    fn is(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.wall[(y * self.w + x) as usize]
    }

    fn sharp(&self, x: f32, z: f32) -> f32 {
        let (cx, cz) = (x.floor() as i32, z.floor() as i32);
        let inside = self.is(cx, cz);
        let mut best = 2.0f32;
        for j in -2..=2 {
            for i in -2..=2 {
                if self.is(cx + i, cz + j) != inside {
                    let (x0, z0) = ((cx + i) as f32, (cz + j) as f32);
                    let (dx, dz) = ((x0 - x).max(x - x0 - 1.0).max(0.0), (z0 - z).max(z - z0 - 1.0).max(0.0));
                    best = best.min((dx * dx + dz * dz).sqrt());
                }
            }
        }
        if inside { -best } else { best }
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        const R: f32 = 0.42;
        let ring: f32 = (0..8).map(|k| { let a = k as f32 * std::f32::consts::FRAC_PI_4; self.sharp(x + R * a.cos(), z + R * a.sin()) }).sum();
        // A wandering line, not a ruler's edge.
        let wander = (fbm(x * 0.75, z * 0.75, 91) - 0.5) * 0.62;
        (self.sharp(x, z) * 2.0 + ring) / 10.0 + wander
    }
}

/// How far a point lies outside a `w` × `h` board.
fn outside(x: f32, z: f32, w: f32, h: f32) -> f32 {
    let (dx, dz) = ((-x).max(x - w).max(0.0), (-z).max(z - h).max(0.0));
    (dx * dx + dz * dz).sqrt()
}

/// Ground height before walls: nearly flat on the board, then hills that grow towards the mist.
/// The camera can turn all the way round, so on every side they stay under its line of sight.
pub fn hill(x: f32, z: f32, w: f32, h: f32, seed: u32) -> f32 {
    let out = outside(x, z, w, h);
    let n = fbm(x * 0.12, z * 0.12, seed);
    let rise = smoothstep(0.8, 11.0, out) * (0.4 + n * 3.0 + fbm(x * 0.3, z * 0.3, seed + 20) * 0.9)
        + smoothstep(12.0, 75.0, out) * fbm(x * 0.022, z * 0.022, seed + 21) * 24.0;
    (n - 0.5) * 0.1 + (fbm(x * 0.9, z * 0.9, seed + 10) - 0.5) * 0.03 + rise
}

pub struct Terrain {
    seed: u32,
    far: [[f32; 4]; 2],
    nx: usize,
    nz: usize,
    heights: Vec<f32>,
    colors: Vec<[f32; 4]>,
    w: f32,
    h: f32,
    dirt: [f32; 4],
    dirt_edge: [f32; 4],
}

impl Terrain {
    fn pos(&self, i: usize, j: usize) -> (f32, f32) {
        (-MARGIN + i as f32 / RES as f32, -MARGIN + j as f32 / RES as f32)
    }

    pub fn new(map: &MapDef, th: &Theme) -> Terrain {
        let (w, h) = (map.w as f32, map.h as f32);
        let nx = ((w + 2.0 * MARGIN) as usize) * RES + 1;
        let nz = ((h + 2.0 * MARGIN) as usize) * RES + 1;
        let water = map.wall_style == "water";
        let seed = map.name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let mut t = Terrain {
            seed,
            far: [lin(th.hill), shade(lin(th.hill), 0.72)],
            nx,
            nz,
            heights: vec![0.0; nx * nz],
            colors: vec![[0.0; 4]; nx * nz],
            w,
            h,
            dirt: lin(th.dirt),
            dirt_edge: lin(th.dirt_edge),
        };
        let shore = (!map.walls.is_empty()).then(|| Shore::new(map));
        let (ground, alt, accent, rock, mud) = (lin(th.ground), lin(th.ground_alt), lin(th.accent), lin(th.rock), lin(th.mud));

        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = t.pos(i, j);
                let out = outside(x, z, w, h);
                let detail = fbm(x * 0.9, z * 0.9, seed + 10);
                let mut y = hill(x, z, w, h, seed);

                // Broad patches with brushed edges, smaller ones inside them, and light on the
                // rises: the ground has to hold up from the normal play distance too.
                let ragged = (fbm(x * 1.4, z * 1.4, seed + 6) - 0.5) * 0.22;
                let mut col = mixc(ground, alt, smoothstep(0.44, 0.58, fbm(x * 0.22, z * 0.22, seed + 5) + ragged));
                col = mixc(col, accent, 0.8 * smoothstep(0.55, 0.66, fbm(x * 0.4 + 31.0, z * 0.4, seed + 7) + ragged));
                col = shade(col, 0.80 + 0.40 * detail);
                col = mixc(col, t.far_color(x, z), smoothstep(3.0, 14.0, out));
                if let Some(s) = shore.as_ref().filter(|_| out < 2.0).map(|s| s.at(x, z)) {
                    if water {
                        // A bank that dips to the waterline, then a bed that keeps falling.
                        y -= 0.16 * smoothstep(0.42, 0.0, s) + 0.62 * smoothstep(0.0, 0.9, -s);
                        col = mixc(col, mud, 0.9 * smoothstep(0.42 + ragged, 0.05, s));
                    } else {
                        let up = smoothstep(0.22, -0.22, s);
                        y += up * (0.9 + fbm(x * 0.7, z * 0.7, seed + 30) * 0.9);
                        col = mixc(col, shade(rock, 0.75 + 0.4 * detail), smoothstep(0.3, 0.05, s));
                        // Darker where the ground meets the cliff.
                        col = shade(col, 1.0 - 0.45 * smoothstep(0.55, 0.2, s) * smoothstep(-0.25, 0.1, s));
                    }
                }
                let k = j * nx + i;
                t.heights[k] = y;
                t.colors[k] = col;
            }
        }
        // Steep slopes show bare rock.
        for j in 1..nz - 1 {
            for i in 1..nx - 1 {
                let k = j * nx + i;
                let gx = (t.heights[k + 1] - t.heights[k - 1]) * RES as f32 / 2.0;
                let gz = (t.heights[k + nx] - t.heights[k - nx]) * RES as f32 / 2.0;
                let steep = smoothstep(0.7, 1.6, (gx * gx + gz * gz).sqrt());
                t.colors[k] = mixc(t.colors[k], shade(rock, 0.9), steep);
            }
        }
        t
    }

    /// Ground height at a world position (ignoring the road's slight dip).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let fx = ((x + MARGIN) * RES as f32).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let fz = ((z + MARGIN) * RES as f32).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (fx as usize, fz as usize);
        let (u, v) = (fx - i as f32, fz - j as f32);
        let hgt = |i: usize, j: usize| self.heights[j * self.nx + i];
        let a = hgt(i, j) + (hgt(i + 1, j) - hgt(i, j)) * u;
        let b = hgt(i, j + 1) + (hgt(i + 1, j + 1) - hgt(i, j + 1)) * u;
        a + (b - a) * v
    }

    /// Ground height anywhere, also far beyond the board.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        if outside(x, z, self.w, self.h) < MARGIN - 0.5 { self.height(x, z) } else { hill(x, z, self.w, self.h, self.seed) }
    }

    fn far_color(&self, x: f32, z: f32) -> [f32; 4] {
        shade(mixc(self.far[0], self.far[1], smoothstep(0.42, 0.58, fbm(x * 0.09, z * 0.09, self.seed + 40))), 0.85 + 0.3 * fbm(x * 0.5, z * 0.5, self.seed + 41))
    }

    /// The hills beyond the detailed ground: a coarse grid with a hole in the middle, tucked
    /// just under the ground's edge.
    pub fn far_mesh(&self) -> Mesh {
        let (nx, nz) = (((self.w + 2.0 * FAR) / COARSE).ceil() as usize + 1, ((self.h + 2.0 * FAR) / COARSE).ceil() as usize + 1);
        let at = |i: usize, j: usize| (i as f32 * COARSE - FAR, j as f32 * COARSE - FAR);
        let hgt = |x: f32, z: f32| hill(x, z, self.w, self.h, self.seed);
        let inner = |x: f32, z: f32, m: f32| x > -m && z > -m && x < self.w + m && z < self.h + m;
        let (mut pos, mut nrm, mut col) = (Vec::new(), Vec::new(), Vec::new());
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = at(i, j);
                pos.push([x, hgt(x, z) - if inner(x, z, MARGIN) { 0.35 } else { 0.0 }, z]);
                nrm.push(Vec3::new(hgt(x - 1.5, z) - hgt(x + 1.5, z), 3.0, hgt(x, z - 1.5) - hgt(x, z + 1.5)).normalize().to_array());
                col.push(self.far_color(x, z));
            }
        }
        let mut mesh = grid_mesh(pos, nrm, col, nx, nz);
        if let Some(bevy::mesh::Indices::U32(idx)) = mesh.indices_mut() {
            *idx = idx.chunks_exact(3).filter(|t| !t.iter().all(|&k| { let (x, z) = at(k as usize % nx, k as usize / nx); inner(x, z, MARGIN - COARSE) })).flatten().copied().collect();
        }
        mesh
    }

    /// The ground mesh with a dirt road worn along `route`.
    pub fn mesh(&self, road: &[Vec2]) -> Mesh {
        let (nx, nz) = (self.nx, self.nz);
        let mut heights = self.heights.clone();
        let mut colors = self.colors.clone();
        let pts = road;
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = self.pos(i, j);
                if x < -1.0 || z < -1.0 || x > self.w + 1.0 || z > self.h + 1.0 {
                    continue;
                }
                let p = Vec2::new(x, z);
                let mut d = f32::MAX;
                for s in pts.windows(2) {
                    let (a, b) = (s[0], s[1]);
                    if (p - a).length_squared() > 4.0 {
                        continue;
                    }
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                    d = d.min((p - (a + ab * t)).length());
                }
                if d > 1.0 {
                    continue;
                }
                // The crisp road is a separate strip (`road_mesh`); the ground underneath just
                // gets a soft worn band and a slight dip.
                let wobble = (fbm(x * 1.7, z * 1.7, 99) - 0.5) * 0.14;
                let road = 1.0 - smoothstep(0.2, 0.5, d + wobble);
                let edge = 1.0 - smoothstep(0.35, 0.8, d + wobble);
                let k = j * nx + i;
                let grain = 0.88 + 0.2 * fbm(x * 3.0, z * 3.0, 7);
                colors[k] = mixc(colors[k], self.dirt_edge, edge * 0.55);
                colors[k] = mixc(colors[k], shade(self.dirt, grain), road * 0.35);
                heights[k] -= road * 0.035;
            }
        }
        let mut positions = Vec::with_capacity(nx * nz);
        let mut normals = Vec::with_capacity(nx * nz);
        let s = 1.0 / RES as f32;
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = self.pos(i, j);
                let k = j * nx + i;
                positions.push([x, heights[k], z]);
                let l = heights[j * nx + i.saturating_sub(1)];
                let r = heights[j * nx + (i + 1).min(nx - 1)];
                let d = heights[j.saturating_sub(1) * nx + i];
                let u = heights[(j + 1).min(nz - 1) * nx + i];
                normals.push(Vec3::new(l - r, 2.0 * s, d - u).normalize().to_array());
            }
        }
        grid_mesh(positions, normals, colors, nx, nz)
    }
}

/// The road as a smooth curve: the cell route is straightened where nothing is in the way
/// (never cutting past a checkpoint or through walls), its corners are rounded, and it is
/// resampled evenly.
pub fn smooth_road(map: &MapDef, cells: &[Cell]) -> Vec<Vec2> {
    smooth_path(map, cells, &|x, y| map.is_wall(x, y))
}

/// Like `smooth_road`, avoiding any cell `solid` reports (walls, towers, rocks).
pub fn smooth_path(map: &MapDef, cells: &[Cell], solid: &dyn Fn(i32, i32) -> bool) -> Vec<Vec2> {
    if cells.len() < 2 {
        return Vec::new();
    }
    let center = |c: Cell| Vec2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
    let blocked = |p: Vec2| {
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        x < 0 || y < 0 || x >= map.w || y >= map.h || solid(x, y)
    };
    let clear = |a: Vec2, b: Vec2| {
        let d = b - a;
        let len = d.length();
        let n = Vec2::new(-d.y, d.x) / len.max(1e-4) * 0.45;
        let steps = (len / 0.2).ceil() as i32;
        (0..=steps).all(|k| {
            let p = a + d * (k as f32 / steps.max(1) as f32);
            !blocked(p + n) && !blocked(p - n) && !blocked(p)
        })
    };
    let is_checkpoint = |c: Cell| map.waypoints.contains(&c);

    // String pulling between checkpoints.
    let mut pts = vec![center(cells[0])];
    let mut i = 0;
    while i < cells.len() - 1 {
        let mut j = i + 1;
        let mut k = i + 1;
        while k < cells.len() && k - i <= 14 {
            if clear(center(cells[i]), center(cells[k])) {
                j = k;
            }
            if is_checkpoint(cells[k]) {
                break;
            }
            k += 1;
        }
        pts.push(center(cells[j]));
        i = j;
    }

    // Keep the rounding local to each corner: add points near both ends of long straights so
    // the curve hugs the corner (and its checkpoint) instead of sweeping wide.
    let mut tight = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        let r = 0.7f32.min(len * 0.45);
        if len > 2.0 * r + 0.05 {
            tight.push(a.lerp(b, r / len));
            tight.push(a.lerp(b, 1.0 - r / len));
        }
        tight.push(b);
    }
    pts = tight;

    // Chaikin corner cutting.
    for _ in 0..4 {
        let mut out = vec![pts[0]];
        for w in pts.windows(2) {
            out.push(w[0].lerp(w[1], 0.25));
            out.push(w[0].lerp(w[1], 0.75));
        }
        out.push(*pts.last().unwrap());
        pts = out;
    }

    // Even spacing.
    let mut out = vec![pts[0]];
    let step = 0.18;
    let mut carry = 0.0;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        let mut t = step - carry;
        while t < len {
            out.push(a.lerp(b, t / len));
            t += step;
        }
        carry = len - (t - step);
    }
    out.push(*pts.last().unwrap());
    out
}

impl Terrain {
    /// A strip mesh for the road surface: soft (transparent) edges, gently wobbling width,
    /// lying just above the ground.
    pub fn road_mesh(&self, road: &[Vec2]) -> Mesh {
        use bevy::asset::RenderAssetUsages;
        use bevy::mesh::{Indices, PrimitiveTopology};
        // Closer steps than the road's own points, so its edges can be ragged.
        let fine: Vec<Vec2> = road.windows(2).flat_map(|p| [p[0], p[0].lerp(p[1], 0.33), p[0].lerp(p[1], 0.67)]).chain(road.last().copied()).collect();
        let road = &fine[..];
        let across: Vec<f32> = (0..17).map(|k| (k as f32 / 16.0 - 0.5) * 1.24).collect();
        let (mut pos, mut nrm, mut col, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let n = road.len();
        for i in 0..n {
            let t = (road[(i + 1).min(n - 1)] - road[i.saturating_sub(1)]).normalize_or(Vec2::X);
            let side = Vec2::new(-t.y, t.x);
            for &o in &across {
                let q = road[i] + side * o;
                pos.push([q.x, self.height(q.x, q.y) + 0.03, q.y]);
                nrm.push([0.0, 1.0, 0.0]);
                uv.push([q.x * 0.3, q.y * 0.3]);
                // Grass bites into the edge in tongues of all sizes.
                let edge = 0.44 + 0.20 * (fbm(q.x * 1.6, q.y * 1.6, 41) - 0.5) + 0.26 * (fbm(q.x * 5.0, q.y * 5.0, 43) - 0.5);
                let a = 1.0 - smoothstep(edge - 0.05, edge + 0.05, o.abs());
                let rut = 1.0 + 0.10 * (1.0 - ((o.abs() - 0.17) / 0.10).powi(2)).max(0.0);
                let rim = smoothstep(edge - 0.20, edge, o.abs());
                let c = shade(mixc(self.dirt, self.dirt_edge, rim * 0.55), (0.80 + 0.36 * fbm(q.x * 2.5, q.y * 2.5, 17)) * rut);
                col.push([c[0], c[1], c[2], a]);
            }
        }
        let w = across.len() as u32;
        for i in 0..n.saturating_sub(1) as u32 {
            for k in 0..w - 1 {
                let a = i * w + k;
                let b = a + w;
                // Wind so the strip faces up whichever way the road turns.
                let (pa, pb, pc) = (Vec3::from(pos[a as usize]), Vec3::from(pos[b as usize]), Vec3::from(pos[(a + 1) as usize]));
                if (pb - pa).cross(pc - pa).y > 0.0 {
                    idx.extend([a, b, a + 1, a + 1, b, b + 1]);
                } else {
                    idx.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rounded shore still tells the truth about the cells.
    #[test]
    fn shore_matches_the_cells() {
        for map in MapDef::load_all().0 {
            let s = Shore::new(&map);
            for y in 0..map.h {
                for x in 0..map.w {
                    let d = s.at(x as f32 + 0.5, y as f32 + 0.5);
                    assert_eq!(d < 0.0, map.is_wall(x, y), "{} cell {x},{y}: {d}", map.name);
                }
            }
        }
    }

    /// Custom maps: the smallest and the largest, walled all along the border.
    #[test]
    fn shore_handles_border_walls() {
        for size in [15, 51] {
            for style in ["rock", "water"] {
                let mut map = MapDef::load_all().0.remove(0);
                (map.w, map.h, map.wall_style) = (size, size, style.into());
                map.waypoints = vec![(2, 2), (size - 3, size - 3)];
                map.walls = vec![[0, 0, size, 1], [0, size - 1, size, 1], [0, 0, 1, size], [size - 1, 0, 1, size]];
                let th = crate::theme::theme("ash");
                let t = Terrain::new(&map, &th);
                assert!(t.heights.iter().all(|y| y.is_finite()));
                assert!(t.far_mesh().indices().is_some_and(|i| i.len() > 1000));
                assert_eq!(crate::water::mesh(&map, &th).is_some(), style == "water");
                // Building ground stays level right beside the wall.
                assert!(t.height(1.9, size as f32 / 2.0).abs() < 0.2);
            }
        }
    }

    /// Whichever way the camera is turned, no hill rises into its lowest line of sight.
    #[test]
    fn hills_stay_under_the_camera() {
        for map in MapDef::load_all().0 {
            let seed = map.name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            let (w, h) = (map.w as f32, map.h as f32);
            for i in 0..=60 {
                for o in 3..90 {
                    let (f, out) = (i as f32 / 60.0, o as f32);
                    for (x, z) in [(w * f, h + out), (w * f, -out), (-out, h * f), (w + out, h * f)] {
                        let y = hill(x, z, w, h, seed);
                        assert!(y < 0.35f32.tan() * out, "{}: {y:.1} high, {out} away at {x:.0},{z:.0}", map.name);
                    }
                }
            }
        }
    }
}
