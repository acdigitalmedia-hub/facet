//! Convex solids with soft, slightly worn edges: the rocks, cliffs, tree tops and bushes.
//! Each face keeps a flat middle; a narrow band along its edges turns towards its neighbours.

use bevy::math::DVec3;
use bevy::prelude::*;

use crate::mesh::{mixc, rnd, shade, Mb};
use crate::terrain::{fbm, smoothstep};

type Col = [f32; 4];

/// Convex hull as polygons (outward normal, ordered corners).
///
/// The shape is grown one point at a time as a closed skin of triangles, then triangles lying
/// in one plane are joined. Neighbours always share their edges, so it can't have holes.
pub fn hull(pts: &[Vec3]) -> Vec<(Vec3, Vec<Vec3>)> {
    let mut p: Vec<Vec3> = Vec::new();
    for q in pts {
        if p.iter().all(|o| o.distance(*q) > 1e-3) {
            p.push(*q);
        }
    }
    // Decide the skin on points nudged by a hair, so no four are exactly in one plane.
    let nudge = |i: usize, k: u32| (rnd(i as i32, 7, 900 + k) as f64 - 0.5) * 2e-6;
    let d: Vec<DVec3> = p.iter().enumerate().map(|(i, q)| q.as_dvec3() + DVec3::new(nudge(i, 0), nudge(i, 1), nudge(i, 2))).collect();
    let tris = skin(&d);
    let normal = |t: &[usize; 3]| (d[t[1]] - d[t[0]]).cross(d[t[2]] - d[t[0]]);
    let size = d.iter().map(|q| q.distance(d[0])).fold(0.0, f64::max);

    // Largest first, so a face takes its direction from a triangle that has a clear one.
    let mut order: Vec<usize> = (0..tris.len()).collect();
    order.sort_by(|&a, &b| normal(&tris[b]).length().total_cmp(&normal(&tris[a]).length()).then(a.cmp(&b)));
    let mut taken = vec![false; tris.len()];
    let mut out = Vec::new();
    for &s in &order {
        if taken[s] {
            continue;
        }
        let n = normal(&tris[s]).normalize();
        let flat = |t: &[usize; 3]| t.iter().all(|&v| n.dot(d[v] - d[tris[s][0]]).abs() < size * 1e-4);
        let mut group = vec![s];
        taken[s] = true;
        let mut at = 0;
        while at < group.len() {
            let t = tris[group[at]];
            for (o, other) in tris.iter().enumerate() {
                if !taken[o] && flat(other) && edges(&t).any(|(a, b)| edges(other).any(|e| e == (b, a))) {
                    taken[o] = true;
                    group.push(o);
                }
            }
            at += 1;
        }
        let nf = n.as_vec3();
        match outline(&group.iter().map(|&g| tris[g]).collect::<Vec<_>>()) {
            Some(loop_) => out.push((nf, loop_.into_iter().map(|v| p[v]).collect())),
            // No single outline: keep the triangles as they are.
            None => out.extend(group.iter().map(|&g| (nf, tris[g].map(|v| p[v]).to_vec()))),
        }
    }
    out
}

fn edges(t: &[usize; 3]) -> impl Iterator<Item = (usize, usize)> + use<> {
    let t = *t;
    (0..3).map(move |i| (t[i], t[(i + 1) % 3]))
}

/// The closed triangle skin around points in general position.
fn skin(d: &[DVec3]) -> Vec<[usize; 3]> {
    let Some((b, c, e)) = first_corner(d) else { return Vec::new() };
    let sees = |t: &[usize; 3], q: DVec3| (d[t[1]] - d[t[0]]).cross(d[t[2]] - d[t[0]]).dot(q - d[t[0]]) > 0.0;
    let mut tris = vec![[0, b, c], [0, c, e], [0, e, b], [b, e, c]];
    if sees(&tris[0], d[e]) {
        tris.iter_mut().for_each(|t| t.swap(1, 2));
    }
    for (i, &q) in d.iter().enumerate() {
        if [0, b, c, e].contains(&i) {
            continue;
        }
        let (seen, mut kept): (Vec<_>, Vec<_>) = tris.iter().partition(|t| sees(t, q));
        // Everything the new point sees is replaced by a fan from the rim of that patch.
        let rim: Vec<(usize, usize)> = seen.iter().flat_map(edges).collect();
        kept.extend(rim.iter().filter(|&&(a, b)| !rim.contains(&(b, a))).map(|&(a, b)| [a, b, i]));
        tris = kept;
    }
    tris
}

/// Three more points that span a real tetrahedron with the first.
fn first_corner(d: &[DVec3]) -> Option<(usize, usize, usize)> {
    let best = |f: &dyn Fn(usize) -> f64| (1..d.len()).max_by(|&a, &b| f(a).total_cmp(&f(b))).filter(|&i| f(i) > 1e-9);
    let b = best(&|i| d[i].distance(d[0]))?;
    let c = best(&|i| (d[b] - d[0]).cross(d[i] - d[0]).length())?;
    let n = (d[b] - d[0]).cross(d[c] - d[0]);
    let e = best(&|i| n.dot(d[i] - d[0]).abs())?;
    Some((b, c, e))
}

/// The corners round a patch of joined triangles, if it has exactly one simple outline.
fn outline(patch: &[[usize; 3]]) -> Option<Vec<usize>> {
    let all: Vec<(usize, usize)> = patch.iter().flat_map(edges).collect();
    let rim: Vec<(usize, usize)> = all.iter().copied().filter(|&(a, b)| !all.contains(&(b, a))).collect();
    let mut loop_ = vec![rim.first()?.0];
    while loop_.len() <= rim.len() {
        let mut next = rim.iter().filter(|e| e.0 == loop_[loop_.len() - 1]);
        let to = next.next()?.1;
        if next.next().is_some() {
            return None;
        }
        if to == loop_[0] {
            return (loop_.len() == rim.len()).then_some(loop_);
        }
        loop_.push(to);
    }
    None
}

/// A convex solid with rounded-looking edges: each face keeps a flat middle, and a band `w`
/// wide along its edges turns towards its neighbours and is brighter by `wear`.
pub fn solid(mb: &mut Mb, pts: &[Vec3], w: f32, wear: f32, col: &dyn Fn(Vec3, Vec3) -> Col) {
    let faces = hull(pts);
    let corner = |v: Vec3| faces.iter().filter(|(_, f)| f.iter().any(|q| q.distance(v) < 1e-3)).map(|(n, _)| *n).sum::<Vec3>().normalize_or(Vec3::Y);
    for (n, f) in &faces {
        let c = f.iter().sum::<Vec3>() / f.len() as f32;
        let inner: Vec<Vec3> = f.iter().map(|q| { let d = c - *q; *q + d * (w * 1.4 / d.length().max(1e-4)).min(0.4) }).collect();
        let k = f.len();
        for i in 0..k {
            let j = (i + 1) % k;
            let (nc, ni, nj) = (col(c, *n), col(inner[i], *n), col(inner[j], *n));
            mb.tri_n([c, inner[i], inner[j]], [*n; 3], [nc, ni, nj]);
            let (oi, oj) = (corner(f[i]), corner(f[j]));
            let (ci, cj) = (shade(col(f[i], oi), wear), shade(col(f[j], oj), wear));
            mb.tri_n([f[i], f[j], inner[j]], [oi, oj, *n], [ci, cj, nj]);
            mb.tri_n([f[i], inner[j], inner[i]], [oi, *n, *n], [ci, nj, ni]);
        }
    }
}

/// Corners of a ball chiselled by `n` flat cuts: broad, many-sided facets.
pub fn chiseled(c: Vec3, r: Vec3, n: usize, seed: u32) -> Vec<Vec3> {
    let cuts: Vec<(Vec3, f32)> = (0..n).map(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let a = i as f32 * 2.399_963 + rnd(i as i32, 1, seed) * 1.0 + seed as f32;
        let s = (1.0 - y * y).sqrt();
        let y = y + 0.25 * (rnd(i as i32, 3, seed) - 0.5);
        (Vec3::new(a.cos() * s, y, a.sin() * s).normalize(), 0.80 + 0.22 * rnd(i as i32, 2, seed))
    }).collect();
    corners(&cuts, 0.03).into_iter().map(|p| c + p * r).collect()
}

/// Corners of the solid left by cutting flat along each plane (outward normal, distance from
/// the middle). Corners closer than `merge` become one.
pub fn corners(cuts: &[(Vec3, f32)], merge: f32) -> Vec<Vec3> {
    let n = cuts.len();
    let mut out: Vec<Vec3> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let ((a, da), (b, db), (d, dd)) = (cuts[i], cuts[j], cuts[k]);
                let det = a.dot(b.cross(d));
                if det.abs() < 1e-4 {
                    continue;
                }
                let p = (b.cross(d) * da + d.cross(a) * db + a.cross(b) * dd) / det;
                if p.length() < 1.6 && cuts.iter().all(|(m, e)| m.dot(p) <= e + 1e-4) && out.iter().all(|o| o.distance(p) > merge) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Rock: cool dark foot, lighter top, and moss, snow or soot (`cap`) lying on the flatter tops.
pub fn rock(mb: &mut Mb, c: Vec3, r: Vec3, col: Col, cap: Col, amount: f32, seed: u32) {
    let pts: Vec<Vec3> = chiseled(c, r * 1.08, if r.x > 0.1 { 15 } else { 8 }, seed).into_iter().map(|p| Vec3::new(p.x, p.y.max(c.y - r.y * 0.55), p.z)).collect();
    let cool = [col[0] * 0.44, col[1] * 0.46, col[2] * 0.55, 1.0];
    let warm = [col[0] * 0.92, col[1] * 0.90, col[2] * 0.88, 1.0];
    solid(mb, &pts, (r.x * 0.12).min(0.05), 1.22, &|p, n| {
        let h = smoothstep(c.y - r.y * 0.6, c.y + r.y * 0.9, p.y);
        let base = shade(mixc(cool, warm, h), 0.80 + 0.36 * facet(n, seed));
        let m = amount * smoothstep(0.55, 0.95, n.y) * smoothstep(0.35, 0.65, fbm(p.x * 4.0 + seed as f32, p.z * 4.0, seed));
        mixc(base, cap, m)
    });
}

/// A random but steady brightness for each facet.
fn facet(n: Vec3, seed: u32) -> f32 {
    rnd((n.x * 53.0) as i32, (n.z * 47.0 + n.y * 19.0) as i32, seed)
}

/// A clump of leaves: deep, cool underside to sunlit top.
pub fn leaves(mb: &mut Mb, c: Vec3, r: Vec3, col: Col, cuts: usize, seed: u32) {
    let pts = chiseled(c, r * 1.05, cuts, seed);
    let low = [col[0] * 0.38, col[1] * 0.50, col[2] * 0.75, 1.0];
    let top = [col[0] * 0.98 + 0.005, col[1] * 0.92, col[2] * 0.85, 1.0];
    solid(mb, &pts, r.x * 0.09, 1.10, &|p, n| {
        shade(mixc(low, top, smoothstep(-0.9, 1.0, (p.y - c.y) / r.y * 0.7 + n.y * 0.35)), 0.86 + 0.28 * facet(n, seed))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Edges not shared by exactly two faces: any at all means a hole or an overlap.
    fn open_edges(faces: &[(Vec3, Vec<Vec3>)]) -> usize {
        let key = |p: Vec3| p.to_array().map(f32::to_bits);
        let mut n = std::collections::HashMap::new();
        for (_, f) in faces {
            for i in 0..f.len() {
                let (a, b) = (key(f[i]), key(f[(i + 1) % f.len()]));
                *n.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
            }
        }
        n.values().filter(|&&c| c != 2).count()
    }

    /// The hull holds every point and its faces look outwards.
    fn wraps(faces: &[(Vec3, Vec<Vec3>)], pts: &[Vec3]) -> bool {
        faces.len() >= 4 && faces.iter().all(|(n, f)| pts.iter().all(|q| n.dot(*q - f[0]) < 2e-3))
    }

    #[test]
    fn solids_have_no_holes() {
        let mut bad = Vec::new();
        for seed in 0..500 {
            for n in [8, 15, 18, 24] {
                let pts = chiseled(Vec3::ZERO, Vec3::new(0.4, 0.35, 0.38), n, seed);
                // Rocks are flattened at the foot.
                let flat: Vec<Vec3> = pts.iter().map(|p| Vec3::new(p.x, p.y.max(-0.19), p.z)).collect();
                if [&pts, &flat].iter().any(|q| { let h = hull(q); open_edges(&h) > 0 || !wraps(&h, q) }) {
                    bad.push(format!("{n} cuts, seed {seed}"));
                }
            }
        }
        // A point in the middle of a face is not a corner.
        let mut cube: Vec<Vec3> = (0..8).map(|i| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32)).collect();
        cube.push(Vec3::new(0.5, 1.0, 0.5));
        assert_eq!(hull(&cube).iter().map(|(_, f)| f.len()).collect::<Vec<_>>(), vec![4; 6]);
        assert!(bad.is_empty(), "{} with holes: {:?}", bad.len(), &bad[..bad.len().min(12)]);
    }
}
