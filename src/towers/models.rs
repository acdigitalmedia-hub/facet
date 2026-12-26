//! What each special tower looks like: one function per tower, giving its parts.

use super::*;

/// The names with a model of their own.
#[cfg(test)]
pub const ALL: &[&str] = &[
    "Frostfire", "Venom Spire", "Sky Lance", "Stormheart", "Prism", "Obsidian Eye", "Sunshard", "Ember Crown", "Glacier Arc", "Gilded Idol", "Inferno", "Tempest",
    "Philosopher's Stone", "All-Seeing Eye", "Wayfinder", "Bloodstone", "Skyreaver",
];

pub fn model(name: &str) -> Option<Model> {
    let (parts, foot) = match name {
        "Frostfire" => (frostfire(), Foot::Special),
        "Venom Spire" => (venom_spire(), Foot::Special),
        "Sky Lance" => (sky_lance(), Foot::Special),
        "Prism" => (prism(), Foot::Special),
        "Sunshard" => (sunshard(), Foot::Special),
        "Glacier Arc" => (glacier_arc(), Foot::Special),
        "Gilded Idol" => (gilded_idol(), Foot::Special),
        "Bloodstone" => (bloodstone(), Foot::Special),
        "Inferno" => (inferno(), Foot::Ascended),
        "Tempest" => (tempest(), Foot::Ascended),
        "Philosopher's Stone" => (philosophers_stone(), Foot::Ascended),
        "All-Seeing Eye" => (all_seeing_eye(), Foot::Ledge),
        "Stormheart" => (stormheart(), Foot::Special),
        "Obsidian Eye" => (obsidian_eye(), Foot::Special),
        "Ember Crown" => (ember_crown(), Foot::Special),
        "Wayfinder" => (wayfinder(), Foot::Special),
        "Skyreaver" => (skyreaver(), Foot::Ascended),
        _ => return None,
    };
    Some(Model { parts, foot })
}

/// Copper with verdigris gathering low and in the joints; the tops are rubbed bright.
fn copper(p: Vec3) -> Col {
    let v = smoothstep(0.52, 0.72, fbm(p.x * 6.0 + 3.0, p.y * 5.0 + p.z * 6.0, 5)) * (1.0 - smoothstep(0.5, 1.3, p.y)) * 0.8;
    mixc(lin([0.90, 0.50, 0.28]), lin([0.30, 0.55, 0.47]), v)
}

/// A dark stone, split by the storm inside it, held in a copper cage.
fn stormheart() -> Vec<Part> {
    const HEART: f32 = 0.86;
    // The cage bulges from the base ring to the cap: (radius, height) along a bar.
    let bar = |t: f32| (0.27 + 0.18 * (t * PI).sin().max(0.0).powf(0.8) - 0.19 * t.powf(3.0), 0.25 + t * 1.08);
    let angle = |i: i32| i as f32 / 6.0 * TAU + 0.26;
    let mut cage = Mb::default();
    for i in 0..6 {
        let a = angle(i);
        let pts: Vec<(Vec3, f32)> = (0..=8).map(|k| {
            let t = k as f32 / 8.0;
            let (r, y) = bar(t);
            (Vec3::from_angle_y(a, r, y), 0.025 - 0.006 * t)
        }).collect();
        tube(&mut cage, &pts, 5, &copper);
    }
    hoop(&mut cage, 0.28, 0.27, 0.032, &copper);
    hoop(&mut cage, bar(0.52).0 + 0.008, bar(0.52).1, 0.018, &copper);
    hoop(&mut cage, bar(1.0).0, bar(1.0).1, 0.030, &copper);
    tube(&mut cage, &[(Vec3::Y * 1.32, 0.10), (Vec3::Y * 1.38, 0.085), (Vec3::Y * 1.42, 0.03), (Vec3::Y * 1.60, 0.016), (Vec3::Y * 1.64, 0.034), (Vec3::Y * 1.69, 0.004)], 6, &copper);

    // Shards round a glowing core, split along the borders between directions.
    let axes: Vec<Vec3> = (0..9).map(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 9.0;
        Vec3::from_angle_y(i as f32 * 2.399_963 + 0.7 * rnd(i, 4, 11), (1.0 - y * y).sqrt(), y)
    }).collect();
    let size = Vec3::new(0.32, 0.38, 0.32);
    let dark = lin([0.15, 0.14, 0.25]);
    let mut shards = Mb::default();
    for (i, ax) in axes.iter().enumerate() {
        let u = ax.cross(if ax.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
        let v = ax.cross(u);
        let mut pts = vec![*ax * (1.02 + 0.08 * rnd(i as i32, 1, 5)) * size];
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU;
            let side = u * a.cos() + v * a.sin();
            let mut ang = 0.05;
            while ang < 1.3 {
                let d = *ax * f32::cos(ang) + side * f32::sin(ang);
                if axes.iter().enumerate().any(|(j, o)| j != i && o.dot(d) > ax.dot(d)) {
                    break;
                }
                ang += 0.02;
            }
            let ang = ang * 0.76;
            let d = *ax * ang.cos() + side * ang.sin();
            pts.push(d * (0.92 + 0.1 * rnd(i as i32, k + 10, 5)) * size);
            pts.push(d * 0.55 * size);
        }
        solid(&mut shards, &pts, 0.018, 1.5, &|p, n| shade(dark, 0.6 + 0.35 * smoothstep(-0.3, 0.35, p.y) + 0.25 * n.y.max(0.0)));
    }
    let mut core = Mb::default();
    solid(&mut core, &chiseled(Vec3::ZERO, size * 0.80, 12, 3), 0.01, 1.0, &|p, _| mixc([1.9, 0.62, 0.02, 1.0], [2.6, 1.25, 0.06, 1.0], smoothstep(-0.25, 0.25, p.y)));

    // Jagged threads from the heart to the cage, and one up the rod.
    let bolts = |set: i32| {
        let mut mb = Mb::default();
        for i in [set, set + 3] {
            let a = angle(i);
            let (r, y) = bar(0.3 + 0.4 * rnd(i, 2, 17));
            bolt(&mut mb, Vec3::from_angle_y(a + 0.5, 0.28, HEART + (rnd(i, 3, 17) - 0.5) * 0.3), Vec3::from_angle_y(a, r, y), 0.12, i);
        }
        if set == 2 {
            bolt(&mut mb, Vec3::Y * 1.16, Vec3::Y * 1.68, 0.08, 9);
        }
        mb
    };
    let hot = Surface::Glow([1.0, 0.92, 0.55], 9.0);
    let mut parts = vec![
        Part::new("cage", Surface::Metal, cage),
        Part::new("heart", Surface::Stone, shards).at(0.0, HEART, 0.0).moves(Motion::Spin(0.5)).with(vec![
            Part::new("core", Surface::Bright, core).moves(Motion::Swell(0.12)),
        ]),
    ];
    parts.extend((0..3).map(|i| Part::new("sparks", hot, bolts(i)).moves(Motion::Spark(i))));
    parts
}

/// A jagged thread of lightning.
fn bolt(mb: &mut Mb, from: Vec3, to: Vec3, jag: f32, seed: i32) {
    let pts: Vec<(Vec3, f32)> = (0..=7).map(|k| {
        let t = k as f32 / 7.0;
        let j = |q: u32| (rnd(seed * 20 + k, q as i32, 23) - 0.5) * jag * (t * PI).sin().max(0.0);
        (from.lerp(to, t) + Vec3::new(j(1), j(2), j(3)), 0.013 * (1.0 - 0.5 * t))
    }).collect();
    tube(mb, &pts, 3, &|_| WHITE);
}

/// A claw of black volcanic glass holding a violet eye.
fn obsidian_eye() -> Vec<Part> {
    const EYE: f32 = 0.84;
    let glass = |p: Vec3| shade(lin([0.105, 0.085, 0.15]), 0.6 + 0.9 * smoothstep(0.3, 1.2, p.y));
    let mut claw = Mb::default();
    // Talons stand behind and beside the eye, leaving the front open.
    for (i, a) in [0.15f32, 1.05, 2.09, 2.99].into_iter().enumerate() {
        let a = -a;
        let tall = if i == 1 || i == 2 { 1.0 } else { 0.86 };
        let pts: Vec<(Vec3, f32)> = (0..=8).map(|k| {
            let t = k as f32 / 8.0;
            let r = 0.22 + 0.20 * (t * PI * 0.95).sin().max(0.0).powf(0.8) - 0.04 * t * t;
            (Vec3::from_angle_y(a, r, 0.20 + 1.06 * tall * t), 0.072 * (1.0 - t).powf(0.7) + 0.003)
        }).collect();
        tube(&mut claw, &pts, 5, &glass);
    }
    // Low splinters round the foot, also in front.
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU + 0.3;
        let (p, h) = (Vec3::from_angle_y(a, 0.23, 0.24), 0.14 + 0.12 * rnd(i, 1, 61));
        let mut pts: Vec<Vec3> = ring(0.055, 0.0, 5, a).into_iter().map(|q| p + q).collect();
        pts.push(p + Vec3::from_angle_y(a, 0.07, h));
        solid(&mut claw, &pts, 0.008, 1.8, &|q, _| glass(q + Vec3::Y * 0.3));
    }
    let mut white = Mb::default();
    ball(&mut white, 0.235, &|n| mixc(lin([0.17, 0.09, 0.26]), lin([0.50, 0.34, 0.62]), smoothstep(-0.2, 0.9, n.z)));
    let mut iris = Mb::default();
    lens(&mut iris, 20, 0.235, 0.64, 0.64, 0.014, [1.3, 0.22, 2.3, 1.0], [0.10, 0.01, 0.40, 1.0]);
    let mut pupil = Mb::default();
    lens(&mut pupil, 20, 0.249, 0.13, 0.50, 0.010, [0.004, 0.002, 0.008, 1.0], [0.004, 0.002, 0.008, 1.0]);
    vec![
        Part::new("claw", Surface::Gloss([0.30, 0.12, 0.45], 0.02), claw),
        Part::new("eye", Surface::Gloss([0.45, 0.2, 0.7], 0.10), white).at(0.0, EYE, 0.0).moves(Motion::Look).facing(0.6).with(vec![
            Part::new("iris", Surface::Bright, iris),
            Part::new("pupil", Surface::Gloss([0.0; 3], 0.0), pupil).moves(Motion::Narrow),
        ]),
    ]
}

/// A black iron crown full of embers.
fn ember_crown() -> Vec<Part> {
    const R: f32 = 0.335;
    const POINTS: usize = 6;
    // Iron glows a dull red low down, where the embers lie against it.
    let iron = |p: Vec3, n: Vec3| mixc(lin([0.62, 0.20, 0.08]), lin([0.26, 0.24, 0.27]), smoothstep(0.40, 0.62, p.y + 0.12 * n.y));
    let mut crown = Mb::default();
    lathe(&mut crown, &[(R - 0.03, 0.42), (R + 0.02, 0.40), (R + 0.05, 0.58), (R + 0.02, 0.60)], 24, &iron);
    for i in 0..POINTS {
        let a = (i as f32 + 0.5) / POINTS as f32 * TAU;
        let (d, s) = (Vec3::from_angle_y(a, 1.0, 0.0), Vec3::from_angle_y(a + PI / 2.0, 1.0, 0.0));
        let foot = d * (R + 0.012);
        let mut pts = Vec::new();
        for (y, w, out, t) in [(0.55, 0.125, 0.0, 0.028), (0.70, 0.085, 0.028, 0.024)] {
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pts.push(foot + d * (out + sz * t) + s * w * sx + Vec3::Y * y);
            }
        }
        pts.push(foot + d * 0.075 + Vec3::Y * 1.0);
        solid(&mut crown, &pts, 0.014, 1.5, &iron);
        // Three legs carry it.
        if i % 2 == 0 {
            tube(&mut crown, &[(d * 0.27 + Vec3::Y * 0.23, 0.045), (d * 0.31 + Vec3::Y * 0.33, 0.03), (d * 0.33 + Vec3::Y * 0.44, 0.04)], 6, &|p| iron(p, Vec3::ZERO));
        }
    }
    let gold = lin([1.0, 0.62, 0.24]);
    hoop(&mut crown, R + 0.045, 0.585, 0.017, &|_| gold);
    hoop(&mut crown, R + 0.012, 0.41, 0.017, &|_| gold);

    let (mut coals, mut bed) = (Mb::default(), Mb::default());
    lathe(&mut bed, &[(0.0, 0.40), (R - 0.02, 0.42), (R - 0.02, 0.52), (0.0, 0.56)], 16, &|p, _| mixc([2.2, 0.45, 0.04, 1.0], [0.7, 0.05, 0.01, 1.0], p.xz().length() / R));
    for i in 0..11 {
        let t = (i as f32 + 0.5) / 11.0;
        let p = Vec3::from_angle_y(i as f32 * 2.4, 0.27 * t.sqrt(), 0.585 - 0.05 * t);
        let s = 0.055 + 0.03 * rnd(i, 3, 71);
        solid(&mut coals, &chiseled(p, Vec3::new(s, s * 0.8, s), 9, 71 + i as u32), 0.008, 2.2, &|q, n| shade(lin([0.20, 0.11, 0.10]), 0.7 + 0.8 * n.y.max(0.0) + q.y * 0.1));
    }
    let tongues = |set: usize| {
        let mut mb = Mb::default();
        for i in (set..POINTS).step_by(2) {
            let d = Vec3::from_angle_y(i as f32 / POINTS as f32 * TAU, 1.0, 0.0);
            flame(&mut mb, d * 0.21, 0.36 + 0.14 * rnd(i as i32, 5, 73), 0.062, d * 0.05, i as i32);
        }
        if set == 0 {
            flame(&mut mb, Vec3::ZERO, 0.62, 0.095, Vec3::ZERO, 9);
        }
        Part::new("flames", Surface::Bright, mb).at(0.0, 0.55, 0.0).moves(Motion::Flame)
    };
    vec![
        Part::new("crown", Surface::Metal, crown),
        Part::new("bed", Surface::Bright, bed),
        Part::new("coals", Surface::Stone, coals),
        tongues(0),
        tongues(1),
    ]
}

/// A jade compass: its needle finds the road.
fn wayfinder() -> Vec<Part> {
    let jade = |p: Vec3, n: Vec3| {
        let vein = smoothstep(0.50, 0.62, fbm(p.x * 5.0 + p.y * 7.0, p.z * 5.0 + 9.0, 81));
        shade(mixc(lin([0.10, 0.48, 0.38]), lin([0.30, 0.78, 0.62]), vein), 0.75 + 0.35 * n.y.max(0.0))
    };
    let mut bowl = Mb::default();
    lathe(&mut bowl, &[(0.0, 0.24), (0.15, 0.24), (0.12, 0.32), (0.20, 0.38), (0.36, 0.47), (0.415, 0.60), (0.42, 0.66), (0.355, 0.66), (0.33, 0.60), (0.0, 0.60)], 28, &jade);
    let gold = lin([1.0, 0.76, 0.34]);
    let mut dial = Mb::default();
    hoop(&mut dial, 0.388, 0.665, 0.018, &|_| gold);
    // An eight-pointed star inlaid in the dial.
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let long = if i % 2 == 0 { 0.32 } else { 0.21 };
        let (d, s) = (Vec3::from_angle_y(a, 1.0, 0.0), Vec3::from_angle_y(a + PI / 2.0, 1.0, 0.0));
        let y = Vec3::Y * 0.595;
        solid(&mut dial, &[y, y + d * 0.10 + s * 0.055, y + d * 0.10 - s * 0.055, y + d * long, y + Vec3::Y * 0.026, y + d * 0.09 + Vec3::Y * 0.020], 0.006, 1.2, &|_, n| shade(gold, if n.dot(s) > 0.0 { 1.0 } else { 0.55 }));
    }
    tube(&mut dial, &[(Vec3::Y * 0.60, 0.035), (Vec3::Y * 0.70, 0.012), (Vec3::Y * 0.76, 0.008)], 8, &|_| gold);
    // Milestones: small standing stones round the rim, and a lit cap for each that is earned.
    let place = |i: usize| Vec3::from_angle_y(PI / 2.0 - i as f32 / STONES as f32 * TAU, 0.388, 0.66);
    let mut stones = Mb::default();
    for i in 0..STONES {
        let p = place(i);
        let mut pts = Vec::new();
        for (y, w) in [(-0.02, 0.040), (0.13, 0.032)] {
            pts.extend(ring(w, y, 5, i as f32).into_iter().map(|q| q + p));
        }
        solid(&mut stones, &pts, 0.008, 1.3, &|q, _| shade(lin([0.60, 0.62, 0.58]), 0.6 + (q.y - 0.64) * 3.0));
    }
    let lit = (1..=STONES).map(|n| {
        let mut mb = Mb::default();
        for i in 0..n {
            let p = place(i) + Vec3::Y * 0.165;
            let pts: Vec<Vec3> = ring(0.034, 0.0, 4, i as f32).into_iter().chain([Vec3::Y * 0.055, Vec3::Y * -0.03]).map(|q| q + p).collect();
            solid(&mut mb, &pts, 0.004, 1.0, &|_, _| WHITE);
        }
        mb
    }).collect();
    let mut caps = Part::new("milestones", Surface::Glow([0.10, 1.0, 0.60], 2.6), Mb::default()).moves(Motion::Milestones);
    caps.meshes = lit;

    let half = |z: f32, w: f32| {
        let mut mb = Mb::default();
        solid(&mut mb, &[Vec3::X * w, Vec3::X * -w, Vec3::Y * 0.028, Vec3::Y * -0.022, Vec3::Z * z], 0.008, 1.3, &|_, n| if n.x > 0.0 { [2.0, 0.20, 0.06, 1.0] } else { [1.0, 0.07, 0.03, 1.0] });
        mb
    };
    let mut tail = Mb::default();
    solid(&mut tail, &[Vec3::X * 0.055, Vec3::X * -0.055, Vec3::Y * 0.028, Vec3::Y * -0.022, Vec3::Z * -0.26], 0.008, 1.3, &|_, n| shade(lin([0.86, 0.84, 0.78]), 0.7 + 0.4 * n.y.max(0.0)));
    vec![
        Part::new("bowl", Surface::Gloss([0.05, 0.35, 0.26], 0.18), bowl),
        Part::new("dial", Surface::Metal, dial),
        Part::new("stones", Surface::Stone, stones),
        caps,
        Part::new("tail", Surface::Metal, tail).at(0.0, 0.80, 0.0).moves(Motion::Needle).with(vec![Part::new("needle", Surface::Bright, half(0.40, 0.070)).moves(Motion::Swell(0.10))]),
    ]
}

/// Milestones round the Wayfinder's rim, and the road cells in range that light each one.
const STONES: usize = 8;
pub const ROAD_PER_STONE: usize = 3;

/// A bird of prey of crystal blades, above a tall perch.
fn skyreaver() -> Vec<Part> {
    let (deep, bright, ice) = (lin([0.20, 0.14, 0.66]), lin([0.42, 0.34, 1.0]), lin([0.62, 0.86, 1.0]));
    // Dark along the back, pale at the tips.
    let mut perch = Mb::default();
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + 0.3;
        let h = if i == 0 { 0.62 } else { 0.24 + 0.22 * rnd(i, 1, 91) };
        let off = if i == 0 { 0.0 } else { 0.13 };
        let c = Vec3::from_angle_y(a, off, 0.36);
        let w = if i == 0 { 0.085 } else { 0.06 };
        let mut pts: Vec<Vec3> = ring(w, 0.0, 6, a).into_iter().map(|q| c + q).collect();
        pts.extend(ring(w * 0.8, h * 0.8, 6, a).into_iter().map(|q| c + q + Vec3::from_angle_y(a, off * 0.35, 0.0)));
        pts.push(c + Vec3::from_angle_y(a, off * 0.5, h));
        solid(&mut perch, &pts, 0.01, 1.6, &|p, _| mixc(deep, ice, smoothstep(0.35, 1.05, p.y)));
    }
    let mut body = Mb::default();
    let tone = |p: Vec3, n: Vec3| mixc(mixc(deep, bright, smoothstep(-0.6, 0.8, n.y)), ice, smoothstep(0.24, 0.36, p.z));
    // Breast and back, then neck and head.
    solid(&mut body, &[
        Vec3::new(0.0, 0.10, 0.02), Vec3::new(0.0, -0.13, 0.05), Vec3::new(0.10, 0.02, 0.08), Vec3::new(-0.10, 0.02, 0.08),
        Vec3::new(0.0, 0.07, 0.20), Vec3::new(0.05, -0.02, 0.21), Vec3::new(-0.05, -0.02, 0.21), Vec3::new(0.0, 0.01, -0.24),
        Vec3::new(0.055, 0.03, -0.10), Vec3::new(-0.055, 0.03, -0.10),
    ], 0.012, 1.4, &tone);
    solid(&mut body, &[
        Vec3::new(0.0, 0.155, 0.22), Vec3::new(0.062, 0.10, 0.23), Vec3::new(-0.062, 0.10, 0.23), Vec3::new(0.0, 0.03, 0.17),
        Vec3::new(0.0, 0.08, 0.12), Vec3::new(0.0, 0.11, 0.33), Vec3::new(0.0, 0.045, 0.44), Vec3::new(0.03, 0.07, 0.31), Vec3::new(-0.03, 0.07, 0.31),
    ], 0.008, 1.4, &tone);
    for (x, z) in [(-0.13f32, -0.43f32), (0.0, -0.46), (0.13, -0.43)] {
        blade(&mut body, Vec3::new(x * 0.2, 0.01, -0.16), Vec3::new(x, 0.02, z), Vec3::X, 0.052, 0.014, &|p, _| mixc(bright, ice, smoothstep(-0.24, -0.44, p.z)));
    }
    let mut eyes = Mb::default();
    for x in [-1.0, 1.0] {
        solid(&mut eyes, &chiseled(Vec3::new(0.046 * x, 0.118, 0.255), Vec3::splat(0.018), 8, 5), 0.002, 1.0, &|_, _| WHITE);
    }
    let wing = |side: f32| {
        let mut mb = Mb::default();
        // Leading edge, then feathers fanning back from it.
        blade(&mut mb, Vec3::new(0.0, 0.0, 0.08), Vec3::new(0.40 * side, 0.09, 0.10), Vec3::Z, 0.055, 0.026, &|p, _| mixc(bright, ice, smoothstep(0.18, 0.40, p.x.abs())));
        for i in 0..5 {
            let t = i as f32 / 4.0;
            let from = Vec3::new((0.03 + 0.25 * t) * side, 0.005 + 0.05 * t, 0.06);
            let to = Vec3::new((0.11 + 0.27 * t) * side, 0.02 + 0.055 * t, -0.26 + 0.20 * t);
            let along = Vec3::new(1.0, 0.18 * side, 0.3 * side).normalize();
            blade(&mut mb, from, to, along, 0.046, 0.012, &|p, _| mixc(mixc(deep, bright, t), ice, smoothstep(0.02, -0.24, p.z)));
        }
        Part::new(if side < 0.0 { "left wing" } else { "right wing" }, Surface::Gloss([0.16, 0.12, 1.0], 0.40), mb).at(0.055 * side, 0.03, 0.02).moves(Motion::Flap(side))
    };
    vec![
        Part::new("perch", Surface::Gloss([0.12, 0.12, 1.0], 0.30), perch),
        Part::new("bird", Surface::Gloss([0.16, 0.12, 1.0], 0.40), body).at(0.0, 1.38, 0.0).moves(Motion::Aim(0.035)).facing(0.6).with(vec![
            wing(-1.0),
            wing(1.0),
            Part::new("eyes", Surface::Glow([0.6, 1.0, 1.0], 8.0), eyes),
        ]),
    ]
}


// ---- The other specials ----

const GOLD: [f32; 3] = [1.0, 0.74, 0.30];

/// Deep blue at the foot, near white at the tips.
fn ice(p: Vec3, y0: f32, y1: f32) -> Col {
    mixc(lin([0.20, 0.48, 0.86]), lin([0.86, 0.96, 1.0]), smoothstep(y0, y1, p.y))
}

/// Gold, darker where it faces down.
fn gold(n: Vec3) -> Col {
    shade(lin(GOLD), 0.70 + 0.35 * n.y)
}

/// One crystal split in two: ice on the left, fire on the right, a pink seam between.
fn frostfire() -> Vec<Part> {
    let outline = [(0.20, 0.12), (0.52, 0.25), (0.92, 0.215)];
    // Half of a crystal, on one side of the split.
    let half = |mb: &mut Mb, side: f32, top: f32, col: &dyn Fn(Vec3, Vec3) -> Col| {
        let mut pts = vec![Vec3::new(side * 0.03, top, 0.0)];
        for (j, (y, r)) in outline.into_iter().enumerate() {
            for k in 0..=5 {
                let a = (k as f32 / 5.0 - 0.5) * PI;
                let r = r * (0.92 + 0.16 * rnd(k, j as i32, 101));
                pts.push(Vec3::new(side * (0.022 + a.cos().max(0.0) * r), y, a.sin() * r));
            }
        }
        solid(mb, &pts, 0.012, 1.4, col);
    };
    let mut cold = Mb::default();
    half(&mut cold, -1.0, 1.36, &|p, _| ice(p, 0.25, 1.2));
    for (i, (y, z, up)) in [(0.24, 0.10, 0.42), (0.24, -0.12, 0.62), (0.50, 0.02, 0.46), (0.24, 0.02, 0.30)].into_iter().enumerate() {
        crystal(&mut cold, Vec3::new(-0.14, y, z), Vec3::new(-0.36, y + up, z * 1.8), 0.065, i as i32, &|p, _| ice(p, 0.25, 1.0));
    }
    let mut hot = Mb::default();
    half(&mut hot, 1.0, 1.16, &|p, n| shade(mixc(lin([1.0, 0.62, 0.16]), lin([0.78, 0.10, 0.05]), smoothstep(0.25, 1.05, p.y)), 0.85 + 0.2 * n.y));
    let mut flames = Mb::default();
    for (i, (x, y, z, h, w)) in [(0.20, 0.0, 0.10, 0.52, 0.070), (0.20, 0.02, -0.12, 0.60, 0.070), (0.27, 0.0, 0.0, 0.46, 0.075), (0.17, 0.40, 0.09, 0.44, 0.060), (0.13, 0.52, -0.05, 0.50, 0.060)].into_iter().enumerate() {
        flame(&mut flames, Vec3::new(x, y, z), h, w, Vec3::new(0.06, 0.0, z * 0.3), i as i32 * 3);
    }
    let mut seam = Mb::default();
    let mut pts = vec![Vec3::new(0.02, 1.24, 0.0), Vec3::new(-0.02, 1.24, 0.0)];
    for (y, r) in outline {
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            pts.push(Vec3::new(sx * 0.02, y, sz * (r + 0.012)));
        }
    }
    solid(&mut seam, &pts, 0.005, 1.0, &|_, _| [2.8, 0.42, 1.35, 1.0]);
    vec![
        Part::new("ice", Surface::Gloss([0.25, 0.6, 1.0], 0.18), cold).moves(Motion::Part(-1.0)),
        Part::new("fire", Surface::Gloss([1.0, 0.22, 0.03], 0.45), hot).moves(Motion::Part(1.0)).with(vec![Part::new("flames", Surface::Bright, flames).at(0.0, 0.28, 0.0).moves(Motion::Flame)]),
        Part::new("seam", Surface::Bright, seam).moves(Motion::Swell(0.05)),
    ]
}

/// A twisted green spire with a stone snake round it.
fn venom_spire() -> Vec<Part> {
    let green = |p: Vec3| mixc(lin([0.08, 0.26, 0.10]), lin([0.48, 0.86, 0.24]), smoothstep(0.3, 1.35, p.y));
    let mut spire = Mb::default();
    for s in 0..3 {
        let pts: Vec<(Vec3, f32)> = (0..=14).map(|i| {
            let t = i as f32 / 14.0;
            (Vec3::from_angle_y(s as f32 / 3.0 * TAU + t * 6.0, 0.115 * (1.0 - t) + 0.004, 0.20 + 1.18 * t), 0.105 * (1.0 - t).powf(0.75) + 0.006)
        }).collect();
        tube(&mut spire, &pts, 6, &green);
    }
    // Three rows of thorns; their lit tips slide out in turn.
    let mut tips: Vec<Mb> = (0..3).map(|_| Mb::default()).collect();
    for (row, tip) in tips.iter_mut().enumerate() {
        for k in 0..4 {
            let a = (k as f32 + row as f32 * 0.37) / 4.0 * TAU + 0.5;
            let y = 0.50 + row as f32 * 0.24;
            let reach = 0.37 - row as f32 * 0.075;
            let (from, to) = (Vec3::from_angle_y(a, 0.06, y), Vec3::from_angle_y(a, reach, y + 0.17));
            thorn(&mut spire, from, to, 0.055, Vec3::Y * -0.03, &green);
            thorn(tip, from.lerp(to, 0.66), from.lerp(to, 1.10), 0.026, Vec3::ZERO, &|_| WHITE);
        }
    }
    let scales = |p: Vec3| {
        let band = 0.5 + 0.5 * (p.z.atan2(p.x) * 9.0).sin();
        shade(mixc(lin([0.42, 0.36, 0.34]), lin([0.84, 0.77, 0.64]), smoothstep(0.3, 0.7, band)), 0.7 + 0.4 * smoothstep(0.25, 1.0, p.y))
    };
    let mut snake = Mb::default();
    let coil = |t: f32| Vec3::from_angle_y(PI / 2.0 - (1.0 - t) * 2.15 * TAU, 0.31 - 0.10 * t, 0.29 + 0.68 * t);
    let mut body: Vec<(Vec3, f32)> = (0..=40).map(|i| { let t = i as f32 / 40.0; (coil(t), 0.012 + 0.046 * smoothstep(0.0, 0.3, t)) }).collect();
    body.push((Vec3::new(-0.05, 1.02, 0.27), 0.046));
    body.push((Vec3::new(-0.01, 1.03, 0.32), 0.040));
    tube(&mut snake, &body, 6, &scales);
    solid(&mut snake, &[
        Vec3::new(-0.045, 1.05, 0.25), Vec3::new(0.045, 1.05, 0.25), Vec3::new(-0.070, 1.03, 0.33), Vec3::new(0.070, 1.03, 0.33), Vec3::new(-0.045, 1.085, 0.32), Vec3::new(0.045, 1.085, 0.32),
        Vec3::new(-0.028, 1.02, 0.44), Vec3::new(0.028, 1.02, 0.44), Vec3::new(-0.030, 0.985, 0.43), Vec3::new(0.030, 0.985, 0.43), Vec3::new(-0.045, 0.99, 0.28), Vec3::new(0.045, 0.99, 0.28),
    ], 0.008, 1.5, &|p, n| shade(scales(p), 0.9 + 0.3 * n.y));
    let mut lit = Mb::default();
    for x in [-1.0, 1.0] {
        thorn(&mut snake, Vec3::new(0.022 * x, 0.995, 0.41), Vec3::new(0.022 * x, 0.92, 0.41), 0.011, Vec3::ZERO, &|_| lin([0.96, 0.95, 0.86]));
        solid(&mut lit, &chiseled(Vec3::new(0.052 * x, 1.062, 0.355), Vec3::splat(0.017), 8, 3), 0.002, 1.0, &|_, _| WHITE);
    }
    let mut parts = vec![
        Part::new("spire", Surface::Gloss([0.2, 0.8, 0.1], 0.10), spire),
        Part::new("snake", Surface::Stone, snake),
        Part::new("snake eyes", Surface::Glow([0.75, 1.0, 0.10], 4.0), lit),
    ];
    parts.extend(tips.into_iter().enumerate().map(|(i, m)| Part::new("thorn tips", Surface::Glow([0.45, 1.0, 0.08], 2.4), m).moves(Motion::Wave(i as f32))));
    for (i, x) in [-0.022, 0.022].into_iter().enumerate() {
        let mut drop = Mb::default();
        egg(&mut drop, Vec3::ZERO, Vec3::new(0.018, 0.026, 0.018), (6, 8), &|_| WHITE);
        parts.push(Part::new("drip", Surface::Glow([0.45, 1.0, 0.08], 2.4), drop).at(x, 0.90, 0.41).moves(Motion::Drip(i as f32 * 0.5)));
    }
    parts
}

/// A silver-blue lance on a swivel.
fn sky_lance() -> Vec<Part> {
    let silver = lin([0.74, 0.82, 0.92]);
    let mut stand = Mb::default();
    lathe(&mut stand, &[(0.0, 0.22), (0.20, 0.22), (0.17, 0.30), (0.095, 0.36), (0.070, 0.54), (0.125, 0.61), (0.0, 0.64)], 16, &|p, n| shade(silver, 0.45 + 0.3 * n.y + 0.4 * p.y));
    let (deep, pale) = (lin([0.16, 0.50, 0.90]), lin([0.78, 0.96, 1.0]));
    // The lance itself lies along +Z.
    let mut lance = Mb::default();
    let along = |p: Vec3, n: Vec3| shade(mixc(deep, pale, smoothstep(-0.05, 0.42, p.z)), 0.9 + 0.2 * n.y);
    blade(&mut lance, Vec3::new(0.0, 0.0, -0.02), Vec3::new(0.0, 0.0, 0.52), Vec3::X, 0.105, 0.080, &along);
    for side in [-1.0f32, 1.0] {
        blade(&mut lance, Vec3::new(0.03 * side, 0.0, -0.14), Vec3::new(0.215 * side, 0.05, -0.42), Vec3::new(0.85, 0.0, 0.5 * side), 0.070, 0.022, &|p, _| mixc(deep, pale, smoothstep(0.08, 0.26, p.x.abs())));
    }
    let mut haft = Mb::default();
    let metal = |p: Vec3| shade(silver, 0.9 + 0.8 * p.y);
    tube(&mut haft, &[(Vec3::Z * -0.44, 0.006), (Vec3::Z * -0.38, 0.044), (Vec3::Z * -0.32, 0.032), (Vec3::Z * -0.10, 0.040), (Vec3::Z * -0.08, 0.078), (Vec3::Z * -0.01, 0.084), (Vec3::Z * 0.03, 0.055)], 10, &metal);
    let mut yoke = Mb::default();
    for x in [-1.0f32, 1.0] {
        tube(&mut yoke, &[(Vec3::new(0.0, -0.16, 0.0), 0.030), (Vec3::new(0.095 * x, -0.13, 0.0), 0.034), (Vec3::new(0.130 * x, -0.04, -0.02), 0.030), (Vec3::new(0.115 * x, 0.055, -0.04), 0.024)], 6, &metal);
    }
    let mut core = Mb::default();
    egg(&mut core, Vec3::new(0.0, 0.070, -0.045), Vec3::new(0.045, 0.045, 0.070), (6, 10), &|_| WHITE);
    let mut lance = Part::new("lance", Surface::Gloss([0.12, 0.6, 1.0], 0.35), lance).moves(Motion::Kick).with(vec![Part::new("haft", Surface::Metal, haft), Part::new("core", Surface::Glow([0.25, 0.85, 1.0], 4.5), core)]);
    lance.at.rotation = Quat::from_rotation_x(-0.5);
    vec![Part::new("stand", Surface::Metal, stand), Part::new("yoke", Surface::Metal, yoke).at(0.0, 0.80, 0.0).moves(Motion::Aim(0.0)).facing(1.15).with(vec![lance])]
}

/// The colors a prism makes, as light.
const RAINBOW: [Col; 6] = [[2.2, 0.10, 0.08, 1.0], [2.2, 0.75, 0.05, 1.0], [1.7, 1.6, 0.10, 1.0], [0.15, 1.6, 0.25, 1.0], [0.10, 0.60, 2.3, 1.0], [1.0, 0.15, 2.2, 1.0]];

/// How long the Prism's rays are built; they are stretched to the towers they reach.
pub const RAY: f32 = 0.4;

/// A glass prism in three thin arms.
fn prism() -> Vec<Part> {
    const Y: f32 = 0.84;
    // A flat side faces the camera.
    let corner = |k: usize| k as f32 / 3.0 * TAU - PI / 2.0;
    let mut glass = Mb::default();
    let mut pts = Vec::new();
    for (y, r) in [(-0.33, 0.24), (0.33, 0.29)] {
        pts.extend((0..3).map(|k| Vec3::from_angle_y(corner(k), r, y)));
    }
    solid(&mut glass, &pts, 0.022, 1.0, &|_, n| shade(lin([0.70, 1.0, 0.93]), 0.55 + 0.7 * n.dot(Vec3::new(-0.5, 0.7, 0.5)).max(0.0)));
    let silver = lin([0.80, 0.90, 0.90]);
    let mut arms = Mb::default();
    for k in 0..3 {
        let a = corner(k);
        let pts = [(0.20, 0.22, 0.044), (0.30, 0.32, 0.038), (0.355, 0.55, 0.031), (0.375, 0.90, 0.027), (0.345, 1.14, 0.026), (0.27, 1.22, 0.028), (0.22, 1.20, 0.004)];
        tube(&mut arms, &pts.map(|(r, y, w)| (Vec3::from_angle_y(a, r, y), w)), 7, &|p| shade(silver, 0.55 + 0.4 * p.y));
        tube(&mut arms, &[(Vec3::from_angle_y(a, 0.345, 0.50), 0.020), (Vec3::from_angle_y(a, 0.20, 0.48), 0.024), (Vec3::from_angle_y(a, 0.15, 0.51), 0.004)], 7, &|p| shade(silver, 0.55 + 0.4 * p.y));
    }
    // The light it splits, held inside as a stack of colored panes.
    let mut light = Mb::default();
    for (i, c) in RAINBOW.iter().enumerate() {
        let y = 0.20 - i as f32 * 0.08;
        let pts: Vec<Vec3> = [y - 0.024, y + 0.024].into_iter().flat_map(|y| (0..3).map(move |k| Vec3::from_angle_y(corner(k), 0.215, y))).collect();
        // Kept below full light so the colors stay deep.
        let most = c[0].max(c[1]).max(c[2]);
        solid(&mut light, &pts, 0.004, 1.0, &|_, _| [c[0] / most * 0.75, c[1] / most * 0.75, c[2] / most * 0.75, 1.0]);
    }
    let mut parts = vec![
        Part::new("arms", Surface::Metal, arms),
        Part::new("light", Surface::Bright, light).at(0.0, Y, 0.0).moves(Motion::Swell(0.10)),
        Part::new("glass", Surface::Glass, glass).at(0.0, Y, 0.0),
    ];
    for n in 0..5 {
        let mut ray = Mb::default();
        for (i, c) in RAINBOW.iter().enumerate() {
            let x = i as f32 - 2.5;
            tube(&mut ray, &[(Vec3::new(x * 0.008, 0.0, RAY * 0.16), 0.004), (Vec3::new(x * 0.026, 0.0, RAY), 0.013)], 3, &|p| shade(*c, 0.42 - 0.6 * p.z));
        }
        parts.push(Part::new("ray", Surface::Beam, ray).at(0.0, Y, 0.0).moves(Motion::Ray(n)));
    }
    parts
}

/// A splinter of a star over a broken ring of rays.
fn sunshard() -> Vec<Part> {
    const HEART: f32 = 0.84;
    let hot = |p: Vec3, _: Vec3| mixc(lin([1.0, 0.86, 0.30]), lin([1.0, 0.52, 0.02]), smoothstep(0.10, 0.46, p.length()));
    let mut star = Mb::default();
    for (i, (x, y, z, w)) in [(0.05, 0.58, 0.0, 0.105), (-0.27, 0.30, 0.03, 0.080), (0.30, 0.20, 0.05, 0.080), (0.0, 0.18, 0.30, 0.070), (-0.05, 0.22, -0.28, 0.075), (0.0, -0.52, 0.0, 0.095), (-0.26, -0.10, 0.10, 0.062), (0.22, -0.14, -0.10, 0.062)].into_iter().enumerate() {
        let to = Vec3::new(x, y, z);
        crystal(&mut star, to * -0.12, to, w, i as i32, &hot);
    }
    const RAYS: i32 = 14;
    // The ring is broken in two places.
    let whole = |i: i32| !matches!(i.rem_euclid(RAYS), 3 | 4 | 10);
    let mut rays = Mb::default();
    let brass = |p: Vec3| shade(lin(GOLD), 0.85 + p.y);
    for i in 0..RAYS {
        let a = i as f32 / RAYS as f32 * TAU;
        if !whole(i) {
            continue;
        }
        let d = Vec3::from_angle_y(a, 1.0, 0.0);
        let long = if i % 2 == 0 { 0.470 } else { 0.40 };
        blade(&mut rays, d * 0.24, d * long + Vec3::Y * 0.05, Vec3::from_angle_y(a + PI / 2.0, 1.0, 0.0), 0.062, 0.022, &|_, n| gold(n));
    }
    for (from, to) in [(5, 9), (11, 16)] {
        let steps = (to - from) * 3;
        let pts: Vec<(Vec3, f32)> = (0..=steps).map(|k| {
            let i = from as f32 - 0.35 + (to as f32 - from as f32 + 0.7) * k as f32 / steps as f32;
            (Vec3::from_angle_y(i / RAYS as f32 * TAU, 0.255, 0.0), 0.034)
        }).collect();
        tube(&mut rays, &pts, 6, &brass);
    }
    vec![
        Part::new("star", Surface::Gloss([1.0, 0.36, 0.0], 0.38), star).at(0.0, HEART, 0.0).moves(Motion::Swell(0.16)),
        Part::new("rays", Surface::Metal, rays).at(0.0, 0.50, 0.0).moves(Motion::Spin(0.45)),
    ]
}

/// Two horns of ice with lightning climbing between them.
fn glacier_arc() -> Vec<Part> {
    // How far out the horns stand at each height.
    let bend = |t: f32| (0.25 + 0.15 * (t * PI * 0.9).sin() - 0.17 * t * t, 0.20 + 1.15 * t);
    let mut horns = Mb::default();
    let mut tips = Mb::default();
    for s in [-1.0f32, 1.0] {
        let pts: Vec<(Vec3, f32)> = (0..=12).map(|i| {
            let t = i as f32 / 12.0;
            let (x, y) = bend(t);
            (Vec3::new(s * x, y, 0.0), 0.100 * (1.0 - t).powf(0.7) + 0.010)
        }).collect();
        tube(&mut horns, &pts, 6, &|p| ice(p, 0.25, 1.25));
        // Spurs along the back of each horn.
        for (i, t) in [0.14f32, 0.32, 0.50].into_iter().enumerate() {
            let (x, y) = bend(t);
            let out = 0.445 - 0.02 * i as f32;
            crystal(&mut horns, Vec3::new(s * (x - 0.01), y, 0.0), Vec3::new(s * out, y + 0.25, 0.03), 0.045, i as i32, &|p, _| ice(p, 0.3, 1.0));
        }
        let (x, y) = bend(1.0);
        solid(&mut tips, &chiseled(Vec3::new(s * x, y, 0.0), Vec3::splat(0.030), 10, 7), 0.004, 1.0, &|_, _| WHITE);
    }
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + PI / 6.0;
        let foot = Vec3::from_angle_y(a, 0.16, 0.22);
        crystal(&mut horns, foot, foot + Vec3::from_angle_y(a, 0.07, 0.16 + 0.12 * rnd(i, 2, 111)), 0.045, i, &|p, _| ice(p, 0.2, 0.55));
    }
    let light = Surface::Glow([0.40, 0.80, 1.0], 7.0);
    let mut parts = vec![Part::new("horns", Surface::Gloss([0.18, 0.55, 1.0], 0.22), horns), Part::new("tips", light, tips)];
    for (i, t) in [0.99f32, 0.86, 0.70].into_iter().enumerate() {
        let (x, y) = bend(t);
        let mut mb = Mb::default();
        bolt(&mut mb, Vec3::new(-x, y, 0.0), Vec3::new(x, y, 0.0), 0.15, 31 + i as i32);
        bolt(&mut mb, Vec3::new(x, y, 0.0), Vec3::new(-x, y, 0.0), 0.15, 41 + i as i32);
        parts.push(Part::new("arc", light, mb).moves(Motion::Spark(i as i32)));
    }
    parts
}

/// Kills at which the Gilded Idol's pile grows, and how many coins it then holds.
pub const COINS: [(u32, usize); 6] = [(1, 3), (10, 7), (25, 12), (60, 18), (120, 25), (250, 32)];

/// A squat golden idol.
fn gilded_idol() -> Vec<Part> {
    let gold = |p: Vec3, n: Vec3| shade(lin([1.0, 0.72, 0.26]), (0.55 + 0.45 * smoothstep(0.2, 1.0, p.y)) * (0.85 + 0.3 * n.y));
    let mut idol = Mb::default();
    // A block with its own width at the bottom and top: (y, half width, back, front).
    let block = |mb: &mut Mb, x: f32, bevel: f32, ends: [(f32, f32, f32, f32); 2]| {
        let pts: Vec<Vec3> = ends.into_iter().flat_map(|(y, w, b, f)| [Vec3::new(x - w, y, -b), Vec3::new(x + w, y, -b), Vec3::new(x - w, y, f), Vec3::new(x + w, y, f)]).collect();
        solid(mb, &pts, bevel, 1.3, &gold);
    };
    block(&mut idol, 0.0, 0.040, [(0.22, 0.205, 0.17, 0.17), (0.62, 0.165, 0.14, 0.13)]); // body
    block(&mut idol, 0.0, 0.045, [(0.58, 0.225, 0.17, 0.18), (1.06, 0.245, 0.18, 0.17)]); // head
    block(&mut idol, 0.0, 0.020, [(0.90, 0.235, 0.05, 0.225), (0.99, 0.225, 0.05, 0.215)]); // brow
    block(&mut idol, 0.0, 0.014, [(0.72, 0.050, 0.0, 0.245), (0.93, 0.028, 0.0, 0.215)]); // nose
    block(&mut idol, 0.0, 0.012, [(0.61, 0.150, 0.0, 0.205), (0.655, 0.150, 0.0, 0.205)]); // chin
    for x in [-1.0, 1.0] {
        block(&mut idol, 0.265 * x, 0.014, [(0.66, 0.030, 0.06, 0.06), (0.92, 0.035, 0.08, 0.08)]); // ears
        // Arms folded on the belly.
        tube(&mut idol, &[(Vec3::new(0.17 * x, 0.55, 0.02), 0.055), (Vec3::new(0.235 * x, 0.42, 0.07), 0.052), (Vec3::new(0.17 * x, 0.36, 0.17), 0.046), (Vec3::new(0.045 * x, 0.40, 0.19), 0.044)], 7, &|p| gold(p, Vec3::ZERO));
    }
    // A stepped headdress.
    block(&mut idol, 0.0, 0.020, [(1.03, 0.180, 0.13, 0.13), (1.14, 0.160, 0.11, 0.11)]);
    block(&mut idol, 0.0, 0.016, [(1.12, 0.105, 0.08, 0.08), (1.22, 0.085, 0.06, 0.06)]);
    solid(&mut idol, &[Vec3::new(-0.05, 1.20, 0.0), Vec3::new(0.05, 1.20, 0.0), Vec3::new(0.0, 1.20, -0.05), Vec3::new(0.0, 1.20, 0.05), Vec3::Y * 1.38], 0.006, 1.2, &gold);
    // The mouth: a dark slot with teeth.
    let mut dark = Mb::default();
    solid(&mut dark, &[Vec3::new(-0.12, 0.665, 0.10), Vec3::new(0.12, 0.665, 0.10), Vec3::new(-0.12, 0.715, 0.10), Vec3::new(0.12, 0.715, 0.10), Vec3::new(-0.12, 0.665, 0.187), Vec3::new(0.12, 0.665, 0.187), Vec3::new(-0.12, 0.715, 0.187), Vec3::new(0.12, 0.715, 0.187)], 0.004, 1.0, &|_, _| lin([0.22, 0.10, 0.05]));

    // Coins: first at its feet, then heaped round the ledge, clear of the level stones.
    let coin = |mb: &mut Mb, i: usize| {
        let r = |q| rnd(i as i32, q, 121);
        let (p, tilt) = if i < 5 {
            (Vec3::new((i as f32 - 2.0) * 0.095, 0.25, 0.245), Quat::from_rotation_x(0.25 * r(1)))
        } else {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let k = (i - 5) / 2;
            // Heaps of a few coins each, going back along both sides.
            let a = PI / 2.0 + side * (0.98 + (k / 5) as f32 * 0.55 + 0.20 * (r(1) - 0.5));
            (Vec3::from_angle_y(a, 0.385 + 0.05 * (r(2) - 0.5), 0.10 + (k % 5) as f32 * 0.024), Quat::from_rotation_z(0.3 * (r(3) - 0.5)) * Quat::from_rotation_x(0.3 * (r(4) - 0.5)))
        };
        let mut flat = Mb::default();
        lathe(&mut flat, &[(0.0, 0.0), (0.046, 0.0), (0.046, 0.018), (0.0, 0.022)], 9, &|_, n| gold(Vec3::Y, n));
        mb.add(&flat, Transform::from_translation(p).with_rotation(tilt));
    };
    let mut pile = Part::new("coins", Surface::Metal, Mb::default()).moves(Motion::Coins);
    pile.meshes = COINS.iter().map(|c| { let mut mb = Mb::default(); (0..c.1).for_each(|i| coin(&mut mb, i)); mb }).collect();
    let mut parts = vec![Part::new("idol", Surface::Metal, idol), Part::new("mouth", Surface::Stone, dark), pile];
    for x in [-1.0, 1.0] {
        let mut gem = Mb::default();
        solid(&mut gem, &chiseled(Vec3::ZERO, Vec3::new(0.058, 0.044, 0.035), 12, 9), 0.004, 1.0, &|_, n| mixc([0.02, 0.55, 0.22, 1.0], [0.25, 2.2, 0.95, 1.0], smoothstep(-0.4, 0.9, n.y)));
        parts.push(Part::new("gem eye", Surface::Bright, gem).at(0.115 * x, 0.83, 0.185).moves(Motion::Swell(0.45)));
    }
    parts
}

/// A heart of red stone in thorny roots.
fn bloodstone() -> Vec<Part> {
    let blood = |p: Vec3, n: Vec3| shade(mixc(lin([0.18, 0.01, 0.04]), lin([0.47, 0.03, 0.09]), smoothstep(-0.28, 0.26, p.y)), 0.8 + 0.3 * n.y);
    let mut heart = Mb::default();
    for (x, y, r, seed) in [(-0.095, 0.10, 0.165, 3), (0.090, 0.07, 0.150, 8)] {
        let mut pts = chiseled(Vec3::new(x, y, 0.0), Vec3::new(r, r * 1.1, r * 1.02), 18, seed);
        pts.push(Vec3::new(0.025, -0.30, 0.03));
        solid(&mut heart, &pts, 0.012, 1.5, &blood);
    }
    for (x, z, h, lean) in [(-0.05, 0.0, 0.17, -0.05), (0.05, -0.03, 0.15, 0.07)] {
        tube(&mut heart, &[(Vec3::new(x, 0.16, z), 0.050), (Vec3::new(x + lean * 0.4, 0.16 + h * 0.7, z), 0.040), (Vec3::new(x + lean, 0.16 + h, z), 0.044)], 8, &|p| blood(p, Vec3::ZERO));
    }
    // Veins run over the surface: find it by looking out from the middle.
    let skin: Vec<[Vec3; 3]> = heart.triangles().collect();
    let out = |d: Vec3| skin.iter().filter_map(|t| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let s = n.dot(t[0]) / n.dot(d);
        let p = d * s;
        let inside = (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(p - t[i]).dot(n) >= -1e-9);
        (s.is_finite() && s > 0.0 && inside).then_some(s)
    }).fold(0.05f32, f32::max);
    let mut veins = Mb::default();
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + 0.35;
        let len = if i % 2 == 0 { 9 } else { 6 };
        let pts: Vec<(Vec3, f32)> = (0..=len).map(|k| {
            let t = k as f32 / 9.0;
            let d = Vec3::from_angle_y(a + 0.5 * (rnd(i, k, 131) - 0.5), (0.15 + t * 2.3).sin(), (0.15 + t * 2.3).cos()).normalize();
            (d * out(d), 0.013 * (1.0 - 0.6 * k as f32 / len as f32))
        }).collect();
        tube(&mut veins, &pts, 4, &|p| mixc([1.6, 0.05, 0.10, 1.0], [2.6, 0.30, 0.22, 1.0], smoothstep(-0.2, 0.25, p.y)));
    }
    let bark = |p: Vec3| shade(mixc(lin([0.20, 0.10, 0.11]), lin([0.40, 0.22, 0.20]), smoothstep(0.25, 1.0, p.y)), 0.9 + 0.3 * fbm(p.x * 9.0, p.y * 9.0 + p.z * 5.0, 7));
    let mut roots = Mb::default();
    for i in 0..7 {
        // The two in front stay low so the heart shows.
        let a = PI / 2.0 + (i as f32 + 0.5) / 7.0 * TAU;
        let front = i == 0 || i == 6;
        let tall = if front { 0.42 } else { 0.86 + 0.12 * rnd(i, 1, 141) };
        let twist = if i % 2 == 0 { 0.5 } else { -0.4 };
        let at = |t: f32| Vec3::from_angle_y(a + twist * t, 0.24 + 0.16 * (t * PI * 0.80).sin() - 0.05 * t, 0.20 + tall * t);
        let pts: Vec<(Vec3, f32)> = (0..=8).map(|k| { let t = k as f32 / 8.0; (at(t), 0.052 * (1.0 - t).powf(0.7) + 0.004) }).collect();
        tube(&mut roots, &pts, 6, &bark);
        for (k, t) in [0.25f32, 0.48, 0.70].into_iter().enumerate() {
            let p = at(t);
            let d = Vec3::new(p.x, 0.0, p.z).normalize();
            let side = d.cross(Vec3::Y) * if k % 2 == 0 { 0.045 } else { -0.045 };
            thorn(&mut roots, p, p + d * 0.055 + side + Vec3::Y * 0.055, 0.020, Vec3::ZERO, &|q| shade(bark(q), 1.4));
        }
    }
    vec![
        Part::new("roots", Surface::Stone, roots),
        Part::new("heart", Surface::Gloss([0.8, 0.0, 0.03], 0.05), heart).at(0.0, 0.74, 0.0).moves(Motion::Beat).with(vec![Part::new("veins", Surface::Bright, veins).moves(Motion::Veins)]),
    ]
}

/// A bowl of lava under a whirling column of fire, ringed by ice.
fn inferno() -> Vec<Part> {
    let mut bowl = Mb::default();
    // Black rock, cracked: molten light shows in the seams low down.
    let rock = |p: Vec3, n: Vec3| shade(lin([0.17, 0.13, 0.14]), 0.75 + 0.5 * n.y.max(0.0) + 0.3 * p.y);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU + 0.2;
        let (d, s) = (Vec3::from_angle_y(a, 1.0, 0.0), Vec3::from_angle_y(a + PI / 2.0, 1.0, 0.0));
        let top = 0.74 + 0.14 * rnd(i, 1, 151);
        let mut pts = Vec::new();
        for (r, y, w) in [(0.17, 0.36, 0.060), (0.38, 0.60, 0.128), (0.41, top, 0.105)] {
            for sx in [-1.0, 1.0] {
                pts.push(d * r + s * w * sx + Vec3::Y * y);
                pts.push(d * (r - 0.085) + s * w * 0.85 * sx + Vec3::Y * (y + 0.03));
            }
        }
        solid(&mut bowl, &pts, 0.014, 1.7, &rock);
    }
    let mut lava = Mb::default();
    lathe(&mut lava, &[(0.0, 0.34), (0.15, 0.36), (0.365, 0.61), (0.33, 0.66), (0.0, 0.69)], 14, &|p, _| {
        let k = fbm(p.x * 7.0, p.z * 7.0 + p.y * 4.0, 9);
        mixc([1.5, 0.16, 0.01, 1.0], [2.9, 1.0, 0.10, 1.0], smoothstep(0.35, 0.65, k))
    });
    // Ropes of fire twisting round each other into one point.
    let mut column = Mb::default();
    for s in 0..4 {
        let pts: Vec<(Vec3, f32)> = (0..=14).map(|i| {
            let t = i as f32 / 14.0;
            let r = 0.155 * (1.0 - t).powf(0.7) * (1.0 + 0.35 * (t * 7.0).sin());
            (Vec3::from_angle_y(s as f32 / 4.0 * TAU + t * 6.5, r, 1.16 * t), 0.115 * (1.0 - t).powf(0.65) * (0.75 + 0.25 * (t * 9.0 + s as f32).cos()) + 0.003)
        }).collect();
        tube(&mut column, &pts, 6, &|p| {
            let t = p.y / 1.16;
            let (root, middle, tip) = ([3.2, 1.7, 0.30, 1.0], [2.5, 0.50, 0.03, 1.0], [1.0, 0.05, 0.01, 1.0]);
            if t < 0.35 { mixc(root, middle, (t / 0.35).max(0.0)) } else { mixc(middle, tip, (t - 0.35) / 0.65) }
        });
    }
    let mut licks = Mb::default();
    for i in 0..5 {
        let d = Vec3::from_angle_y((i as f32 + 0.5) / 5.0 * TAU, 1.0, 0.0);
        flame(&mut licks, d * 0.25, 0.30 + 0.12 * rnd(i, 1, 153), 0.050, d * 0.02, i);
    }
    let mut shards = Mb::default();
    for i in 0..5 {
        let p = Vec3::from_angle_y(i as f32 / 5.0 * TAU, 0.385, 0.05 * (i as f32 * 2.0).sin());
        let h = 0.13 + 0.05 * rnd(i, 2, 157);
        let mut pts = vec![p + Vec3::Y * h, p - Vec3::Y * h];
        pts.extend(ring(0.050, 0.02, 5, i as f32).into_iter().map(|q| p + q));
        solid(&mut shards, &pts, 0.005, 1.3, &|q, _| ice(q, -0.15, 0.15));
    }
    vec![
        Part::new("bowl", Surface::Stone, bowl),
        Part::new("lava", Surface::Bright, lava),
        Part::new("column", Surface::Bright, column).at(0.0, 0.66, 0.0).moves(Motion::Whirl(-2.6)),
        Part::new("licks", Surface::Bright, licks).at(0.0, 0.64, 0.0).moves(Motion::Flame),
        Part::new("ice shards", Surface::Gloss([0.25, 0.65, 1.0], 0.45), shards).at(0.0, 1.22, 0.0).moves(Motion::Spin(0.8)),
    ]
}

/// A storm cloud over three pylons.
fn tempest() -> Vec<Part> {
    const CLOUD: f32 = 1.55;
    let place = |i: i32| PI / 2.0 + 0.55 + i as f32 / 3.0 * TAU;
    let (mut frost, mut bands) = (Mb::default(), Mb::default());
    for i in 0..3 {
        let a = place(i);
        let (foot, top) = (Vec3::from_angle_y(a, 0.29, 0.24), Vec3::from_angle_y(a, 0.33, 1.10));
        crystal(&mut frost, foot, top, 0.088, i, &|p, _| ice(p, 0.25, 1.05));
        {
            let b = a + 0.42;
            crystal(&mut frost, Vec3::from_angle_y(b, 0.26, 0.24), Vec3::from_angle_y(b, 0.36, 0.58), 0.055, i + 5, &|p, _| ice(p, 0.25, 0.8));
        }
        // Copper bands hold each pylon, with a ball at the tip for the lightning.
        for (t, r) in [(0.28f32, 0.092), (0.54, 0.102)] {
            let mut band = Mb::default();
            lathe(&mut band, &[(r - 0.02, -0.025), (r + 0.012, -0.025), (r + 0.020, 0.0), (r + 0.012, 0.025), (r - 0.02, 0.025)], 8, &|p, _| copper(p + Vec3::Y * 1.2));
            bands.add(&band, Transform::from_translation(foot.lerp(top, t)).with_rotation(Quat::from_rotation_arc(Vec3::Y, (top - foot).normalize())));
        }
        egg(&mut bands, top - Vec3::Y * 0.02, Vec3::splat(0.036), (5, 7), &|_| copper(Vec3::Y * 1.3));
    }
    let mut cloud = Mb::default();
    for i in 0..8 {
        let (p, r) = if i == 0 {
            (Vec3::Y * 0.08, 0.27)
        } else {
            let a = i as f32 / 7.0 * TAU;
            (Vec3::from_angle_y(a, 0.245, 0.06 * (i as f32 * 1.9).sin()), 0.148 + 0.045 * rnd(i, 1, 161))
        };
        // Thunder-dark on top, lit from below by its own lightning.
        egg(&mut cloud, p, Vec3::new(r, r * 0.78, r), (7, 11), &|d| mixc(lin([0.62, 0.78, 1.0]), lin([0.30, 0.34, 0.50]), smoothstep(-0.9, 0.0, d.y + p.y)));
    }
    let bolts = (0..3).map(|i| {
        let mut mb = Mb::default();
        let top = Vec3::from_angle_y(place(i), 0.33, 1.10);
        bolt(&mut mb, Vec3::from_angle_y(place(i) + 0.3, 0.22, CLOUD), top, 0.16, 51 + i);
        bolt(&mut mb, Vec3::new(0.05, CLOUD, 0.0), Vec3::from_angle_y(place(i) + 1.0, 0.08, 0.38), 0.22, 61 + i);
        Part::new("lightning", Surface::Glow([0.60, 0.85, 1.0], 8.0), mb).moves(Motion::Spark(i))
    });
    let mut parts = vec![
        Part::new("pylons", Surface::Gloss([0.18, 0.55, 1.0], 0.22), frost),
        Part::new("bands", Surface::Metal, bands),
        Part::new("cloud", Surface::Stone, cloud).at(0.0, CLOUD, 0.0).moves(Motion::Spin(0.35)),
    ];
    parts.extend(bolts);
    parts
}

/// An ivory stone in three nested gold rings.
fn philosophers_stone() -> Vec<Part> {
    const Y: f32 = 1.36;
    let mut stand = Mb::default();
    lathe(&mut stand, &[(0.0, 0.36), (0.17, 0.36), (0.15, 0.42), (0.06, 0.48), (0.045, 0.62), (0.075, 0.68), (0.0, 0.70)], 16, &|_, n| gold(n));
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + PI / 2.0;
        tube(&mut stand, &[(0.05, 0.64, 0.030), (0.14, 0.68, 0.026), (0.19, 0.76, 0.020), (0.175, 0.85, 0.005)].map(|(r, y, w)| (Vec3::from_angle_y(a, r, y), w)), 6, &|_| gold(Vec3::ZERO));
    }
    let mut stone = Mb::default();
    solid(&mut stone, &chiseled(Vec3::ZERO, Vec3::new(0.185, 0.215, 0.185), 26, 12), 0.010, 1.3, &|p, _| mixc(lin([0.86, 0.72, 0.46]), lin([1.0, 0.98, 0.90]), smoothstep(-0.2, 0.12, p.y)));
    let mut parts = vec![Part::new("stand", Surface::Metal, stand), Part::new("stone", Surface::Gloss([1.0, 0.85, 0.50], 0.30), stone).at(0.0, Y, 0.0).moves(Motion::Swell(0.10))];
    for (k, (r, speed)) in [(0.265, 1.1), (0.355, -0.8), (0.442, 0.55)].into_iter().enumerate() {
        let mut hoops = Mb::default();
        // A flat band, with studs round it.
        lathe(&mut hoops, &[(r - 0.012, -0.030), (r + 0.012, -0.030), (r + 0.012, 0.030), (r - 0.012, 0.030)], 28, &|_, n| shade(lin(GOLD), 0.85 + 0.2 * n.y.abs()));
        let studs = 4 + 2 * k;
        for i in 0..studs {
            let p = Vec3::from_angle_y(i as f32 / studs as f32 * TAU, r, 0.0);
            solid(&mut hoops, &[p + Vec3::Y * 0.050, p - Vec3::Y * 0.050, p * (1.0 + 0.024 / r), p * (1.0 - 0.024 / r), p + Vec3::from_angle_y(i as f32 / studs as f32 * TAU + PI / 2.0, 0.032, 0.0), p - Vec3::from_angle_y(i as f32 / studs as f32 * TAU + PI / 2.0, 0.032, 0.0)], 0.004, 1.2, &|_, _| lin([1.0, 0.93, 0.72]));
        }
        parts.push(Part::new("ring", Surface::Metal, hoops).at(0.0, Y, 0.0).moves(Motion::Gyro(speed)));
    }
    parts
}

/// A great eye floating where the top of its pyramid would be, with three small ones round it.
fn all_seeing_eye() -> Vec<Part> {
    const EYE: f32 = 1.08;
    let bright_gold = |p: Vec3| shade(lin([1.0, 0.80, 0.36]), 0.80 + 0.2 * p.y);
    let mut frame = Mb::default();
    let bar = |mb: &mut Mb, a: Vec3, b: Vec3, w: f32| tube(mb, &[(a, w), (a.lerp(b, 0.5), w), (b, w)], 6, &bright_gold);
    // A side faces the camera, and the capstone floats above the eye.
    let corner = |k: usize, r: f32, y: f32| Vec3::from_angle_y(k as f32 / 4.0 * TAU + PI / 4.0, r, y);
    // Courses of violet stone, edged in gold.
    let mut walls = Mb::default();
    let wide = |y: f32| 0.435 - (y - 0.11) * 0.26;
    let courses = [0.09, 0.30, 0.50, 0.70];
    for y in courses.windows(2) {
        let pts: Vec<Vec3> = (0..4).flat_map(|k| [corner(k, wide(y[0]) - 0.012, y[0]), corner(k, wide(y[1]) - 0.012, y[1])]).collect();
        solid(&mut walls, &pts, 0.018, 1.5, &|p, n| shade(mixc(lin([0.27, 0.17, 0.42]), lin([0.50, 0.36, 0.70]), smoothstep(0.1, 0.7, p.y)), 0.85 + 0.25 * n.y));
    }
    for k in 0..4 {
        bar(&mut frame, corner(k, wide(0.11), 0.11), corner(k, wide(0.72), 0.72), 0.030);
        bar(&mut frame, corner(k, wide(0.71), 0.71), corner(k + 1, wide(0.71), 0.71), 0.026);
        egg(&mut frame, corner(k, wide(0.72), 0.72), Vec3::splat(0.040), (6, 8), &|d| gold(d));
    }
    let mut cap = Mb::default();
    let mut pts: Vec<Vec3> = (0..4).map(|k| corner(k, 0.165, 1.50)).collect();
    pts.push(Vec3::Y * 1.90);
    solid(&mut cap, &pts, 0.010, 1.3, &|p, n| shade(bright_gold(p), 0.75 + 0.25 * n.y));
    frame.add(&cap, Transform::default());

    let violet = |n: Vec3| mixc(lin([0.52, 0.36, 0.78]), lin([0.95, 0.90, 1.0]), smoothstep(-0.7, 0.7, n.z));
    let (bright, rim) = ([1.7, 0.42, 2.9, 1.0], [0.22, 0.02, 0.85, 1.0]);
    let black = [0.004, 0.002, 0.008, 1.0];
    let (mut white, mut iris, mut pupil) = (Mb::default(), Mb::default(), Mb::default());
    ball(&mut white, 0.262, &violet);
    lens(&mut iris, 20, 0.262, 0.68, 0.68, 0.015, bright, rim);
    lens(&mut pupil, 16, 0.277, 0.17, 0.44, 0.010, black, black);
    let mut halo = Mb::default();
    hoop(&mut halo, 0.390, 0.0, 0.012, &|_| gold(Vec3::Y));
    let small = (0..3).map(|i| {
        let (mut white, mut iris) = (Mb::default(), Mb::default());
        egg(&mut white, Vec3::ZERO, Vec3::splat(0.075), (6, 10), &violet);
        lens(&mut iris, 10, 0.075, 0.72, 0.72, 0.008, black, bright);
        let a = i as f32 / 3.0 * TAU;
        let mut eye = Part::new("small eye", Surface::Gloss([0.6, 0.35, 1.0], 0.15), white).moves(Motion::Glance(i as f32)).with(vec![Part::new("small iris", Surface::Bright, iris)]);
        eye.at = Transform::from_translation(Vec3::from_angle_y(a, 0.390, 0.0)).with_rotation(Quat::from_rotation_y(PI / 2.0 - a) * Quat::from_rotation_x(-0.4));
        eye
    }).collect();
    vec![
        Part::new("walls", Surface::Stone, walls),
        Part::new("pyramid", Surface::Metal, frame),
        Part::new("eye", Surface::Gloss([0.6, 0.35, 1.0], 0.15), white).at(0.0, EYE, 0.0).moves(Motion::Look).facing(0.6).with(vec![
            Part::new("iris", Surface::Bright, iris),
            Part::new("pupil", Surface::Gloss([0.0; 3], 0.0), pupil).moves(Motion::Narrow),
        ]),
        Part::new("small eyes", Surface::Metal, halo).at(0.0, 1.30, 0.0).moves(Motion::Spin(0.55)).with(small),
    ]
}
