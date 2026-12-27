//! Ambient weather for each setting, and the light shifting from midday towards a golden
//! evening as a run goes on.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use facet_core::color::Color as CColor;
use facet_core::game::Phase;
use facet_core::save::Quality;

use crate::mesh::rnd;
use crate::theme::Theme;
use crate::view::{Board, Gfx};
use crate::{CamRig, Screen, Sim};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Snow,
    Leaf,
    Ember,
    Fog,
    Firefly,
    Mote,
    /// Sand on the wind.
    Sand,
}

/// One drifting weather particle.
#[derive(Component)]
pub struct Weather {
    kind: Kind,
    phase: f32,
    speed: f32,
    size: f32,
}

/// The board area weather wraps around in (x0, z0, x1, z1).
#[derive(Resource, Default)]
pub struct WeatherBounds(pub Vec4);

/// The theme's base lighting, before the evening shift.
#[derive(Resource, Clone)]
pub struct SunBase {
    pub color: Vec3,
    pub lux: f32,
    pub elev: f32,
    pub azim: f32,
    pub fog: Vec3,
    pub ambient: f32,
    pub center: Vec3,
    /// Under the earth, where no evening comes.
    pub cave: bool,
    /// Current blend towards evening (0..1), eased.
    pub t: f32,
}

impl SunBase {
    pub fn new(th: &Theme, center: Vec3) -> SunBase {
        SunBase {
            color: Vec3::from(th.sun),
            lux: th.sun_lux,
            elev: th.sun_angle.0.to_radians(),
            azim: th.sun_angle.1.to_radians(),
            fog: Vec3::from(th.fog),
            ambient: th.ambient_brightness,
            center,
            cave: th.cave,
            t: 0.0,
        }
    }
}

/// The light at a point of the run: 0 at its first wave, 1 at its last.
pub struct Evening {
    pub to_sun: Vec3,
    pub color: Vec3,
    pub lux: f32,
    pub ambient: f32,
}

/// Midday turning to a golden evening: lower, warmer, a touch dimmer, but never so dark or so
/// far round that enemies on the last wave are harder to see than on the first.
pub fn evening(base: &SunBase, t: f32) -> Evening {
    let t = if base.cave { 0.0 } else { t };
    let elev = (base.elev * (1.0 - 0.3 * t)).max(25f32.to_radians());
    // Drift towards the camera's side, away from the back of the board.
    let azim = base.azim + 0.3 * t * if base.azim > PI { 1.0 } else { -1.0 };
    Evening {
        to_sun: Vec3::new(elev.cos() * azim.sin(), elev.sin(), elev.cos() * azim.cos()),
        color: base.color.lerp(Vec3::new(1.0, 0.66, 0.42), 0.65 * t),
        lux: base.lux * (1.0 - 0.1 * t),
        ambient: base.ambient * (1.0 - 0.1 * t),
    }
}

/// Where the mist begins and where it hides everything, for a camera `dist` from its focus.
/// It moves with the camera, so the board is always clear and the land always fades out.
pub fn fog_range(dist: f32, size: f32) -> (f32, f32) {
    let start = dist + size * 0.6;
    (start, start + 55.0)
}

/// Spawns weather for a theme. Counts scale with graphics quality.
pub fn spawn(commands: &mut Commands, theme: &str, w: f32, h: f32, quality: Quality, gfx: &mut Gfx, mats: &mut Assets<StandardMaterial>) {
    let scale = match quality {
        Quality::Low => 0.0,
        Quality::Medium => 0.5,
        Quality::High => 1.0,
    };
    let area = (w + 8.0) * (h + 8.0) / (39.0 * 39.0);
    let n = |base: f32| (base * scale * area) as usize;
    let mut add = |commands: &mut Commands, kind: Kind, count: usize, col: CColor, style: u8, glow: f32, size: f32, y: (f32, f32)| {
        let m = if kind == Kind::Fog { gfx.mist.clone() } else { gfx.mat(mats, col, style, glow) };
        let mesh = match kind {
            Kind::Leaf | Kind::Sand => gfx.cube.clone(),
            Kind::Fog => gfx.sheet.clone(),
            _ => gfx.sphere.clone(),
        };
        for i in 0..count {
            let s = i as i32;
            let x = -4.0 + rnd(s, 1, kind as u32) * (w + 8.0);
            let z = -4.0 + rnd(s, 2, kind as u32) * (h + 8.0);
            let yy = y.0 + rnd(s, 3, kind as u32) * (y.1 - y.0);
            let sz = size * (0.7 + 0.6 * rnd(s, 4, kind as u32));
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(m.clone()),
                Transform::from_xyz(x, yy, z).with_scale(Vec3::splat(sz)),
                Weather { kind, phase: rnd(s, 5, kind as u32) * TAU, speed: 0.7 + 0.6 * rnd(s, 6, kind as u32), size: sz },
                NotShadowCaster,
                Board,
            ));
        }
    };
    match theme {
        "snow" => add(commands, Kind::Snow, n(650.0), CColor::new(1.0, 1.0, 1.0, 1.0), 2, 1.2, 0.04, (0.0, 12.0)),
        "autumn" => {
            for (k, col) in [CColor::new(0.9, 0.45, 0.12, 1.0), CColor::new(0.8, 0.22, 0.1, 1.0), CColor::new(0.95, 0.7, 0.2, 1.0)].into_iter().enumerate() {
                let _ = k;
                add(commands, Kind::Leaf, n(45.0), col, 1, 0.0, 1.0, (0.0, 9.0));
            }
        }
        "ash" => add(commands, Kind::Ember, n(220.0), CColor::new(1.0, 0.5, 0.15, 1.0), 2, 9.0, 0.035, (0.0, 9.0)),
        "marsh" => {
            add(commands, Kind::Fog, n(40.0).max(if scale > 0.0 { 8 } else { 0 }), CColor::new(0.85, 0.95, 0.9, 1.0), 5, 0.0, 1.0, (0.15, 0.5));
            add(commands, Kind::Firefly, n(70.0), CColor::new(0.75, 1.0, 0.35, 1.0), 2, 9.0, 0.035, (0.4, 1.8));
        }
        "desert" => add(commands, Kind::Sand, n(190.0), CColor::new(0.98, 0.84, 0.62, 1.0), 5, 0.0, 1.0, (0.05, 2.6)),
        "cavern" => {
            add(commands, Kind::Firefly, n(80.0), CColor::new(0.45, 0.95, 1.0, 1.0), 2, 7.0, 0.03, (0.4, 3.6));
        }
        _ => add(commands, Kind::Mote, n(120.0), CColor::new(1.0, 0.95, 0.7, 1.0), 2, 2.5, 0.025, (0.4, 4.0)),
    }
}

/// Moves weather particles and wraps them around the board.
pub fn update(time: Res<Time>, bounds: Res<WeatherBounds>, mut q: Query<(&Weather, &mut Transform)>) {
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let b = bounds.0;
    let wrap = |v: f32, lo: f32, hi: f32| if v < lo { v + (hi - lo) } else if v > hi { v - (hi - lo) } else { v };
    for (w, mut tf) in &mut q {
        let ph = w.phase;
        let sp = w.speed;
        let mut p = tf.translation;
        match w.kind {
            Kind::Snow => {
                p.y -= 0.9 * sp * dt;
                p.x += (0.35 + 0.25 * (t * 0.7 + ph).sin()) * dt;
                p.z += 0.15 * (t * 0.9 + ph).cos() * dt;
                if p.y < -0.2 {
                    p.y += 12.0;
                }
            }
            Kind::Leaf => {
                p.y -= 0.55 * sp * dt;
                p.x += (0.6 + 0.6 * (t * 1.1 + ph).sin()) * dt;
                p.z += 0.4 * (t * 0.8 + ph).cos() * dt;
                if p.y < -0.1 {
                    p.y += 9.0;
                }
                let s = w.size;
                tf.rotation = Quat::from_euler(EulerRot::XYZ, t * 2.0 * sp + ph, t * 1.3 + ph, (t * 1.7 + ph).sin());
                tf.scale = Vec3::new(0.14 * s, 0.012, 0.09 * s);
            }
            Kind::Ember => {
                p.y += 0.7 * sp * dt;
                p.x += 0.3 * (t * 1.3 + ph).sin() * dt;
                p.z += 0.3 * (t * 1.1 + ph).cos() * dt;
                if p.y > 9.0 {
                    p.y -= 9.0;
                }
                let flicker = 0.6 + 0.4 * (t * 9.0 * sp + ph).sin().abs();
                tf.scale = Vec3::splat(w.size * flicker);
            }
            Kind::Fog => {
                p.x += 0.25 * sp * dt;
                p.z += 0.08 * (t * 0.2 + ph).sin() * dt;
                let s = w.size * (1.0 + 0.1 * (t * 0.3 + ph).sin());
                // Thins out before the hills, which would cut it in a straight line.
                let edge = (p.x - b.x).min(b.z - p.x).min(p.z - b.y).min(b.w - p.z);
                let s = s * ((edge - 3.0) / 5.0).clamp(0.0, 1.0);
                tf.scale = Vec3::new(8.0 * s, 1.0, 6.0 * s);
                tf.rotation = Quat::from_rotation_y(ph + t * 0.02 * (sp - 1.0));
            }
            Kind::Firefly => {
                p.x += 0.4 * (t * 0.7 * sp + ph).sin() * dt;
                p.z += 0.4 * (t * 0.6 * sp + ph * 1.3).cos() * dt;
                p.y += 0.2 * (t * 1.1 + ph).sin() * dt;
                let blink = ((t * 1.5 * sp + ph).sin() * 0.5 + 0.5).powf(3.0);
                tf.scale = Vec3::splat(w.size * (0.2 + blink));
            }
            Kind::Sand => {
                // Gusts: all of it quickens and slackens together, a wave crossing the board.
                let gust = 0.5 + 0.5 * (t * 0.45 - p.x * 0.12 + 0.4 * (p.z * 0.2).sin()).sin();
                p.x += (0.8 + 4.2 * gust * gust) * sp * dt;
                p.z += 0.35 * (t * 0.7 + ph).sin() * dt;
                p.y += 0.25 * (t * 1.3 * sp + ph).sin() * dt;
                p.y = p.y.clamp(0.04, 2.8);
                let s = w.size * (0.25 + 0.75 * gust);
                tf.scale = Vec3::new(0.34 * s, 0.012, 0.014);
            }
            Kind::Mote => {
                p.x += 0.15 * (t * 0.3 * sp + ph).sin() * dt;
                p.z += 0.15 * (t * 0.25 * sp + ph).cos() * dt;
                p.y += 0.1 * (t * 0.5 + ph).sin() * dt;
            }
        }
        p.x = wrap(p.x, b.x, b.z);
        p.z = wrap(p.z, b.y, b.w);
        tf.translation = p;
    }
}

/// Eases the sun lower and warmer as the run progresses: midday at wave 1, golden evening by
/// the last wave.
#[allow(clippy::too_many_arguments)]
pub fn light_shift(
    time: Res<Time>,
    sim: Res<Sim>,
    rig: Res<CamRig>,
    base: Option<ResMut<SunBase>>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform)>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut fog: Query<&mut DistanceFog>,
) {
    let Some(mut base) = base else { return };
    let g = &sim.game;
    let target = match sim.screen {
        Screen::Playing | Screen::Title => {
            let total = g.wave_count().max(1) as f32;
            let done = g.wave as f32 + if g.phase == Phase::Wave { 0.5 } else { 0.0 };
            (done / total).clamp(0.0, 1.0)
        }
        Screen::Editor => 0.0,
    };
    let dt = time.delta_secs().min(0.1);
    base.t += (target - base.t) * (1.0 - (-dt * 0.6).exp());
    let t = base.t;
    let e = evening(&base, t);
    let (color, to_sun) = (e.color, e.to_sun);
    for (mut light, mut tf) in &mut suns {
        light.color = Color::srgb(color.x, color.y, color.z);
        light.illuminance = e.lux;
        *tf = Transform::from_translation(base.center + to_sun * 60.0).looking_at(base.center, Vec3::Y);
    }
    ambient.brightness = e.ambient;
    let t = if base.cave { 0.0 } else { t };
    let dusk = base.fog.lerp(Vec3::new(1.0, 0.76, 0.58) * base.fog.length().max(0.6) / 1.35, 0.5 * t);
    let fc = Color::srgb(dusk.x, dusk.y, dusk.z);
    clear.0 = fc;
    let (start, end) = fog_range(rig.dist, g.map.w.max(g.map.h) as f32);
    for mut f in &mut fog {
        f.color = fc;
        f.falloff = FogFalloff::Linear { start, end };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::FAR;

    fn bases() -> impl Iterator<Item = (&'static str, SunBase)> {
        ["meadow", "autumn", "ash", "marsh", "snow", "desert", "cavern"].into_iter().map(|n| (n, SunBase::new(&crate::theme::theme(n), Vec3::ZERO)))
    }

    /// The camera looks from +Z: light from the side and slightly from its own side shows the
    /// faces of enemies and gives everything shape.
    #[test]
    fn sun_comes_from_the_side() {
        for (name, b) in bases() {
            for t in [0.0, 0.5, 1.0] {
                let s = evening(&b, t).to_sun;
                assert!(s.z > 0.0 && s.x.abs() > s.z, "{name} at {t}: {s}");
                assert!(s.y >= 25f32.to_radians().sin() - 1e-4, "{name} at {t}: too low");
            }
        }
    }

    #[test]
    fn last_wave_is_as_readable() {
        for (name, b) in bases() {
            let (day, eve) = (evening(&b, 0.0), evening(&b, 1.0));
            assert!(eve.lux >= 0.85 * day.lux && eve.ambient >= 0.85 * day.ambient, "{name}");
        }
    }

    /// From anywhere the camera can go, the end of the land is lost in the mist.
    #[test]
    fn no_edge_in_view() {
        let tan = (std::f32::consts::FRAC_PI_4 / 2.0).tan();
        for size in [15.0f32, 31.0, 51.0] {
            for dist in [6.0f32, 20.0, 45.0, 70.0, 90.0] {
                let (_, end) = fog_range(dist, size);
                for (pitch, yaw) in [0.35f32, 0.6, 1.0, 1.53].into_iter().flat_map(|p| [0.0f32, 0.4, 0.785].map(|y| (p, y))) {
                    let back = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
                    for aspect in [1.6f32, 1.78, 3.56] {
                        for (fx, fz) in [(-4.0, -4.0), (size + 4.0, size + 4.0), (-4.0, size + 4.0), (size / 2.0, size / 2.0)] {
                            let eye = Vec3::new(fx, 0.0, fz) + back * dist;
                            let f = -back;
                            let r = f.cross(Vec3::Y).normalize();
                            let u = r.cross(f);
                            for i in -20..=20 {
                                for j in -20..=20 {
                                    let d = f + r * (i as f32 / 20.0 * tan * aspect) + u * (j as f32 / 20.0 * tan);
                                    if d.y >= -1e-3 {
                                        continue;
                                    }
                                    let hit = eye + d * (-eye.y / d.y);
                                    let inside = |v: f32| v > -FAR && v < size + FAR;
                                    if !(inside(hit.x) && inside(hit.z)) {
                                        assert!(hit.distance(eye) >= end, "size {size} dist {dist} pitch {pitch} aspect {aspect}: edge at {:.0}, mist ends {end:.0}", hit.distance(eye));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
