//! Controller support (Steam Deck, Xbox, PlayStation, …).
//!
//! While playing, the left stick moves a cursor over the board cell by cell and the face
//! buttons act on it; the right stick and triggers drive the camera. With a menu open (or on
//! the title screen) the stick / D-pad move a focus highlight between buttons instead (see
//! `nav`). Using the mouse switches the hints back to keyboard and mouse.
//!
//! | Button        | Playing                                   | Menus             |
//! |---------------|-------------------------------------------|-------------------|
//! | Left stick    | move the cursor                           | move focus        |
//! | A             | place / select                            | press             |
//! | B             | deselect, dismiss a tip                   | back              |
//! | X             | keep · remove rock · upgrade special      |                   |
//! | Y             | forge (jumps to a ready recipe first) · combine · targeting |  |
//! | LB / RB       | previous / next tower (new gems first)    | map (title)       |
//! | D-pad ↑ / ↓   | gem quality / top-down view               | move focus        |
//! | D-pad ← / →   | handheld: side panel page; racing: rivals' boards | move focus |
//! | Right stick   | rotate and tilt the camera                | scroll            |
//! | LT / RT       | zoom out / in                             |                   |
//! | L3 / R3       | reset view (race: rivals' boards) / pause |                   |
//! | Start         | menu                                      | close menu        |
//! | Select        | recipe book                               | close book        |

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::input::gamepad::{Gamepad, GamepadButton as B};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use facet_core::game::Phase;
use facet_core::path::Cell;

use crate::audio::Audio;
use crate::menus::Page;
use crate::nav::{Dir, NavInput};
use crate::ui::UiState;
use crate::{view_preset, CamRig, Screen, Sim};

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The controller was used more recently than the mouse: show controller hints.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Debug: show controller hints and the cursor without a controller (`FACET3D_PAD=1`).
pub fn force_active() {
    ACTIVE.store(true, Ordering::Relaxed);
}

/// Repeats a held direction: once at once, then steadily after a short delay.
#[derive(Default)]
struct Repeat {
    held: Option<IVec2>,
    timer: f32,
}

impl Repeat {
    fn step(&mut self, v: Option<IVec2>, dt: f32, rate: f32) -> Option<IVec2> {
        match v {
            None => {
                self.held = None;
                None
            }
            Some(v) if self.held != Some(v) => {
                self.held = Some(v);
                self.timer = 0.3;
                Some(v)
            }
            Some(v) => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.timer += rate;
                    Some(v)
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct Pad {
    /// The board cell under the controller cursor.
    pub cursor: Option<Cell>,
    /// Menu input for the interface this frame.
    pub nav: NavInput,
    /// Dismiss the current tip (B with nothing selected).
    pub dismiss_tip: bool,
    stick: Repeat,
    dpad: Repeat,
}

/// A direction from the left stick, or None inside the dead zone. Also returns how far it's pushed.
fn stick_dir(v: Vec2) -> Option<(IVec2, f32)> {
    let len = v.length();
    if len < 0.45 {
        return None;
    }
    let d = if v.x.abs() > v.y.abs() { IVec2::new(v.x.signum() as i32, 0) } else { IVec2::new(0, v.y.signum() as i32) };
    Some((d, len.min(1.0)))
}

fn dpad_dir(g: &Gamepad) -> Option<IVec2> {
    let mut d = IVec2::ZERO;
    if g.pressed(B::DPadUp) {
        d.y += 1;
    }
    if g.pressed(B::DPadDown) {
        d.y -= 1;
    }
    if g.pressed(B::DPadRight) {
        d.x += 1;
    }
    if g.pressed(B::DPadLeft) {
        d.x -= 1;
    }
    (d != IVec2::ZERO).then(|| if d.x != 0 && d.y != 0 { IVec2::new(0, d.y) } else { d })
}

fn to_dir(v: IVec2) -> Dir {
    match (v.x, v.y) {
        (1, _) => Dir::Right,
        (-1, _) => Dir::Left,
        (_, 1) => Dir::Up,
        _ => Dir::Down,
    }
}

const BUTTONS: [B; 17] = [
    B::South,
    B::East,
    B::North,
    B::West,
    B::LeftTrigger,
    B::RightTrigger,
    B::LeftTrigger2,
    B::RightTrigger2,
    B::Select,
    B::Start,
    B::LeftThumb,
    B::RightThumb,
    B::DPadUp,
    B::DPadDown,
    B::DPadLeft,
    B::DPadRight,
    B::Mode,
];

/// Whether the board is the focus (no menu, book, confirmation or end-of-run summary; a
/// rival's board being watched counts, even after your run is over).
pub fn board_mode(sim: &Sim, st: &UiState) -> bool {
    sim.screen == Screen::Playing
        && st.page.is_none()
        && !st.book
        && st.confirm_rock.is_none()
        && st.forge_menu.is_none()
        && !st.powers_menu
        && (sim.watch.is_some() || !matches!(sim.game.phase, Phase::GameOver | Phase::Victory))
}

#[allow(clippy::too_many_arguments)]
pub fn gamepad(
    pads: Query<&Gamepad>,
    time: Res<Time>,
    motion: Res<AccumulatedMouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut sim: ResMut<Sim>,
    mut st: ResMut<UiState>,
    mut rig: ResMut<CamRig>,
    mut pad: ResMut<Pad>,
    mut audio: ResMut<Audio>,
) {
    pad.nav = NavInput::default();
    // The mouse takes over again as soon as it moves or clicks.
    if motion.delta.length() > 2.0 || mouse.get_just_pressed().next().is_some() {
        ACTIVE.store(false, Ordering::Relaxed);
    }
    let dt = time.delta_secs().min(0.1);
    // Combine every connected controller.
    let pressed = |b: B| pads.iter().any(|g| g.just_pressed(b));
    let left = pads.iter().map(|g| g.left_stick()).fold(Vec2::ZERO, |a, v| if v.length() > a.length() { v } else { a });
    let right = pads.iter().map(|g| g.right_stick()).fold(Vec2::ZERO, |a, v| if v.length() > a.length() { v } else { a });
    let trig = |b: B| pads.iter().filter_map(|g| g.get(b)).fold(0.0f32, f32::max);
    let dpad = pads.iter().find_map(dpad_dir);
    let used = pads.iter().any(|g| BUTTONS.iter().any(|&b| g.just_pressed(b))) || left.length() > 0.45 || right.length() > 0.3;
    if used {
        ACTIVE.store(true, Ordering::Relaxed);
    }
    if !active() || sim.screen == Screen::Editor || pads.is_empty() {
        pad.stick = Repeat::default();
        pad.dpad = Repeat::default();
        return;
    }

    if !board_mode(&sim, &st) {
        menus(&mut sim, &mut st, &mut pad, pressed, left, right, dpad, dt);
        return;
    }

    if sim.watch.is_some() || sim.game.playback.is_some() {
        watching(&mut sim, &mut st, &mut rig, pressed, left, right, trig(B::LeftTrigger2) - trig(B::RightTrigger2), dpad, &mut pad, dt);
        return;
    }

    // ---- Playing: the board cursor and actions.
    let rivals = sim.rivals.len();
    let hh = crate::ui::handheld(&sim.save.settings);
    let g = &mut sim.game;
    let (w, h) = (g.map.w, g.map.h);
    let cur = *pad.cursor.get_or_insert((rig.focus.x.floor() as i32, rig.focus.z.floor() as i32));
    let mut cur = (cur.0.clamp(0, w - 1), cur.1.clamp(0, h - 1));

    // Left stick: step the cursor, relative to the camera (up = away from the camera).
    let (sd, push) = stick_dir(left).map_or((None, 0.0), |(d, p)| (Some(d), p));
    let rate = 0.16 - 0.09 * ((push - 0.45) / 0.55).clamp(0.0, 1.0);
    if let Some(v) = pad.stick.step(sd, dt, rate) {
        let fwd = Vec2::new(-rig.yaw.sin(), -rig.yaw.cos());
        let rgt = Vec2::new(rig.yaw.cos(), -rig.yaw.sin());
        let world = rgt * v.x as f32 + fwd * v.y as f32;
        let step = if world.x.abs() > world.y.abs() { (world.x.signum() as i32, 0) } else { (0, world.y.signum() as i32) };
        cur = ((cur.0 + step.0).clamp(0, w - 1), (cur.1 + step.1).clamp(0, h - 1));
        // While choosing, the new gem under the cursor is the selected one, so the tray's
        // prompts (keep, combine, forge) always describe the gem you're on.
        let i = g.idx(cur);
        if g.phase == Phase::Choose && g.tower(i).is_some_and(|t| t.fresh) {
            g.selected = Some(i);
        }
    }

    // Planning: A draws (held, with the stick), X clears, B or L3 closes. Only the camera,
    // pause and menus work beside it.
    let trial = g.trial.is_some();
    let planning = st.plan.open || trial;
    let mut turn = 0;
    if trial {
        if pressed(B::South) {
            st.trial.press(g, cur);
        } else if pads.iter().any(|p| p.pressed(B::South)) {
            st.trial.drag(g, cur);
        } else {
            st.trial.release();
        }
        if pressed(B::West) {
            st.trial.clear_or_undo(g);
        }
        st.trial_keys = (pressed(B::North), pressed(B::LeftThumb));
        turn = pressed(B::RightTrigger) as i32 - pressed(B::LeftTrigger) as i32;
    } else if planning {
        if pressed(B::South) {
            st.plan.press(g, cur, false);
        } else if pads.iter().any(|p| p.pressed(B::South)) {
            st.plan.drag(g, cur);
        } else {
            st.plan.release();
        }
        if pressed(B::West) {
            st.plan.clear_or_undo();
        }
        if pressed(B::East) || pressed(B::LeftThumb) {
            st.plan.open = false;
            audio.click();
        }
    }
    let act = |b: B| !planning && pressed(b);

    // D-pad: gem quality, pause, rivals' boards.
    let mut watch_req = None;
    if let Some(v) = pad.dpad.step(dpad, dt, 0.35) {
        match (v.x, v.y) {
            (0, 1) if !planning => {
                g.buy_luck();
            }
            (0, -1) => st.paused = !st.paused,
            // Handheld: the side panel's pages (L3 still watches the rivals' boards).
            (x, 0) if hh => st.side_page = st.side_page.cycle(x, rivals > 0),
            // Racing: watch the rivals' boards.
            (x, 0) if rivals > 0 => watch_req = Some(x),
            _ => {}
        }
    }
    // LT / RT: game speed.
    if pressed(B::LeftTrigger2) {
        st.speed = (st.speed / 2).max(1);
    }
    if pressed(B::RightTrigger2) {
        st.speed = (st.speed * 2).min(crate::MAX_SPEED);
    }

    // LB / RB: jump between towers (this round's new gems while choosing).
    let cycle = if act(B::RightTrigger) { 1 } else if act(B::LeftTrigger) { -1 } else { 0 };
    if cycle != 0 && g.cycle_draft(cycle) {
        audio.click();
    } else if cycle != 0
        && let Some(i) = g.cycle_selection(cycle)
    {
        cur = (i as i32 % w, i as i32 / w);
        audio.click();
    }

    if act(B::South) {
        crate::click_cell(g, cur, &mut audio);
    }
    if act(B::East) {
        if g.selected.is_some() {
            g.selected = None;
        } else {
            pad.dismiss_tip = true;
        }
    }
    let ci = g.idx(cur);
    let cursor_fresh = g.tower(ci).is_some_and(|t| t.fresh);
    // X: everything you can do with the tower or rock under the cursor (else the selected
    // one), in a menu, likeliest first. Nothing that spends gold or ends the round happens on
    // a single press.
    if act(B::West) {
        let _ = cursor_fresh;
        let target = if g.is_rock(ci) || g.tower(ci).is_some() { Some(ci) } else { g.selected };
        match target {
            Some(at) if !crate::ui::all_options(g, at).is_empty() => {
                g.selected = Some(at);
                st.forge_menu = Some((at, crate::ui::ForgeMenu::All));
                audio.click();
            }
            Some(at) if g.phase == Phase::Build && g.tower(at).is_some_and(|t| t.fresh) => g.flash("Place all your gems, then choose one to keep"),
            _ => {}
        }
    }
    // Y: during a wave the emergency powers; otherwise go to the next thing worth a look (a
    // ready recipe, a useful recut, an upgrade you can afford). It only moves the cursor.
    if act(B::North) {
        if g.phase == Phase::Wave {
            st.powers_menu = true;
        } else {
            let spots = crate::ui::attention_spots(g);
            let here = spots.iter().position(|&(i, _)| i == ci);
            match here.map_or(spots.first(), |k| spots.get((k + 1) % spots.len())).cloned() {
                Some((at, why)) => {
                    g.selected = Some(at);
                    cur = (at as i32 % w, at as i32 / w);
                    g.flash(why);
                    audio.click();
                }
                None => g.flash("Nothing needs a look right now"),
            }
        }
    }
    if pressed(B::Start) {
        st.page = Some(Page::Pause);
    }
    if pressed(B::Select) && !trial {
        st.book = true;
    }
    // R3: normal view ↔ top-down (each centred on the board).
    if pressed(B::RightThumb) {
        rig.top = !rig.top;
        rig.target = Some(view_preset(w as f32, h as f32, rig.top, rig.aspect));
        rig.manual = false;
    }
    // L3 (or the D-pad's left / right): racing, watch the rivals' boards in turn.
    if act(B::LeftThumb) && rivals > 0 {
        sim.cycle_watch(1);
    } else if act(B::LeftThumb) && crate::plan::allowed(&sim) {
        st.plan.open = true;
        audio.click();
    } else if let Some(d) = watch_req {
        sim.cycle_watch(d);
    }
    pad.cursor = Some(cur);

    if turn != 0 {
        crate::trials::step(&mut sim, turn);
        pad.cursor = None;
        return;
    }
    // Camera: the right stick turns (left / right) and zooms (up / down); the view follows
    // the cursor.
    let _ = trig;
    stick_camera(&mut rig, right, w as f32, h as f32, dt);
    let target = Vec3::new(cur.0 as f32 + 0.5, 0.0, cur.1 as f32 + 0.5);
    let off = Vec3::new(target.x - rig.focus.x, 0.0, target.z - rig.focus.z);
    let slack = rig.dist * 0.22;
    // (Not while easing to a preset view: that would cancel it.)
    if rig.target.is_none() && off.length() > slack {
        let pull = off.normalize() * (off.length() - slack) * (1.0 - (-dt * 6.0).exp());
        rig.focus += pull;
        rig.target = None;
        rig.manual = true;
    }
}

/// The right stick: left / right turns the camera, up / down zooms, and the angle follows the
/// zoom (lower when close, steeper when far) unless the view is top-down.
fn stick_camera(rig: &mut CamRig, right: Vec2, w: f32, h: f32, dt: f32) {
    if right.x.abs() > 0.15 {
        rig.yaw -= right.x * 2.2 * dt;
        rig.target = None;
        rig.manual = true;
    }
    if right.y.abs() > 0.15 {
        rig.dist = (rig.dist * (1.0 - right.y * 1.4 * dt)).clamp(6.0, 90.0);
        if !rig.top {
            // Through the default view's angle (58°) at its distance.
            let (_, _, pitch, dist) = view_preset(w, h, false, rig.aspect);
            rig.pitch = (pitch - 0.46 + rig.dist / dist * 0.46).clamp(0.5, 1.3);
        }
        rig.target = None;
        rig.manual = true;
    }
}

/// Watching a rival's board: no cursor; L3 / RB next board, LB previous, B back to yours.
/// The left stick pans and the right stick turns the camera.
#[allow(clippy::too_many_arguments)]
fn watching(sim: &mut Sim, st: &mut UiState, rig: &mut CamRig, pressed: impl Fn(B) -> bool, left: Vec2, right: Vec2, zoom: f32, dpad: Option<IVec2>, pad: &mut Pad, dt: f32) {
    if pressed(B::LeftThumb) || pressed(B::RightTrigger) {
        sim.cycle_watch(1);
    }
    if pressed(B::LeftTrigger) {
        sim.cycle_watch(-1);
    }
    if pressed(B::LeftTrigger2) {
        st.speed = (st.speed / 2).max(1);
    }
    if pressed(B::RightTrigger2) {
        st.speed = (st.speed * 2).min(crate::MAX_SPEED);
    }
    if pressed(B::East) {
        sim.watch = None;
    }
    if pressed(B::Start) && !matches!(sim.game.phase, Phase::GameOver | Phase::Victory) {
        st.page = Some(Page::Pause);
    }
    let (w, h) = (sim.game.map.w as f32, sim.game.map.h as f32);
    if pressed(B::RightThumb) {
        rig.top = !rig.top;
        rig.target = Some(view_preset(w, h, rig.top, rig.aspect));
        rig.manual = false;
    }
    if let Some(v) = pad.dpad.step(dpad, dt, 0.35) {
        match (v.x, v.y) {
            (0, -1) => st.paused = !st.paused,
            (x, 0) => sim.cycle_watch(x),
            _ => {}
        }
    }
    let _ = zoom;
    stick_camera(rig, right, w, h, dt);
    if left.length() > 0.2 {
        let fwd = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
        let rgt = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
        let speed = rig.dist * 0.9 * dt;
        rig.focus += (rgt * left.x + fwd * left.y) * speed;
        rig.focus.x = rig.focus.x.clamp(0.0, w);
        rig.focus.z = rig.focus.z.clamp(0.0, h);
        rig.target = None;
        rig.manual = true;
    }
}

/// Menus and the title screen: focus moves, press, back.
#[allow(clippy::too_many_arguments)]
fn menus(sim: &mut Sim, st: &mut UiState, pad: &mut Pad, pressed: impl Fn(B) -> bool, left: Vec2, right: Vec2, dpad: Option<IVec2>, dt: f32) {
    let stick = stick_dir(left).map(|(d, _)| d);
    let dir = pad.stick.step(stick, dt, 0.12).or(pad.dpad.step(dpad, dt, 0.12));
    pad.nav.dir = dir.map(to_dir);
    pad.nav.press = pressed(B::South);
    pad.nav.tab_step = i32::from(pressed(B::RightTrigger)) - i32::from(pressed(B::LeftTrigger));
    if right.y.abs() > 0.2 {
        pad.nav.scroll = right.y * 900.0 * dt;
    }
    let playing = sim.screen == Screen::Playing;
    if st.journey.is_some() || sim.game.in_camp() {
        if pressed(B::East) {
            if st.journey.is_some() { st.back(); }
            else { crate::ui::handle_request(sim, st, crate::menus::Request::Quit); }
        }
        return;
    }
    if !playing && (st.arcade.open || st.seed_open || st.options_open) {
        if pressed(B::East) {
            st.back();
        }
        return;
    }
    if pressed(B::East) {
        if !playing {
            st.back();
        } else if st.confirm_rock.is_some() {
            st.confirm_rock = None;
        } else if st.forge_menu.is_some() {
            st.forge_menu = None;
        } else if st.powers_menu {
            st.powers_menu = false;
        } else if st.book {
            st.book = false;
        } else if let Some(p) = st.page {
            st.page = if p == Page::Pause { None } else { Some(Page::Pause) };
        }
    }
    if playing && pressed(B::Start) {
        st.page = match st.page {
            None if !matches!(sim.game.phase, Phase::GameOver | Phase::Victory) => Some(Page::Pause),
            _ => None,
        };
        st.book = false;
    }
    if playing && pressed(B::Select) && st.page.is_none() {
        st.book = !st.book;
    }
    if !playing && st.page.is_none() && st.menu == crate::title::Menu::Setup {
        if pressed(B::Start) {
            st.start_run = true;
        }
        let n = sim.maps.len();
        if pressed(B::RightTrigger) {
            sim.select_map((sim.map + 1) % n);
        }
        if pressed(B::LeftTrigger) {
            sim.select_map((sim.map + n - 1) % n);
        }
    }
}

/// `FACET3D_PADLOG=1`: prints each controller and every button it reports, for checking mappings.
pub fn pad_log(pads: Query<(Entity, &Gamepad, Option<&Name>), Added<Gamepad>>, all: Query<(Entity, &Gamepad)>) {
    if std::env::var_os("FACET3D_PADLOG").is_none() {
        return;
    }
    for (e, g, n) in &pads {
        eprintln!("PADLOG connected {e:?} name={:?} vendor={:?} product={:?}", n.map(|n| n.as_str()), g.vendor_id(), g.product_id());
    }
    for (e, g) in &all {
        for b in g.get_just_pressed() {
            eprintln!("PADLOG {e:?} pressed {b:?}");
        }
    }
}

/// Controllers missing from the bundled SDL database. Without an entry the X and Y buttons come
/// through swapped (the Linux driver reports X as BTN_X, which the fallback reads as "north").
/// Same layout as the Xbox 360 pad, since they use the same `xpad` driver.
const EXTRA_MAPPINGS: &[&str] = &[
    "03000000c82d00000b31000014010000,8BitDo Ultimate 2 Wireless,a:b0,b:b1,back:b6,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b8,leftshoulder:b4,leftstick:b9,lefttrigger:a2,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b10,righttrigger:a5,rightx:a3,righty:a4,start:b7,x:b2,y:b3,platform:Linux,",
];

/// Adds [`EXTRA_MAPPINGS`] to `SDL_GAMECONTROLLERCONFIG` (keeping any Steam set), which gilrs
/// reads when it starts. Call first thing in `main`, before any threads exist.
pub fn add_mappings() {
    let mut cfg = std::env::var("SDL_GAMECONTROLLERCONFIG").unwrap_or_default();
    for m in EXTRA_MAPPINGS {
        let guid = &m[..32];
        if !cfg.contains(guid) {
            if !cfg.is_empty() && !cfg.ends_with('\n') {
                cfg.push('\n');
            }
            cfg.push_str(m);
            cfg.push('\n');
        }
    }
    // SAFETY: called at the very start of main, while the program is still single-threaded.
    unsafe { std::env::set_var("SDL_GAMECONTROLLERCONFIG", cfg) };
}
