//! Painted surfaces: tiling textures of overlapping brush dabs, multiplied with the vertex
//! colors, plus the soft mist and the ripples of the lakes. All generated.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::mesh::rnd;
use crate::terrain::{fbm, smoothstep};

/// What a surface is painted as.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Paint {
    Grass,
    /// Autumn: dry grass under fallen leaves.
    Litter,
    /// Burnt ground, cracked.
    Ash,
    /// Marsh: soft clumps.
    Moss,
    Snow,
    Dirt,
    Stone,
    /// Desert: sand combed by the wind.
    Sand,
    /// The floor of a cave: worn stone.
    Cave,
}

const N: usize = 1024;

struct Canvas(Vec<Vec3>);

impl Canvas {
    /// One brush stroke, wrapping round the edges: an ellipse that thins towards its end,
    /// streaked by the bristles.
    fn dab(&mut self, at: Vec2, ang: f32, l: f32, w: f32, col: Vec3, op: f32) {
        let (s, c) = ang.sin_cos();
        let (rx, ry) = ((l * c.abs() + w * s.abs()).ceil() as i32, (l * s.abs() + w * c.abs()).ceil() as i32);
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let (u, v) = ((dx as f32 * c + dy as f32 * s) / l, (dy as f32 * c - dx as f32 * s) / w);
                let e = u * u + (v / (1.0 - 0.45 * (u * 0.5 + 0.5))).powi(2);
                if e >= 1.0 {
                    continue;
                }
                let a = op * (1.0 - smoothstep(0.55, 1.0, e)) * (0.85 + 0.15 * (v * 9.0 + at.x).sin());
                let i = ((at.y as i32 + dy).rem_euclid(N as i32) as usize) * N + (at.x as i32 + dx).rem_euclid(N as i32) as usize;
                self.0[i] = self.0[i].lerp(col, a);
            }
        }
    }
}

/// The texture for a surface. Its average is a little under white; materials lift it back.
pub fn image(kind: Paint) -> Image {
    let seed = kind as u32 * 100 + 7;
    // Strokes, their length and width in pixels, and how much their brightness varies.
    let (count, len, wid, vary, tint) = match kind {
        Paint::Grass => (15_000, 42.0, 9.0, 0.52, 0.14),
        Paint::Litter => (9_000, 40.0, 10.0, 0.44, 0.14),
        Paint::Ash => (5_000, 60.0, 20.0, 0.46, 0.05),
        Paint::Moss => (8_000, 34.0, 18.0, 0.50, 0.12),
        Paint::Snow => (2_600, 110.0, 32.0, 0.15, -0.05),
        Paint::Dirt => (6_000, 42.0, 15.0, 0.36, 0.12),
        Paint::Stone => (3_600, 74.0, 21.0, 0.34, 0.08),
        Paint::Sand => (5_000, 90.0, 15.0, 0.20, 0.06),
        Paint::Cave => (4_200, 66.0, 26.0, 0.42, -0.05),
    };
    let mid = if kind == Paint::Snow { 0.86 } else { 0.78 };
    let mut cv = Canvas(vec![Vec3::splat(mid); N * N]);
    for k in 0..count {
        let r = |q| rnd(k, q, seed);
        let at = Vec2::new(r(1), r(2)) * N as f32;
        let l = mid + (r(3) - 0.5) * vary;
        let warm = (r(4) - 0.5) * tint;
        let ang = match kind {
            // Blades lean mostly one way; snow lies in wind-blown sweeps.
            Paint::Grass | Paint::Litter => 1.57 + (r(5) - 0.5) * 1.3,
            Paint::Snow => 0.35 + (r(5) - 0.5) * 0.7,
            Paint::Sand => 0.25 + (r(5) - 0.5) * 0.5,
            _ => r(5) * TAU,
        };
        let s = 0.3 + 0.4 * r(6);
        cv.dab(at, ang, len * s, wid * s, Vec3::new(l + warm, l, l - warm), 0.6);
    }
    match kind {
        Paint::Litter => {
            for k in 0..900 {
                let r = |q| rnd(k, q, seed + 40);
                let at = Vec2::new(r(1), r(2)) * N as f32;
                let (ang, s) = (r(3) * TAU, 7.0 + 7.0 * r(4));
                let col = [Vec3::new(1.0, 0.66, 0.42), Vec3::new(1.0, 0.86, 0.45), Vec3::new(0.86, 0.46, 0.36), Vec3::new(0.62, 0.50, 0.44)][(r(5) * 4.0) as usize % 4];
                cv.dab(at + Vec2::new(2.0, 3.0), ang, s, s * 0.6, Vec3::splat(0.45), 0.5);
                cv.dab(at, ang, s, s * 0.6, col, 0.95);
                cv.dab(at, ang, s * 0.9, 1.2, col * 0.75, 0.8);
            }
        }
        Paint::Ash => {
            // Cracks: wandering dark lines with a paler lip.
            for k in 0..46 {
                let mut at = Vec2::new(rnd(k, 1, seed + 60), rnd(k, 2, seed + 60)) * N as f32;
                let mut a = rnd(k, 3, seed + 60) * TAU;
                for j in 0..26 {
                    a += (rnd(k * 40 + j, 4, seed + 60) - 0.5) * 1.1;
                    let w = 2.6 * (1.0 - j as f32 / 26.0) + 0.8;
                    let step = Vec2::from_angle(a) * 9.0;
                    let p = (at + step * 0.5).rem_euclid(Vec2::splat(N as f32));
                    cv.dab(p + Vec2::new(0.0, w + 1.0), a, 8.0, w, Vec3::splat(0.95), 0.35);
                    cv.dab(p, a, 8.0, w, Vec3::splat(0.30), 0.9);
                    at += step;
                }
            }
        }
        Paint::Sand => {
            // Ripples: long wavering crests, each with its shaded side.
            const ROWS: i32 = 30;
            for k in 0..ROWS {
                for j in 0..64 {
                    let u = j as f32 / 64.0;
                    // Whole waves only, so the rows meet at the edge of the tile.
                    let bend = 9.0 * (u * TAU * 2.0 + k as f32 * 0.7).sin() + 5.0 * (u * TAU * 5.0 + k as f32 * 1.9).sin();
                    let gone = fbm(u * 6.0 + 3.0 * (k % 5) as f32, k as f32 * 0.35, seed + 70);
                    if gone < 0.42 || !(0.04..0.96).contains(&u) && rnd(k, 9, seed) < 0.5 {
                        continue;
                    }
                    let at = Vec2::new(u, (k as f32 + 0.5) / ROWS as f32) * N as f32 + Vec2::new(0.0, bend);
                    cv.dab(at + Vec2::new(0.0, 5.0), 0.0, 13.0, 4.5, Vec3::new(0.62, 0.58, 0.56), 0.30);
                    cv.dab(at, 0.0, 13.0, 3.5, Vec3::new(0.97, 0.95, 0.90), 0.34);
                }
            }
        }
        Paint::Dirt => {
            // Small stones: a shadow, a body and a highlight.
            for k in 0..170 {
                let r = |q| rnd(k, q, seed + 50);
                let (at, s) = (Vec2::new(r(1), r(2)) * N as f32, 4.0 + 7.0 * r(3) * r(3));
                cv.dab(at + Vec2::new(0.3, 0.4) * s, 0.4, s * 1.25, s, Vec3::splat(0.50), 0.7);
                cv.dab(at, 0.4, s * 1.1, s * 0.85, Vec3::new(0.86, 0.87, 0.88), 0.95);
                cv.dab(at - Vec2::splat(0.25) * s, 0.4, s * 0.5, s * 0.35, Vec3::ONE, 0.8);
            }
        }
        _ => {}
    }
    tiling(N, cv.0.iter().map(|c| [c.x, c.y, c.z, 1.0]).collect())
}

/// Soft drifting mist: a cloud that fades out before the edge of its square.
pub fn mist() -> Image {
    const M: usize = 128;
    let px = (0..M * M)
        .map(|i| {
            let p = Vec2::new((i % M) as f32 + 0.5, (i / M) as f32 + 0.5) / M as f32 * 2.0 - 1.0;
            let puffs = smoothstep(0.25, 0.75, fbm(p.x * 2.2 + 9.0, p.y * 2.2, 71));
            let a = (1.0 - smoothstep(0.1, 1.0, p.length())) * (0.35 + 0.65 * puffs);
            [1.0, 1.0, 1.0, a]
        })
        .collect();
    tiling(M, px)
}

/// The soft dark patch under things that stand on the ground.
pub fn contact() -> Image {
    const M: usize = 64;
    let px = (0..M * M)
        .map(|i| {
            let p = Vec2::new((i % M) as f32 + 0.5, (i / M) as f32 + 0.5) / M as f32 * 2.0 - 1.0;
            [1.0, 1.0, 1.0, 1.0 - smoothstep(0.35, 1.0, p.length())]
        })
        .collect();
    tiling(M, px)
}

/// Small waves as a normal map: a few sine swells that repeat exactly over the tile.
pub fn ripples() -> Image {
    const M: usize = 256;
    let waves: Vec<(f32, f32, f32, f32)> = (0..14)
        .map(|k| {
            let r = |q| rnd(k, q, 83);
            let (fx, fy) = ((r(1) * 11.0).round() - 5.0, (r(2) * 11.0).round() - 5.0);
            (fx, fy, r(3) * TAU, 1.0 / (2.0 + fx.abs() + fy.abs()))
        })
        .collect();
    let px = (0..M * M)
        .map(|i| {
            let (x, y) = ((i % M) as f32 / M as f32 * TAU, (i / M) as f32 / M as f32 * TAU);
            let mut g = Vec2::ZERO;
            for &(fx, fy, ph, amp) in &waves {
                g += Vec2::new(fx, fy) * amp * (x * fx + y * fy + ph).cos();
            }
            let n = Vec3::new(-g.x * 0.10, -g.y * 0.10, 1.0).normalize() * 0.5 + 0.5;
            [n.x, n.y, n.z, 1.0]
        })
        .collect();
    tiling(M, px)
}

/// A repeating linear image with box-filtered mip levels, so nothing shimmers far away.
pub(crate) fn tiling(n: usize, mut level: Vec<[f32; 4]>) -> Image {
    let mut data = Vec::with_capacity(n * n * 16 / 3);
    let (mut size, mut levels) = (n, 0);
    loop {
        data.extend(level.iter().flatten().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        levels += 1;
        if size == 1 {
            break;
        }
        let h = size / 2;
        level = (0..h * h)
            .map(|i| {
                let k = i / h * 2 * size + i % h * 2;
                std::array::from_fn(|c| (level[k][c] + level[k + 1][c] + level[k + size][c] + level[k + size + 1][c]) / 4.0)
            })
            .collect();
        size = h;
    }
    let mut img = Image::new_uninit(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    img
}
