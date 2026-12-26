//! The generated sky: a cubemap for reflections and soft ambient light.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};

use crate::terrain::smoothstep;
use crate::theme::Theme;

fn f16_bits(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp <= 0 {
        return sign;
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    sign | ((exp as u16) << 10) | ((man >> 13) as u16)
}

fn lin3(c: [f32; 3]) -> Vec3 {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// A simple sky: zenith-to-horizon gradient, a bright sun, and dim ground below.
pub fn sky_cubemap(th: &Theme) -> Image {
    const N: usize = 64;
    let to_sun = {
        let (e, a) = (th.sun_angle.0.to_radians(), th.sun_angle.1.to_radians());
        Vec3::new(e.cos() * a.sin(), e.sin(), e.cos() * a.cos())
    };
    let horizon = lin3(th.fog) * 1.1;
    let zenith = lin3(th.fog).lerp(Vec3::new(0.12, 0.25, 0.6), 0.55);
    let ground = lin3(th.ground) * 0.5;
    let sun = lin3(th.sun);
    let mut data = Vec::with_capacity(N * N * 6 * 8);
    for face in 0..6 {
        for y in 0..N {
            for x in 0..N {
                let u = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let mut c = if d.y >= 0.0 { horizon.lerp(zenith, smoothstep(0.0, 0.6, d.y)) } else { horizon.lerp(ground, smoothstep(0.0, 0.15, -d.y)) };
                let s = d.dot(to_sun).max(0.0);
                c += sun * (s.powf(400.0) * 40.0 + s.powf(12.0) * 0.6);
                for ch in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&f16_bits(ch).to_le_bytes());
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}
