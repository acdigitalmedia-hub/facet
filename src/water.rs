//! Lakes: a surface that follows the rounded shore, pale at the edge and dark in the middle,
//! with slow ripples.

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use facet_core::data::MapDef;

use crate::mesh::{lin, mixc, shade};
use crate::terrain::{fbm, smoothstep, Shore, WATER_Y};
use crate::theme::Theme;

/// Surface squares per world unit.
const FINE: i32 = 8;
/// How far past the shoreline the surface reaches (hidden under the bank).
const REACH: f32 = 0.35;

/// The lake surfaces of a map, or nothing if it has no water.
pub fn mesh(map: &MapDef, th: &Theme) -> Option<Mesh> {
    if map.wall_style != "water" || map.walls.is_empty() {
        return None;
    }
    let shore = Shore::new(map);
    let (nx, nz) = (((map.w + 2) * FINE + 1) as usize, ((map.h + 2) * FINE + 1) as usize);
    let at = |i: usize, j: usize| Vec2::new(i as f32 / FINE as f32 - 1.0, j as f32 / FINE as f32 - 1.0);
    let depth: Vec<f32> = (0..nx * nz).map(|k| { let p = at(k % nx, k / nx); shore.at(p.x, p.y) }).collect();
    let mut index = vec![u32::MAX; nx * nz];
    let (mut pos, mut col, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let deep = lin([th.water[0], th.water[1], th.water[2]]);
    let shallow = mixc(shade(deep, 1.9), lin(th.mud), 0.30);
    let foam = mixc(shade(deep, 2.0), [0.85, 0.9, 0.9, 1.0], 0.55);
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let quad = [j * nx + i, (j + 1) * nx + i, j * nx + i + 1, (j + 1) * nx + i + 1];
            if quad.iter().all(|&k| depth[k] > REACH) {
                continue;
            }
            let v = quad.map(|k| {
                if index[k] == u32::MAX {
                    index[k] = pos.len() as u32;
                    let (p, d) = (at(k % nx, k / nx), depth[k]);
                    let c = mixc(shallow, deep, smoothstep(0.0, 0.8, -d));
                    // The lapping edge: a broken pale line just inside the bank.
                    let wob = 0.10 * (fbm(p.x * 2.5, p.y * 2.5, 87) - 0.5);
                    let line = (1.0 - ((d + 0.10 + wob) / 0.07).abs()).max(0.0) * smoothstep(0.45, 0.75, fbm(p.x * 1.6, p.y * 1.6, 88));
                    let c = mixc(c, foam, line * 0.45);
                    pos.push([p.x, WATER_Y, p.y]);
                    col.push([c[0], c[1], c[2], 0.60 + (th.water[3] - 0.60).max(0.0) * smoothstep(0.0, 0.6, -d) + 0.1 * line]);
                    uv.push([p.x * 0.22, p.y * 0.22]);
                }
                index[k]
            });
            idx.extend([v[0], v[1], v[2], v[2], v[1], v[3]]);
        }
    }
    let n = pos.len();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// The lake material; `ripple` keeps its waves moving.
pub fn material(waves: Handle<Image>, th: &Theme) -> StandardMaterial {
    let lava = if th.embers { LinearRgba::rgb(2.2, 0.5, 0.06) } else { LinearRgba::BLACK };
    StandardMaterial {
        base_color: Color::WHITE,
        emissive: lava,
        perceptual_roughness: if th.ice { 0.22 } else { 0.10 },
        reflectance: 0.6,
        normal_map_texture: Some(waves),
        alpha_mode: AlphaMode::Blend,
        ..default()
    }
}

/// The current map's lake material (none on dry maps), and whether it is frozen still.
#[derive(Resource, Default)]
pub struct Lake(pub Option<(Handle<StandardMaterial>, bool)>);

pub fn ripple(time: Res<Time>, lake: Res<Lake>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let Some((h, false)) = &lake.0 else { return };
    if let Some(mut m) = mats.get_mut(h) {
        let t = time.elapsed_secs_wrapped();
        m.uv_transform = Affine2::from_translation(Vec2::new(t * 0.013 + 0.05 * (t * 0.21).sin(), t * 0.009 + 0.05 * (t * 0.17).cos()));
    }
}
