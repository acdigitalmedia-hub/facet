//! Pictures of the enemies for the Bestiary (`assets/bestiary/`), taken by the game itself:
//! `FACET3D_PORTRAITS=folder` (with `FACET3D_PLAY=0`) photographs every enemy on a clear
//! background and quits. `scripts/portraits.py` runs it and trims the pictures.

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

use crate::{Screen, Sim, creatures};

const SIZE: u32 = 512;
/// Far above the board, and far from each other, so nothing else is in the picture.
const STAGE: Vec3 = Vec3::new(0.0, 600.0, 0.0);

/// The file name (without its ending) of an enemy's picture. Enemies that look alike share one.
pub fn file(kind: &facet_core::data::WaveKind) -> String {
    if kind.elite { format!("{}_elite", kind.look) } else { kind.look.clone() }
}

/// A camera taking a picture, and where it stands.
#[derive(Component)]
pub struct Portrait(Transform);

/// Keeps the cameras in place: the board's camera controls reach for every camera there is.
pub fn hold(mut cams: Query<(&Portrait, &mut Transform, &mut Camera, &mut Projection)>) {
    for (p, mut tf, mut cam, mut lens) in &mut cams {
        *tf = p.0;
        cam.viewport = None;
        *lens = Projection::Perspective(PerspectiveProjection { fov: 0.5, aspect_ratio: 1.0, ..default() });
    }
}

pub fn take(mut commands: Commands, sim: Res<Sim>, models: Res<creatures::Models>, mut images: ResMut<Assets<Image>>, mut step: Local<u8>, mut taken: Local<Vec<(String, Handle<Image>)>>, mut exit: MessageWriter<AppExit>) {
    let Ok(dir) = std::env::var("FACET3D_PORTRAITS") else { return };
    if sim.screen != Screen::Playing {
        return;
    }
    if *step == 0 && sim.time > 1.0 {
        *step = 1;
        for (n, k) in sim.bal.waves.kinds.iter().enumerate() {
            let at = STAGE + Vec3::X * 40.0 * n as f32;
            let root = commands.spawn((Transform::from_translation(at).with_rotation(Quat::from_rotation_y(-0.45)), Visibility::default())).id();
            creatures::spawn(&mut commands, &models, root, (&k.look, k.elite), 1.0, k.air, 1.0, creatures::State { own: n as u32, ..default() });
            let image = images.add(Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None));
            commands.spawn((
                Camera3d::default(),
                Camera { order: -10 - n as isize, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                RenderTarget::Image(image.clone().into()),
                Portrait(Transform::from_translation(at + Vec3::new(0.0, 1.9, 6.6)).looking_at(at + Vec3::Y * 0.5, Vec3::Y)),
            ));
            taken.push((file(k), image));
        }
    } else if *step == 1 && sim.time > 5.0 {
        *step = 2;
        let _ = std::fs::create_dir_all(&dir);
        for (name, image) in taken.drain(..) {
            let to = std::path::Path::new(&dir).join(format!("{name}.png"));
            // (Bevy's own way of saving leaves out how clear each spot is.)
            commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| match shot.image.clone().try_into_dynamic() {
                Ok(p) => drop(p.save(&to).inspect_err(|e| eprintln!("{}: {e}", to.display()))),
                Err(e) => eprintln!("{}: {e}", to.display()),
            });
        }
    } else if *step == 2 && sim.time > 9.0 {
        exit.write(AppExit::Success);
    }
}
