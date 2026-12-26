//! Animated creature models: CC0 "Cute Animated Monsters" by Quaternius (converted to glTF),
//! plus some of his "Ultimate Monsters" (the `UM_` models, see `scripts/import_ultimate.py`).
//! `assets/models/manifest.json` records each model's bounds and which animation is which. Their
//! colour sheets are painted by `scripts/paint_creatures.py`; `creature.wesl` draws them, with
//! frost, poison and cracks on the body.

use std::collections::HashMap;

use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

pub type HideMaterial = ExtendedMaterial<StandardMaterial, Hide>;

/// What `creature.wesl` needs to know: the light along the edge and its strength; the color of
/// glowing marks and what to draw (`Guise`); how polished it is, and whether it glows orange
/// itself (cracks in its armour are then white-hot instead) and is an elite (its own color shows
/// through frost).
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(HideKey)]
pub struct Hide {
    #[uniform(100)]
    looks: [Vec4; 3],
}

/// Shapes you can see through still hide their own far side.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct HideKey {
    solid: bool,
}

impl From<&Hide> for HideKey {
    fn from(h: &Hide) -> HideKey {
        HideKey { solid: h.looks[1].w < 2.5 }
    }
}

impl MaterialExtension for Hide {
    fn fragment_shader() -> ShaderRef {
        "embedded://facet/creature.wesl".into()
    }

    fn specialize(_: &MaterialExtensionPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.solid
            && let Some(d) = descriptor.depth_stencil.as_mut()
        {
            d.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

pub struct CreaturePlugin;

impl Plugin for CreaturePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "creature.wesl");
        app.add_plugins(MaterialPlugin::<HideMaterial>::default());
    }
}

/// How a creature can be seen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Guise {
    #[default]
    Plain,
    /// Hidden: only a faint outline.
    Hidden,
    /// One that hides, revealed: a little see-through.
    Revealed,
}

/// What is happening to a creature, each from 0 to 1. Lives on the model entity.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default)]
pub struct State {
    pub guise: Guise,
    pub frost: f32,
    pub poison: f32,
    /// Armour shredded.
    pub torn: f32,
    /// Just struck.
    pub flash: f32,
    /// Makes its pattern its own.
    pub own: u32,
}

impl State {
    /// All of it in one number for the shader (`creature.wesl` takes it apart again).
    pub fn tag(&self) -> u32 {
        // Anything above nothing shows at least a trace.
        let bits = |v: f32, n: u32| if v > 0.0 { (v.min(1.0) * ((1 << n) - 1) as f32).ceil() as u32 } else { 0 };
        bits(self.frost, 5) | bits(self.poison, 5) << 5 | bits(self.torn, 5) << 10 | bits(self.flash, 4) << 15 | (self.own % 32) << 19
    }
}

#[derive(Deserialize)]
struct Entry {
    min: [f32; 3],
    max: [f32; 3],
    walk: Option<usize>,
    fly: Option<usize>,
    death: Option<usize>,
}

pub struct Model {
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    walk: Option<AnimationNodeIndex>,
    fly: Option<AnimationNodeIndex>,
    death: Option<AnimationNodeIndex>,
    /// Model units to world units for a creature one unit tall.
    unit: f32,
    /// Lowest point of the model (some flying models float above their origin).
    min_y: f32,
}

/// The materials of one look: plain, hidden, revealed.
type Hides = [Handle<HideMaterial>; 3];

#[derive(Resource, Default)]
pub struct Models {
    models: HashMap<String, Model>,
    /// By the enemy's look, with `_elite` for elites.
    hides: HashMap<String, Hides>,
    /// Creatures that will play a death animation.
    marked: std::collections::HashSet<Entity>,
    /// The bubble round a shielded one, and the small shields that circle a warded one.
    shield: (Handle<Mesh>, Handle<HideMaterial>),
    wards: Handle<Mesh>,
}

/// Which model each creature look uses.
fn model_for(look: &str) -> &'static str {
    match look {
        "beetle" => "Cyclops",
        "runner" => "Deer",
        "brute" => "GreenDemon",
        "armored" => "Crab",
        "swarm" => "Bee",
        "bat" => "Bat",
        "golem" => "Yeti",
        "wraith" => "Ghost",
        "hydra" => "YellowDragon",
        "hydraling" => "Alien",
        "leviathan" => "Cthulhu",
        "shade" => "Skull",
        "mender" => "Tree",
        "guardian" => "Panda",
        "imp" => "Demon",
        "brood" => "Alien_Tall",
        "warded" => "Cactus",
        // The long game (waves 21-40).
        "slime" => "UM_SpikyBlob",
        "slimelet" => "UM_Blob",
        "sporeling" => "UM_Mushnub",
        "revenant" => "UM_OrcSkull",
        "warlord" => "UM_Orc",
        "ninja" => "UM_Ninja",
        "mushking" => "UM_MushroomKing",
        "gremlin" => "UM_Goleling",
        "phantom" => "UM_GhostSkull",
        "drake" => "UM_Dragon",
        "dragon" => "UM_DragonEvolved",
        _ => "Cyclops",
    }
}

fn hide_name(look: &str, elite: bool) -> String {
    if elite { format!("{look}_elite") } else { look.to_string() }
}

/// The color of the glowing spots on a look's sheet.
fn glow_of(look: &str, elite: bool) -> Vec3 {
    match look {
        "guardian" => Vec3::new(1.15, 0.62, 0.08),
        "imp" if elite => Vec3::new(1.75, 0.42, 0.04),
        "mender" if elite => Vec3::new(0.10, 1.20, 0.42),
        "armored" => Vec3::new(0.12, 0.75, 1.60),
        "shade" if elite => Vec3::new(1.60, 0.25, 2.10),
        "shade" | "phantom" => Vec3::new(0.85, 0.22, 1.9),
        "mender" => Vec3::new(0.30, 0.95, 0.10),
        _ => Vec3::new(1.0, 0.8, 0.4),
    }
}

/// How polished a look is, 0 to 1.
fn polish_of(look: &str, elite: bool) -> f32 {
    match look {
        "armored" | "shade" if elite => 0.8,
        "guardian" if elite => 0.5,
        _ => 0.0,
    }
}

/// The light along its edge.
fn edge_of(look: &str, elite: bool) -> Vec3 {
    if !elite {
        return LIT_EDGE;
    }
    match look {
        "guardian" => Vec3::new(1.25, 0.80, 0.22),
        "imp" => Vec3::new(1.40, 0.42, 0.10),
        "mender" => Vec3::new(0.40, 1.20, 0.70),
        "armored" => Vec3::new(0.50, 0.95, 1.30),
        _ => Vec3::new(0.62, 0.34, 1.50),
    }
}

impl Models {
    pub fn load<'a>(asset_dir: &str, looks: impl Iterator<Item = (&'a str, bool, bool)>, server: &AssetServer, graphs: &mut Assets<AnimationGraph>, meshes: &mut Assets<Mesh>, mats: &mut Assets<HideMaterial>) -> Models {
        let path = std::path::Path::new(asset_dir).join("models/manifest.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("creature models not found at {} (using placeholders)", path.display());
            return Models::default();
        };
        let Ok(entries) = serde_json::from_str::<HashMap<String, Entry>>(&text) else {
            eprintln!("could not read {}", path.display());
            return Models::default();
        };
        let mut out = HashMap::new();
        for (name, e) in entries {
            let file = format!("models/{name}.gltf");
            let clip = |i: Option<usize>| i.map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(file.clone())));
            let clips: Vec<Option<Handle<AnimationClip>>> = vec![clip(e.walk), clip(e.fly), clip(e.death)];
            let present: Vec<Handle<AnimationClip>> = clips.iter().flatten().cloned().collect();
            let (graph, nodes) = AnimationGraph::from_clips(present);
            let mut it = nodes.into_iter();
            let mut next = |c: &Option<Handle<AnimationClip>>| c.as_ref().and_then(|_| it.next());
            let walk = next(&clips[0]);
            let fly = next(&clips[1]);
            let death = next(&clips[2]);
            let height = (e.max[1] - e.min[1]).max(1e-3);
            out.insert(
                name,
                Model {
                    scene: server.load(GltfAssetLabel::Scene(0).from_asset(file.clone())),
                    graph: graphs.add(graph),
                    walk,
                    fly,
                    death,
                    unit: 1.0 / height,
                    min_y: e.min[1],
                },
            );
        }
        let mut hides = HashMap::new();
        for (look, elite, boss) in looks {
            let name = hide_name(look, elite);
            if hides.contains_key(&name) {
                continue;
            }
            // (A look without a sheet of its own keeps the one its model came with.)
            let model = model_for(look);
            let first = if model.starts_with("UM_") { "models/UM_Atlas.png".to_string() } else { format!("models/{model}_Texture.png") };
            let own = [format!("models/skins/{name}.png"), format!("models/skins/{look}.png"), first];
            let sheet = own.iter().find(|p| std::path::Path::new(asset_dir).join(p).exists()).unwrap_or(&own[2]);
            let sheet: Handle<Image> = server.load(sheet.clone());
            let rim = if boss || elite { 0.75 } else { 0.55 };
            let mut hide = |kind: Guise, rim: Vec4, alpha: AlphaMode| {
                mats.add(HideMaterial {
                    // (Both sides: wings are single sheets, and most enemies are seen from behind.)
                    base: StandardMaterial { base_color_texture: Some(sheet.clone()), perceptual_roughness: 0.78, reflectance: 0.3, alpha_mode: alpha, double_sided: true, cull_mode: None, ..default() },
                    extension: Hide { looks: [rim, glow_of(look, elite).extend(kind as u8 as f32), Vec4::new(polish_of(look, elite), (look == "imp" && elite) as u8 as f32, elite as u8 as f32, 0.0)] },
                })
            };
            let rim = edge_of(look, elite).extend(rim);
            hides.insert(
                name,
                [
                    hide(Guise::Plain, rim, AlphaMode::Opaque),
                    hide(Guise::Hidden, HAZE, AlphaMode::Premultiplied),
                    hide(Guise::Revealed, Vec4::new(0.80, 0.74, 1.0, 0.9), AlphaMode::Premultiplied),
                ],
            );
        }
        // A ball that carries its own place in each point, like the creatures do.
        let mut ball = Sphere::new(1.0).mesh().ico(4).unwrap();
        let place: Vec<[f32; 4]> = ball.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).into_iter().flatten().map(|p| [p[0] * 0.5 + 0.5, p[1] * 0.5 + 0.5, p[2] * 0.5 + 0.5, 1.0]).collect();
        ball.insert_attribute(Mesh::ATTRIBUTE_COLOR, place);
        let glass = HideMaterial {
            base: StandardMaterial { alpha_mode: AlphaMode::Premultiplied, ..default() },
            extension: Hide { looks: [Vec4::new(0.14, 0.50, 1.35, 1.0), Vec4::new(0.0, 0.0, 0.0, 3.0), Vec4::ZERO] },
        };
        Models { models: out, hides, marked: Default::default(), shield: (meshes.add(ball), mats.add(glass)), wards: meshes.add(crate::ailments::wards()) }
    }

    /// The bubble round a shielded creature.
    pub fn shield(&self, at: Transform) -> impl Bundle {
        (Mesh3d(self.shield.0.clone()), MeshMaterial3d(self.shield.1.clone()), at, MeshTag::new(0), NotShadowCaster)
    }

    /// The small shields round a warded creature.
    pub fn wards(&self, gold: Handle<StandardMaterial>, at: Transform) -> impl Bundle {
        (Mesh3d(self.wards.clone()), MeshMaterial3d(gold), at, NotShadowCaster)
    }

    pub fn has(&self, look: &str) -> bool {
        self.models.contains_key(model_for(look))
    }

    /// Remembers that a creature root uses a model (so it can play a death animation).
    pub fn mark(&mut self, e: Entity) {
        self.marked.insert(e);
    }

    pub fn has_entity(&mut self, e: Entity) -> bool {
        self.marked.remove(&e)
    }
}

/// The tag of a shield: how much of it is left, and how lately it was struck.
pub fn shield_tag(left: f32, flash: f32, own: u32) -> MeshTag {
    MeshTag::new(State { frost: left, flash, own, ..default() }.tag())
}

/// Drives a creature's animations. Lives on the model entity (child of the creature root).
#[derive(Component)]
pub struct Rig {
    graph: Handle<AnimationGraph>,
    moving: Option<AnimationNodeIndex>,
    death: Option<AnimationNodeIndex>,
    speed: f32,
    player: Option<Entity>,
    /// What it wears, and the drawn parts that wear it (once the model is there).
    hides: Hides,
    parts: Vec<Entity>,
}

/// A killed creature playing its death animation before it disappears.
#[derive(Component)]
pub struct Corpse {
    t: f32,
}

impl Corpse {
    pub fn new() -> Corpse {
        Corpse { t: 0.0 }
    }
}

/// Spawns the model under `parent`. `height` is the creature's height in world units.
pub fn spawn(commands: &mut Commands, models: &Models, parent: Entity, (look, elite): (&str, bool), height: f32, air: bool, anim_speed: f32, state: State) -> Option<(Entity, f32)> {
    let m = models.models.get(model_for(look))?;
    let hides = models.hides.get(&hide_name(look, elite))?.clone();
    let moving = if air { m.fly.or(m.walk) } else { m.walk.or(m.fly) };
    let s = m.unit * height;
    let child = commands
        .spawn((
            WorldAssetRoot(m.scene.clone()),
            // Feet (or the lowest point of a flyer) on the creature's origin.
            Transform::from_scale(Vec3::splat(s)).with_translation(Vec3::Y * -m.min_y * s),
            Rig { graph: m.graph.clone(), moving, death: m.death, speed: anim_speed, player: None, hides, parts: vec![] },
            state,
        ))
        .observe(start_animation)
        .id();
    commands.entity(parent).add_child(child);
    Some((child, s))
}

fn start_animation(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    mut rigs: Query<(&mut Rig, &State)>,
    mut players: Query<&mut AnimationPlayer>,
    meshes: Query<(), With<Mesh3d>>,
) {
    let Ok((mut rig, state)) = rigs.get_mut(ready.entity) else { return };
    rig.parts = children.iter_descendants(ready.entity).filter(|e| meshes.contains(*e)).collect();
    // Dressed at once: the plain material would show the resting places as colors.
    wear(&mut commands, &rig, state);
    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            if let Some(node) = rig.moving {
                // Start creatures at different points in the cycle so crowds don't march in step.
                let offset = (child.index().index() % 17) as f32 * 0.07;
                player.play(node).repeat().set_speed(rig.speed).seek_to(offset);
            }
            commands.entity(child).insert(AnimationGraphHandle(rig.graph.clone()));
            rig.player = Some(child);
            break;
        }
    }
}

/// The light along a creature's edge, and what it is on snow.
const LIT_EDGE: Vec3 = Vec3::new(1.0, 0.94, 0.80);
const DEEP_EDGE: Vec3 = Vec3::new(0.10, 0.16, 0.50);
/// The outline of a hidden one and how dense it is, and what it is on snow.
const HAZE: Vec4 = Vec4::new(0.52, 0.42, 1.05, 1.0);
const DEEP_HAZE: Vec4 = Vec4::new(0.13, 0.08, 0.42, 1.7);

/// Creatures stand out by a bright edge, but on snow by a dark one.
pub fn edges(sim: Res<crate::Sim>, models: Res<Models>, mut mats: ResMut<Assets<HideMaterial>>, mut snowy: Local<bool>) {
    let snow = sim.game.map.theme == "snow";
    if std::mem::replace(&mut *snowy, snow) == snow {
        return;
    }
    for (name, [plain, hidden, _]) in &models.hides {
        if let Some(mut m) = mats.get_mut(hidden) {
            m.extension.looks[0] = if snow { DEEP_HAZE } else { HAZE };
        }
        let look = name.trim_end_matches("_elite");
        let lit = edge_of(look, look.len() < name.len());
        if let Some(mut m) = mats.get_mut(plain) {
            let was = m.extension.looks[0].w;
            let strength = if was < 0.0 { -was - 0.25 } else { was };
            m.extension.looks[0] = if snow { DEEP_EDGE.extend(-(strength + 0.25)) } else { lit.extend(strength) };
        }
    }
}

/// Dresses creatures: their hide, and what is happening to them.
pub fn dress(mut commands: Commands, changed: Query<(&Rig, &State), Changed<State>>) {
    for (rig, state) in &changed {
        wear(&mut commands, rig, state);
    }
}

fn wear(commands: &mut Commands, rig: &Rig, state: &State) {
    for part in &rig.parts {
        let Ok(mut e) = commands.get_entity(*part) else { continue };
        e.remove::<MeshMaterial3d<StandardMaterial>>().insert((MeshMaterial3d(rig.hides[state.guise as usize].clone()), MeshTag::new(state.tag())));
        if state.guise == Guise::Hidden {
            e.insert(NotShadowCaster);
        } else {
            e.remove::<NotShadowCaster>();
        }
    }
}

/// Plays death animations, then sinks and removes the body.
pub fn corpses(
    mut commands: Commands,
    time: Res<Time>,
    mut bodies: Query<(Entity, &mut Corpse, &mut Transform, &Children)>,
    rigs: Query<&Rig>,
    mut states: Query<&mut State>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let dt = time.delta_secs();
    for (e, mut corpse, mut tf, kids) in &mut bodies {
        if corpse.t == 0.0 {
            for k in kids.iter() {
                if let Ok(mut s) = states.get_mut(k) {
                    s.flash = 0.0;
                }
                if let Ok(rig) = rigs.get(k)
                    && let Some(p) = rig.player
                    && let Ok(mut player) = players.get_mut(p)
                {
                    player.stop_all();
                    if let Some(d) = rig.death {
                        player.play(d).set_speed(1.4);
                    }
                }
            }
        }
        corpse.t += dt;
        if corpse.t > 0.9 {
            tf.translation.y -= dt * 0.8;
            tf.scale *= 1.0 - dt * 1.5;
        }
        if corpse.t > 1.6 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every state reaches the shader in its own bits, and even a trace of one shows.
    #[test]
    fn a_tag_holds_every_state() {
        let one = |s: State| s.tag();
        let base = State::default();
        let tags = [
            one(State { frost: 1.0, ..base }),
            one(State { poison: 1.0, ..base }),
            one(State { torn: 1.0, ..base }),
            one(State { flash: 1.0, ..base }),
            one(State { own: 31, ..base }),
        ];
        assert_eq!(base.tag(), 0);
        assert_eq!(tags, [31, 31 << 5, 31 << 10, 15 << 15, 31 << 19]);
        assert_eq!(State { frost: 1.0, poison: 1.0, torn: 1.0, flash: 1.0, own: 31, ..base }.tag(), tags.iter().sum::<u32>());
        assert!(State { frost: 0.001, ..base }.tag() == 1 && State { frost: 7.0, own: 32, ..base }.tag() == 31);
    }

    /// Every enemy has a model, and every model carries its resting shape for the shader.
    #[test]
    fn every_enemy_has_a_model_the_shader_can_read() {
        let (bal, _) = facet_core::data::Balance::load();
        for k in &bal.waves.kinds {
            let path = format!("{}/assets/models/{}.gltf", env!("CARGO_MANIFEST_DIR"), model_for(&k.look));
            let g: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect(&path)).unwrap();
            let name = hide_name(&k.look, k.elite);
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/models/skins/{name}.png")).exists(), "{} has no sheet", k.name);
            if k.elite {
                let sheet = |elite| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/models/skins/{}.png", hide_name(&k.look, elite)))).unwrap();
                assert!(sheet(true) != sheet(false), "{} looks like its ordinary kind", k.name);
            }
            for p in g["meshes"].as_array().unwrap().iter().flat_map(|m| m["primitives"].as_array().unwrap()) {
                assert!(p["attributes"]["COLOR_0"].is_u64(), "{}: run scripts/paint_creatures.py", k.name);
            }
        }
    }
}
