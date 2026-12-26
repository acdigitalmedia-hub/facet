//! The world around the board: for each kind of map a quiet recording that loops (birds, wind,
//! embers, water, snow), and now and then a single sound from somewhere at its edge.

use bevy::audio::Volume;
use bevy::prelude::*;
use facet_core::game::Phase;

use crate::audio::{Audio, Music, THEMES};

/// How loud it is while you build, about 11 dB under the music, and during a wave.
const BUILDING: f32 = 0.27;
const FIGHTING: f32 = 0.19;
/// The single sounds.
const SINGLE: f32 = 0.24;
/// Seconds between them, at least and at most.
const PAUSE: (f32, f32) = (4.0, 12.0);

pub struct Bed {
    theme: usize,
    file: Handle<AudioSource>,
    /// Spawned once the file has loaded.
    entity: Option<Entity>,
    vol: f32,
}

/// Which surroundings are heard now: those of the map being played.
fn wanted(sim: &crate::Sim) -> Option<usize> {
    (sim.screen == crate::Screen::Playing).then(|| THEMES.iter().position(|t| *t == sim.game.map.theme).unwrap_or(0))
}

pub fn listen(
    mut commands: Commands,
    time: Res<Time>,
    server: Res<AssetServer>,
    sources: Res<Assets<AudioSource>>,
    mut loops: ResMut<Assets<Music>>,
    sim: Res<crate::Sim>,
    mut audio: ResMut<Audio>,
    mut sinks: Query<&mut AudioSink>,
    mut beds: Local<Vec<Bed>>,
    mut next: Local<f32>,
) {
    let dt = time.delta_secs().min(0.1);
    // (Silent is off: nothing is loaded or decoded. `N` silences all but the music.)
    let want = wanted(&sim).filter(|_| audio.sfx_on && audio.world_gain > 0.0);
    if let Some(theme) = want
        && !beds.iter().any(|b| b.theme == theme)
    {
        beds.push(Bed { theme, file: server.load(format!("sfx/world/{}.ogg", THEMES[theme])), entity: None, vol: 0.0 });
    }
    let fight = sim.game.phase == Phase::Wave;
    let level = if fight { FIGHTING } else { BUILDING };
    let gain = audio.world_level();
    beds.retain_mut(|b| {
        let goal = if want == Some(b.theme) { level } else { 0.0 };
        if b.entity.is_none() {
            if goal == 0.0 {
                return false;
            }
            let Some(src) = sources.get(&b.file) else { return true };
            let settings = PlaybackSettings { volume: Volume::Linear(0.0), ..PlaybackSettings::ONCE };
            b.entity = Some(commands.spawn((AudioPlayer(loops.add(Music::new(src.clone()))), settings)).id());
        }
        // Comes and goes over about three seconds.
        let step = dt * BUILDING / 3.0;
        b.vol += (goal - b.vol).clamp(-step, step);
        let entity = b.entity.unwrap();
        if goal == 0.0 && b.vol <= 0.001 {
            commands.entity(entity).despawn();
            return false;
        }
        if let Ok(mut sink) = sinks.get_mut(entity) {
            sink.set_volume(Volume::Linear(b.vol * gain));
        }
        true
    });

    *next -= dt * if fight { 0.5 } else { 1.0 };
    if let Some(theme) = want
        && *next <= 0.0
    {
        *next = PAUSE.0 + (PAUSE.1 - PAUSE.0) * audio.chance();
        // Somewhere on the edge of the board.
        let (w, h) = (sim.game.map.w as f32, sim.game.map.h as f32);
        let turn = audio.chance() * std::f32::consts::TAU;
        let at = Vec3::new(w * (0.5 + 0.6 * turn.cos()), 0.5, h * (0.5 + 0.6 * turn.sin()));
        audio.world(theme, SINGLE, at);
    }
}
