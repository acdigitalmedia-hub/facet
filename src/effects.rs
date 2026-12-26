//! Shots and hits: soft painted shapes (a flame, a puff, a star …) that face the camera or
//! lie on the ground. All of them are drawn together as one mesh, so a busy fight stays cheap.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::mesh::rnd;
use crate::terrain::{fbm, smoothstep};

/// The most shapes alive at once. More are left out: a fight that busy hides them anyway.
pub const LIMIT: usize = 600;

/// What a shape is painted as: its place in the picture sheet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// A soft round light.
    Glow,
    /// A tongue of flame, tip up.
    Flame,
    /// A small round cloud.
    Puff,
    /// A four-pointed star.
    Star,
    /// A burnt patch.
    Scorch,
    /// A slim cut sliver, tip up.
    Splinter,
    /// A drop with its tail up.
    Drop,
    /// Lightning, from top to bottom.
    Bolt,
    /// The same with another way to go.
    Fork,
    /// Frost flowers, seen from above.
    Frost,
    /// Something wet that burst.
    Splat,
    Bubble,
    /// Glowing cracks in the ground.
    Cracks,
    Coin,
    /// A thin circle of light, brightest at its edge.
    Ring,
    /// A column of light, fading towards the top.
    Beam,
}

const LOOKS: [Look; 16] = [
    Look::Glow, Look::Flame, Look::Puff, Look::Star, Look::Scorch, Look::Splinter, Look::Drop,
    Look::Bolt, Look::Fork, Look::Frost, Look::Splat, Look::Bubble, Look::Cracks, Look::Coin,
    Look::Ring, Look::Beam,
];

/// How a shape is turned.
#[derive(Clone, Copy, Debug)]
pub enum Pose {
    /// Faces the camera, turned by an angle.
    Face(f32),
    /// Faces the camera with its top along a direction, stretched that way.
    Along(Vec3, f32),
    /// Lies on the ground, turned by an angle.
    Flat(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub look: Look,
    pub pose: Pose,
    pub at: Vec3,
    pub vel: Vec3,
    /// Pulls down (or up, below zero), a second.
    pub fall: f32,
    /// Width at birth and at the end.
    pub size: (f32, f32),
    pub life: f32,
    /// Below zero it waits, unseen.
    pub age: f32,
    /// Color at birth and at the end.
    pub color: (Vec3, Vec3),
    /// 0 only adds light, 1 covers what is behind.
    pub cover: f32,
    pub strength: f32,
    /// Drawn this much nearer to the camera (at the same spot on the screen), so the body it
    /// struck doesn't swallow it.
    pub lift: f32,
    /// Circles round the upright line through a spot, this fast (radians a second), and
    /// closes in on it over its life.
    pub orbit: Option<(Vec3, f32)>,
}

impl Shape {
    pub fn new(look: Look, at: Vec3, size: f32, life: f32, color: Vec3) -> Shape {
        Shape { look, pose: Pose::Face(0.0), at, vel: Vec3::ZERO, fall: 0.0, size: (size, size), life, age: 0.0, color: (color, color), cover: 0.0, strength: 1.0, lift: 0.0, orbit: None }
    }
}

/// The colors a flame runs through, from a tower's own: hot heart, body, dying edge.
pub struct Fire {
    pub heart: Vec3,
    pub body: Vec3,
    pub edge: Vec3,
}

impl Fire {
    pub fn of(c: facet_core::color::Color) -> Fire {
        let l = Color::srgb(c.r, c.g, c.b).to_linear();
        let c = Vec3::new(l.red, l.green, l.blue);
        Fire { heart: c.lerp(Vec3::new(1.0, 0.68, 0.08), 0.90) * 2.1, body: c.lerp(Vec3::new(1.0, 0.22, 0.02), 0.60) * 1.5, edge: c.lerp(Vec3::new(0.60, 0.03, 0.01), 0.45) }
    }
}

/// Everything in the air right now.
#[derive(Resource, Default)]
pub struct Effects {
    pub(crate) shapes: Vec<Shape>,
    /// Shapes for this frame only: the shots themselves.
    pub(crate) now: Vec<Shape>,
    /// Counts up, for variety.
    seed: i32,
    /// Seconds the last frame took.
    pub dt: f32,
    /// Shapes in the mesh at the moment.
    drawn: usize,
}

impl Effects {
    pub fn add(&mut self, s: Shape) {
        if self.shapes.len() + self.now.len() < LIMIT {
            self.shapes.push(s);
        }
    }

    /// Adds a bright shape, unless one like it is still showing there: that one is held
    /// instead, so that many hits on one spot make a steady light, not a pile of them.
    pub fn hold(&mut self, s: Shape) {
        let like = |o: &&mut Shape| o.look == s.look && o.vel == s.vel && (o.size.1 / s.size.1 - 1.0).abs() < 0.25 && o.at.distance(s.at) < 0.4;
        match self.shapes.iter_mut().find(like) {
            Some(o) => (o.at, o.age) = (s.at, o.age.min(o.life * 0.4)),
            None => self.add(s),
        }
    }

    pub fn now(&mut self, s: Shape) {
        if self.now.len() < LIMIT {
            self.now.push(s);
            // The shots themselves come first.
            if self.shapes.len() + self.now.len() > LIMIT {
                self.shapes.pop();
            }
        }
    }

    pub fn clear(&mut self) {
        self.shapes.clear();
        self.now.clear();
    }

    /// A fresh random number, 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(1);
        rnd(self.seed, 17, 4021)
    }

    pub(crate) fn step(&mut self, dt: f32) {
        self.dt = dt;
        for s in &mut self.shapes {
            s.age += dt;
            if s.age <= 0.0 {
                continue;
            }
            // One that has only just begun has moved for only that long.
            let dt = dt.min(s.age);
            if let Some((mid, rate)) = s.orbit {
                // What is left of its life, against a moment ago.
                let closer = ((s.life - s.age) / (s.life - s.age + dt)).max(0.0);
                let out = Quat::from_rotation_y(rate * dt) * ((s.at - mid) * Vec3::new(1.0, 0.0, 1.0)) * closer;
                s.at = Vec3::new(mid.x + out.x, s.at.y, mid.z + out.z);
            }
            s.vel.y -= s.fall * dt;
            s.at += s.vel * dt;
        }
        self.shapes.retain(|s| s.age < s.life);
    }

    /// A glowing coal with a tail of flame, flying along `dir`. `r` is its radius.
    pub fn ember(&mut self, at: Vec3, dir: Vec3, r: f32, fire: &Fire, time: f32, lighter: bool) {
        let r = r * 1.45;
        let lick = 1.0 + 0.14 * (time * 31.0 + at.x * 3.0).sin();
        let tail = |k: f32, w: f32, l: f32, c: Vec3, cover: f32| Shape {
            pose: Pose::Along(-dir, l),
            cover,
            ..Shape::new(Look::Flame, at - dir * r * k, r * w, 1.0, c)
        };
        if !lighter {
            self.now(Shape { strength: 0.40, ..Shape::new(Look::Glow, at, r * 6.5, 1.0, fire.body) });
        }
        self.now(tail(2.0 * lick, 3.4, 1.9 * lick, fire.body, 0.8));
        self.now(tail(1.1, 2.3, 1.6 * lick, fire.heart, 0.8));
        self.now(Shape { cover: 0.9, ..Shape::new(Look::Glow, at, r * 3.0, 1.0, fire.heart * 1.2) });
        if !lighter && self.roll() < 26.0 * self.dt {
            let (a, b, c) = (self.roll() - 0.5, self.roll(), self.roll() - 0.5);
            self.add(Shape {
                pose: Pose::Along(Vec3::Y, 1.4),
                vel: Vec3::new(a * 0.5, 0.5 + 0.5 * b, c * 0.5) + dir * 0.8,
                size: (r * 1.3, r * 0.4),
                color: (fire.heart, fire.body),
                cover: 0.7,
                ..Shape::new(Look::Flame, at - dir * r * 1.5, r, 0.22 + 0.14 * b, fire.body)
            });
        }
    }

    /// A small flash of flame where a shot leaves or lands without a blast.
    pub fn spurt(&mut self, at: Vec3, size: f32, fire: &Fire) {
        self.add(Shape { size: (size * 0.5, size), ..Shape::new(Look::Glow, at, size, 0.12, fire.body) });
        let turn = self.roll() * TAU;
        self.add(Shape { pose: Pose::Face(turn), size: (size * 0.5, size * 1.1), color: (fire.heart, fire.edge), cover: 0.5, ..Shape::new(Look::Star, at, size, 0.16, fire.heart) });
    }

    /// Flames that leap out to the splash's true `radius`, and the scorched ground they leave.
    /// Low and open in the middle, so the enemies inside stay in view.
    pub fn blast(&mut self, ground: Vec3, radius: f32, fire: &Fire, lighter: bool) {
        let low = ground + Vec3::Y * 0.10;
        if lighter {
            self.hold(Shape { pose: Pose::Flat(0.0), size: (radius * 0.8, radius * 2.0), color: (fire.body, fire.edge), strength: 0.6, ..Shape::new(Look::Glow, low, radius, 0.28, fire.body) });
            return;
        }
        let turn = self.roll() * TAU;
        // Scorched ground first, under the rest.
        self.add(Shape { pose: Pose::Flat(turn), cover: 1.0, strength: 0.85, size: (radius * 1.5, radius * 1.65), ..Shape::new(Look::Scorch, ground + Vec3::Y * 0.05, radius, 1.5, Vec3::new(0.035, 0.018, 0.012)) });
        // A wash of light over the ground, out to the edge.
        self.hold(Shape { pose: Pose::Flat(turn), size: (radius * 1.2, radius * 2.3), color: (fire.body, fire.edge), cover: 0.35, strength: 0.75, ..Shape::new(Look::Glow, low, radius, 0.26, fire.body) });
        // The strike itself.
        self.hold(Shape { pose: Pose::Face(turn), size: (0.5, 1.1), color: (fire.heart, fire.body), ..Shape::new(Look::Star, ground + Vec3::Y * 0.45, 0.6, 0.14, fire.heart) });
        // Tongues of flame running outwards.
        let n = (8.0 + radius * 5.0).min(20.0) as usize;
        for k in 0..n {
            let (a, b, c) = (self.roll(), self.roll(), self.roll());
            let ang = turn + (k as f32 + 0.5 * a) / n as f32 * TAU;
            let out = Vec3::new(ang.cos(), 0.0, ang.sin());
            let life = 0.25 + 0.15 * b;
            let from = radius * 0.30;
            let high = 0.30 + 0.32 * c * c;
            self.add(Shape {
                pose: Pose::Along((out * 0.22 + Vec3::Y).normalize(), 1.7),
                vel: out * (radius * (0.74 + 0.14 * b) - from) / life,
                size: (high * 0.8, high * 1.1),
                color: (fire.heart, fire.body),
                cover: 0.85,
                ..Shape::new(Look::Flame, ground + out * from + Vec3::Y * high * 0.75, high, life, fire.body)
            });
        }
        // Sparks that jump and fall, and a little smoke.
        for _ in 0..5 {
            let (a, b, c) = (self.roll() * TAU, self.roll(), self.roll());
            self.add(Shape { vel: Vec3::new(a.cos() * 1.6, 2.2 + 1.2 * b, a.sin() * 1.6), fall: 9.0, size: (0.09, 0.03), color: (fire.heart, fire.body), cover: 0.5, ..Shape::new(Look::Glow, ground + Vec3::Y * 0.3, 0.1, 0.30 + 0.10 * c, fire.heart) });
        }
        for _ in 0..2 {
            let (a, b) = (self.roll() * TAU, self.roll());
            self.add(Shape { pose: Pose::Face(a), vel: Vec3::new(a.cos() * 0.3, 0.7 + 0.3 * b, a.sin() * 0.3), size: (0.25, 0.6), cover: 1.0, strength: 0.26, ..Shape::new(Look::Puff, ground + Vec3::Y * 0.35, 0.3, 0.40, Vec3::new(0.10, 0.08, 0.075)) });
        }
    }

    /// A gem's sparkle: a small star that opens and closes.
    pub fn sparkle(&mut self, at: Vec3, size: f32, color: Vec3) {
        let turn = (self.roll() - 0.5) * 0.7;
        self.add(Shape { pose: Pose::Face(turn), color: (color, color), ..Shape::new(Look::Star, at, size, 0.45, color) });
    }
}

/// How strong a shape is at `k` of its life: quick to appear, slow to go.
fn swell(look: Look, k: f32) -> f32 {
    match look {
        Look::Star => (PI * k.powf(0.6)).sin().max(0.0),
        Look::Scorch => smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.35, 1.0, k)),
        _ => smoothstep(-0.05, 0.10, k) * (1.0 - smoothstep(0.45, 1.0, k)),
    }
}

// ---- Drawing them ----

#[derive(Component)]
pub struct Sheet;

const CELL: usize = 128;
const ACROSS: usize = 4;

/// The one mesh that holds every shape, and its material.
pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        Sheet,
        Mesh3d(meshes.add(quads(&[], Vec3::ZERO, Vec3::X, Vec3::Y))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color_texture: Some(images.add(sheet())),
            // Colors arrive already multiplied by how solid they are, so one material can both
            // add light and cover.
            alpha_mode: AlphaMode::Premultiplied,
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            // In front of the glowing discs and marks on the ground.
            depth_bias: 50.0,
            ..default()
        })),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// Moves the shapes on and rebuilds the mesh.
pub fn draw(mut fx: ResMut<Effects>, time: Res<Time>, mut meshes: ResMut<Assets<Mesh>>, cam: Query<&GlobalTransform, With<Camera3d>>, sheet: Query<&Mesh3d, With<Sheet>>) {
    fx.step(time.delta_secs().min(0.1));
    let (Ok(cam), Ok(mesh)) = (cam.single(), sheet.single()) else { return };
    let now = std::mem::take(&mut fx.now);
    let n = fx.shapes.len() + now.len();
    if n == 0 && fx.drawn == 0 {
        return;
    }
    fx.drawn = n;
    // Far ones first, marks on the ground before everything.
    let eye = cam.translation();
    let mut all: Vec<(f32, Shape)> = fx.shapes.iter().chain(&now).filter(|s| s.age >= 0.0).map(|s| (if matches!(s.pose, Pose::Flat(_)) { f32::MAX } else { s.at.distance_squared(eye) }, *s)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let all: Vec<Shape> = all.into_iter().map(|s| s.1).collect();
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        *m = quads(&all, eye, *cam.right(), *cam.up());
    }
}

/// A square for each shape. Room is made in steps, so the mesh keeps its size for a while.
fn quads(shapes: &[Shape], eye: Vec3, right: Vec3, up: Vec3) -> Mesh {
    let room = shapes.len().max(1).next_multiple_of(64);
    let mut pos = vec![[0.0f32; 3]; room * 4];
    let mut uv = vec![[0.0f32; 2]; room * 4];
    let mut col = vec![[0.0f32; 4]; room * 4];
    for (i, s) in shapes.iter().enumerate() {
        let k = (s.age / s.life).clamp(0.0, 1.0);
        let half = s.size.0.lerp(s.size.1, 1.0 - (1.0 - k) * (1.0 - k)) * 0.5;
        let (x, y) = match s.pose {
            Pose::Face(a) => (right * a.cos() + up * a.sin(), up * a.cos() - right * a.sin()),
            Pose::Along(d, long) => (d.cross(eye - s.at).normalize_or(right), d * long),
            Pose::Flat(a) => (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(a.sin(), 0.0, -a.cos())),
        };
        // What spirals in stays bright until it gets there.
        let mut f = if s.orbit.is_some() { 1.0 - smoothstep(0.90, 1.0, k) } else { swell(s.look, k) };
        // Stars close up; everything else fades.
        let half = if s.look == Look::Star { half * std::mem::replace(&mut f, 1.0) } else { half };
        let f = f * s.strength;
        let c = s.color.0.lerp(s.color.1, k) * f;
        let cell = s.look as usize;
        let nearer = 1.0 - s.lift / s.at.distance(eye).max(1.0 + s.lift);
        for (j, (u, v)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            pos[i * 4 + j] = eye.lerp(s.at + (x * u + y * v) * half, nearer).to_array();
            uv[i * 4 + j] = [((cell % ACROSS) as f32 + 0.5 + u * 0.5) / ACROSS as f32, ((cell / ACROSS) as f32 + 0.5 - v * 0.5) / ACROSS as f32];
            col[i * 4 + j] = [c.x, c.y, c.z, f * s.cover];
        }
    }
    let idx = (0..room as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k)).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; room * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// The picture sheet: each look painted in its own square, clear at the edges.
fn sheet() -> Image {
    let n = CELL * ACROSS;
    let mut px = vec![[0.0f32; 4]; n * n];
    for look in LOOKS {
        let cell = look as usize;
        for j in 0..CELL {
            for i in 0..CELL {
                let p = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) / CELL as f32 * 2.0 - 1.0;
                let (c, a) = paint(look, Vec2::new(p.x, -p.y));
                // Always clear before the edge, so neighbours never bleed in.
                let a = a * (1.0 - smoothstep(0.88, 0.97, p.x.abs().max(p.y.abs())));
                px[(cell / ACROSS * CELL + j) * n + cell % ACROSS * CELL + i] = [c.x * a, c.y * a, c.z * a, a];
            }
        }
    }
    crate::paint::tiling(n, px)
}

/// Color and how solid, at a spot from -1 to 1 (up is up). White is the shape's own color;
/// darker and redder parts are its edges.
fn paint(look: Look, p: Vec2) -> (Vec3, f32) {
    let r = p.length();
    match look {
        Look::Glow => (Vec3::ONE, (1.0 - smoothstep(0.0, 0.95, r)).powf(1.6)),
        Look::Flame => {
            // Wide and soft at the foot, with a wandering, ragged tip; painted in three tones
            // that keep the shape's own color for the heart and run to red at the edge.
            let h = (p.y + 0.92) / 1.84;
            if !(0.0..1.0).contains(&h) {
                return (Vec3::ONE, 0.0);
            }
            let sway = 0.30 * h * h * (h * 5.0 + 0.6).sin() + 0.16 * h * (fbm(p.y * 3.5 + 4.0, 1.7, 91) - 0.5);
            let w = 0.95 * h.powf(0.45) * (1.0 - h).powf(1.15) + 0.004;
            let ragged = (0.25 + 0.5 * h) * (fbm(p.x * 5.0 + 7.0, p.y * 2.0, 93) - 0.5);
            let d = (p.x - sway).abs() / w + ragged;
            let a = (1.0 - smoothstep(0.60, 1.08, d)) * smoothstep(0.0, 0.28, h);
            let tone = |edge: f32| 1.0 - smoothstep(edge - 0.16, edge + 0.16, d + h * 0.62);
            let c = Vec3::new(0.52, 0.13, 0.10).lerp(Vec3::new(0.82, 0.46, 0.32), tone(0.95)).lerp(Vec3::ONE, tone(0.58));
            (c, a)
        }
        Look::Puff => {
            let lump = 0.28 * (fbm(p.x * 2.4 + 3.0, p.y * 2.4, 95) - 0.5);
            let a = 1.0 - smoothstep(0.45, 0.88, r + lump);
            (Vec3::splat(0.80 + 0.45 * (p.y * 0.5 + 0.5 - r * 0.3)), a)
        }
        Look::Star => {
            let q = p.abs() + 0.012;
            let ray = (1.0 - (q.x.powf(0.55) + q.y.powf(0.55))).max(0.0) * 1.7;
            (Vec3::ONE, (ray + 0.55 * (1.0 - smoothstep(0.0, 0.42, r)).powi(2)).min(1.0))
        }
        Look::Splinter => {
            // Widest below the middle; one side in the light, one in shade, a bright ridge.
            let w = if p.y > -0.35 { (0.88 - p.y) / 1.23 } else { (p.y + 0.88) / 0.53 }.max(0.0) * 0.27;
            let ridge = 0.05 * (p.y * 3.0).sin();
            let a = 1.0 - smoothstep(w - 0.035, w + 0.015, p.x.abs());
            let side = if p.x < ridge { 1.0 } else { 0.52 };
            let c = Vec3::splat(side).lerp(Vec3::splat(1.3), 1.0 - smoothstep(0.0, 0.05, (p.x - ridge).abs()));
            // A cut across the foot catches the light differently.
            (if p.y < -0.35 + p.x.abs() * 0.6 { c * 0.72 } else { c }, if w > 0.0 { a } else { 0.0 })
        }
        Look::Drop => {
            // Round below, drawn out to a tail above.
            let (mid, big) = (-0.32, 0.50);
            let t = ((p.y - mid) / (0.88 - mid)).clamp(0.0, 1.0);
            let w = if p.y < mid { (big * big - (p.y - mid).powi(2)).max(0.0).sqrt() } else { big * (1.0 - t).powf(1.35) * (1.0 + 0.5 * t) };
            let d = p.x.abs() / w.max(1e-3);
            let a = if w < 0.01 { 0.0 } else { 1.0 - smoothstep(0.88, 1.02, d) };
            // Dark at the rim, lit from within below, with a wet glint.
            let rim = d.max((p - Vec2::new(0.0, mid)).length() / big * (1.0 - t));
            let glint = 1.0 - smoothstep(0.08, 0.15, (p - Vec2::new(-0.17, -0.12)).length());
            (Vec3::splat(1.05 - 0.62 * smoothstep(0.45, 1.0, rim)) + Vec3::new(0.9, 0.7, 0.9) * glint, a)
        }
        Look::Bolt | Look::Fork => {
            let seed = look as i32 * 7;
            let knee = |k: i32| Vec2::new(if k % 8 == 0 { 0.0 } else { (rnd(k, seed, 81) - 0.5) * 0.62 + if k % 2 == 0 { 0.10 } else { -0.10 } }, 0.80 - 0.20 * k as f32);
            let near = |a: Vec2, b: Vec2| {
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a.lerp(b, t)), t)
            };
            let mut line = 0.0f32;
            let mut halo = 0.0f32;
            let mut stroke = |a: Vec2, b: Vec2, w: f32, thin: f32| {
                let (d, t) = near(a, b);
                let w = w * (1.0 - thin * t);
                line = line.max(1.0 - smoothstep(w * 0.5, w, d));
                halo = halo.max((1.0 - smoothstep(0.0, w * 4.5, d)).powi(2) * 0.55);
            };
            for k in 0..8 {
                stroke(knee(k), knee(k + 1), 0.055, 0.0);
            }
            // Branches that come to nothing.
            for k in [2, 4, 5] {
                let from = knee(k);
                let way = Vec2::new(if from.x > 0.0 { 0.30 } else { -0.30 } + 0.12 * rnd(k, seed, 82), -0.26);
                let mid = from + way * 0.6 + Vec2::new(-0.05, 0.05);
                stroke(from, mid, 0.040, 0.3);
                stroke(mid, from + way, 0.028, 0.9);
            }
            (Vec3::splat(0.62).lerp(Vec3::splat(1.5), line), line.max(halo))
        }
        Look::Frost => {
            // Six feathered arms; thin ice between them.
            let a = p.y.atan2(p.x);
            let fold = ((a / TAU * 6.0).rem_euclid(1.0) - 0.5).abs() * TAU / 6.0;
            let (along, off) = (r * fold.cos(), r * fold.sin());
            let arm = 1.0 - smoothstep(0.018, 0.045, off);
            // Side needles leave each arm at a slant, shorter towards the tip.
            let slot = ((along - off * 0.9) / 0.15).rem_euclid(1.0) - 0.5;
            let needle = (1.0 - smoothstep(0.08, 0.22, slot.abs())) * (1.0 - smoothstep(0.75, 1.0, off / (0.30 * (0.95 - along)).max(0.02)));
            let ice = 0.42 * (1.0 - smoothstep(0.15, 0.80, r + 0.35 * (fbm(p.x * 4.0 + 5.0, p.y * 4.0, 101) - 0.5)));
            let line = arm.max(needle * 0.85) * (1.0 - smoothstep(0.62, 0.86, r));
            (Vec3::splat(0.70).lerp(Vec3::splat(1.2), line), line.max(ice))
        }
        Look::Splat => {
            let a = p.y.atan2(p.x);
            let arm = fbm(a.cos() * 2.6 + 6.0, a.sin() * 2.6 + 6.0, 103);
            let edge = 0.30 + 0.95 * (arm - 0.28).max(0.0);
            let body = 1.0 - smoothstep(edge - 0.05, edge + 0.03, r);
            let mut a = body;
            // Loose drops round it.
            for k in 0..7 {
                let ang = k as f32 / 7.0 * TAU + 0.5 * rnd(k, 3, 104);
                let c = Vec2::new(ang.cos(), ang.sin()) * (0.64 + 0.12 * rnd(k, 4, 104));
                a = a.max(1.0 - smoothstep(0.045, 0.085, p.distance(c) / (0.7 + 0.6 * rnd(k, 5, 104))));
            }
            let glint = 1.0 - smoothstep(0.04, 0.10, (p - Vec2::new(-0.12, 0.15)).length());
            (Vec3::splat(1.1 - 0.5 * smoothstep(edge * 0.4, edge, r)) + Vec3::splat(0.7) * glint, a)
        }
        Look::Bubble => {
            let ring = smoothstep(0.50, 0.70, r) * (1.0 - smoothstep(0.74, 0.82, r));
            let glint = 1.0 - smoothstep(0.08, 0.17, (p - Vec2::new(-0.27, 0.30)).length());
            (Vec3::ONE + Vec3::splat(0.6) * glint, ring.max(glint).max(0.16 * (1.0 - smoothstep(0.76, 0.82, r))))
        }
        Look::Cracks => {
            // Edges between scattered stones: where the two nearest are equally far.
            let q = p * 2.6 + Vec2::splat(9.0);
            let (mut first, mut second) = (9.0f32, 9.0f32);
            for j in -1..=1 {
                for i in -1..=1 {
                    let c = q.floor() + Vec2::new(i as f32, j as f32);
                    let s = c + Vec2::new(rnd(c.x as i32, c.y as i32, 105), rnd(c.x as i32, c.y as i32, 106));
                    let d = s.distance(q);
                    if d < first {
                        second = first;
                        first = d;
                    } else {
                        second = second.min(d);
                    }
                }
            }
            let gap = second - first;
            let edge = 1.0 - smoothstep(0.45, 0.86, r + 0.3 * (fbm(p.x * 3.0, p.y * 3.0 + 8.0, 107) - 0.5));
            let line = 1.0 - smoothstep(0.03, 0.12, gap);
            let warm = 0.40 * (1.0 - smoothstep(0.0, 0.45, gap));
            (Vec3::new(0.85, 0.40, 0.25).lerp(Vec3::ONE, line), line.max(warm) * edge)
        }
        Look::Coin => {
            let a = 1.0 - smoothstep(0.78, 0.84, r);
            let rim = smoothstep(0.58, 0.64, r);
            let shine = 0.35 * (p.y - p.x * 0.6).clamp(-1.0, 1.0);
            (Vec3::splat(0.80 + 0.30 * rim + shine), a)
        }
        Look::Ring => {
            // A bright front that thins out in places, with a brushed wash trailing inwards.
            let a = p.y.atan2(p.x);
            let brush = fbm(a.cos() * 4.0 + 7.0, a.sin() * 4.0 + 7.0, 111) - 0.5;
            let line = smoothstep(0.765, 0.83, r) * (1.0 - smoothstep(0.85, 0.89, r));
            let trail = smoothstep(0.38 - 0.5 * brush, 0.88, r).powf(1.8) * (1.0 - smoothstep(0.84, 0.88, r));
            (Vec3::new(0.62, 0.55, 0.55).lerp(Vec3::splat(1.35), line), (line * (0.85 + brush)).max(trail * 0.42).clamp(0.0, 1.0))
        }
        Look::Beam => {
            let h = (p.y + 0.94) / 1.88;
            // Wider towards the top, softest at the sides, and gone before it meets the ground.
            let side = (1.0 - smoothstep(0.0, 0.62 + 0.30 * h, p.x.abs())).powf(1.3);
            // Streaks of light, some longer than others.
            let streak = 0.65 + 0.7 * (fbm(p.x * 5.0 + 3.0, 0.5, 109) - 0.3);
            (Vec3::splat(0.8 + 0.5 * side * side), side * streak.clamp(0.0, 1.0) * smoothstep(0.0, 0.22, h) * (1.0 - smoothstep(0.30, 1.0, h)))
        }
        Look::Scorch => {
            let a = p.y.atan2(p.x);
            // Streaks thrown outwards, and a blotchy heart.
            let streak = fbm(a.cos() * 5.0 + 9.0, a.sin() * 5.0 + 9.0, 97);
            let edge = 0.50 + 0.70 * (streak - 0.30);
            let blot = 0.65 + 0.7 * (fbm(p.x * 5.0 + 2.0, p.y * 5.0, 99) - 0.3);
            (Vec3::ONE, (1.0 - smoothstep(edge * 0.45, edge, r)) * blot.clamp(0.0, 1.0))
        }
    }
}

/// How far a look is painted from the middle of its square, 0 to 1 (tests).
#[cfg(test)]
pub fn reach(look: Look) -> f32 {
    let steps = || (-32..=32).map(|k| k as f32 / 32.0);
    steps().flat_map(|y| steps().map(move |x| Vec2::new(x, y))).filter(|p| paint(look, *p).1 > 0.15).map(|p| p.length()).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruby() -> Fire {
        Fire::of(facet_core::color::Color::new(0.9, 0.2, 0.2, 1.0))
    }

    /// However busy the fight, there is a limit, and everything goes away again.
    #[test]
    fn effects_stay_within_their_limit() {
        let mut fx = Effects::default();
        for k in 0..400 {
            fx.ember(Vec3::ZERO, Vec3::X, 0.15, &ruby(), k as f32, false);
            fx.blast(Vec3::ZERO, 1.3, &ruby(), false);
            assert!(fx.shapes.len() + fx.now.len() <= LIMIT);
        }
        fx.now.clear();
        fx.step(5.0);
        assert!(fx.shapes.is_empty());
    }

    /// A hit is over in 0.4 s (its scorch mark fades after), and stays within the true splash.
    #[test]
    fn blasts_are_brief_and_true_to_size() {
        for radius in [1.2, 1.3, 2.4] {
            let mut fx = Effects::default();
            fx.blast(Vec3::ZERO, radius, &ruby(), false);
            for s in &fx.shapes {
                if s.look == Look::Scorch {
                    assert!(s.size.1 * 0.5 <= radius);
                    continue;
                }
                assert!(s.life <= 0.41, "{:?} lasts {}", s.look, s.life);
                let reach = (s.at + s.vel * s.life).xz().length();
                if s.look == Look::Flame {
                    assert!(reach <= radius && reach > radius * 0.7, "{:?} ends at {reach} of {radius}", s.look);
                }
            }
        }
        let mut fx = Effects::default();
        fx.blast(Vec3::ZERO, 1.3, &ruby(), true);
        assert_eq!(fx.shapes.len(), 1, "fewer particles: one shape");
    }

    /// Any number of hits on one spot at high speed make one light, which then goes out.
    #[test]
    fn hits_on_one_spot_do_not_pile_up() {
        let mut fx = Effects::default();
        for k in 0..50 {
            fx.blast(Vec3::new(k as f32 * 0.01, 0.0, 0.0), 1.3, &ruby(), true);
        }
        assert_eq!(fx.shapes.len(), 1);
        fx.blast(Vec3::new(3.0, 0.0, 0.0), 1.3, &ruby(), true);
        fx.blast(Vec3::ZERO, 2.4, &ruby(), true);
        assert_eq!(fx.shapes.len(), 3, "elsewhere, or of another size, it shows");
    }

    /// Every picture has something in it and is clear at its edge.
    #[test]
    fn pictures_fit_their_square() {
        for look in LOOKS {
            let mut full = 0.0f32;
            for k in 0..=64 {
                let t = k as f32 / 32.0 - 1.0;
                full = (0..=64).map(|j| paint(look, Vec2::new(j as f32 / 32.0 - 1.0, t)).1).fold(full, f32::max);
                for p in [Vec2::new(t, 0.97), Vec2::new(t, -0.97), Vec2::new(0.97, t), Vec2::new(-0.97, t)] {
                    assert!(paint(look, p).1 < 0.12, "{look:?} reaches its edge at {p}");
                }
            }
            assert!(full > 0.5, "{look:?} is faint");
        }
    }
}
