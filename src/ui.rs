//! The 2D interface drawn over the 3D scene with egui: title screen (map and difficulty),
//! the side panel, the recipe book and in-game overlays (banners, boss bar, end screen).

use std::sync::Arc;

use bevy::prelude::*;
use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Vec2 as V2,
};
use bevy_egui::EguiContexts;
use facet_core::color::Color as CColor;
use facet_core::data::{Balance, Ing, MapDef};
use facet_core::game::{rgb, Event, FxKind, Game, Kind, Mutator, Phase, Stats, Target, Tower};
use facet_core::path::{full_route, Cell};
use facet_core::game::Contest;
use facet_core::bot;
use facet_core::race;

use crate::audio::Audio;
use crate::menus::{self, Page, Request};
use crate::nav::{self, Group, NavExt};
use crate::glyph;
use crate::pad::{self, Pad};
use crate::{Screen, Sim};

pub const PANEL_W: f32 = 350.0;
/// The side panel is a little narrower in the handheld layout, leaving the board more room at
/// the bigger interface sizes.
pub const PANEL_W_HANDHELD: f32 = 316.0;

/// The side panel's width in points.
pub fn panel_w(s: &facet_core::save::Settings) -> f32 {
    if handheld(s) { PANEL_W_HANDHELD } else { PANEL_W }
}

pub(crate) const TEXT: Color32 = Color32::from_rgb(237, 232, 219);
pub(crate) const DIM: Color32 = Color32::from_rgb(161, 156, 143);
pub(crate) const GOLD: Color32 = Color32::from_rgb(237, 196, 107);
pub(crate) const INFO: Color32 = Color32::from_rgb(140, 204, 255);
pub(crate) const BAD: Color32 = Color32::from_rgb(255, 97, 84);
pub(crate) const GOOD: Color32 = Color32::from_rgb(128, 230, 140);
pub(crate) const RECIPE: Color32 = Color32::from_rgb(255, 148, 242);
pub(crate) const STONE: Color32 = Color32::from_rgb(38, 35, 32);
pub(crate) const PANEL_BG: Color32 = Color32::from_rgb(16, 14, 12);

pub(crate) fn heading() -> FontFamily {
    FontFamily::Name("heading".into())
}

pub(crate) fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub(crate) fn c32(c: CColor) -> Color32 {
    Color32::from_rgb((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8)
}

pub(crate) fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub(crate) fn lerp32(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub(crate) fn diff_color(d: usize) -> Color32 {
    [GOOD, GOLD, BAD][d.min(2)]
}

fn tier_rim(t: usize) -> Color32 {
    [
        Color32::from_rgb(130, 125, 118),
        Color32::from_rgb(196, 125, 70),
        Color32::from_rgb(215, 222, 232),
        Color32::from_rgb(255, 200, 82),
        Color32::from_rgb(255, 240, 180),
    ][t.min(4)]
}

/// Records with other run lengths and mutators are kept separately:
/// "Map / Difficulty · 40 waves + Haste + Horde" (the default length adds nothing, so older
/// records still match).
pub fn record_key_with(map: &str, diff: &str, length: Option<u32>, mutators: &[Mutator]) -> String {
    facet_core::save::record_key(map, diff, length, mutators)
}

/// The run length for record keys: None for the default length.
/// Last One Standing runs keep their own records (they never win, they outlast), apart from
/// the same map's 20-wave runs.
pub fn contest_key(key: String, last_standing: bool, draft: bool) -> String {
    let key = if draft { format!("{key} · Draft") } else { key };
    if last_standing { format!("{key} · Last One Standing") } else { key }
}

pub fn length_tag(bal: &Balance, length: u32) -> Option<u32> {
    (length != bal.wave_count()).then_some(length)
}

/// The handheld layout's side panel pages.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SidePage {
    /// The selected tower or rock, recipes and gem quality.
    #[default]
    Tower,
    /// Gem quality, the current / next wave, the waves after it and this wave's damage.
    Waves,
    Rivals,
}

impl SidePage {
    pub fn cycle(self, dir: i32, racing: bool) -> Self {
        let pages = [Self::Tower, Self::Waves, Self::Rivals];
        let n = if racing { 3 } else { 2 };
        pages[(self as i32 + dir).rem_euclid(n) as usize]
    }
}

/// A 1280×800 Deck keeps roughly 917 pixels for the board and fits the powers in one row.
pub(crate) const HANDHELD_SCALE: f32 = 1.15;

pub(crate) fn automatic_scale(s: &facet_core::save::Settings, height: f32) -> f32 {
    if handheld(s) {
        HANDHELD_SCALE
    } else {
        ((height / 1080.0 * 20.0).round() / 20.0).clamp(1.0, 1.5)
    }
}

#[cfg(test)]
#[test]
fn handheld_auto_leaves_manual_and_desktop_sizes_alone() {
    use facet_core::save::{Layout, Settings};
    let mut s = Settings { layout: Layout::Handheld, ui_auto: Some(true), ..Default::default() };
    let mut st = UiState::default();
    st.auto_scale = automatic_scale(&s, 800.0);
    assert_eq!(base_scale(&s, &st), 1.15);
    s.ui_auto = Some(false);
    for scale in [1.0, 1.15, 1.3, 1.45] {
        s.ui_scale = scale;
        assert_eq!(base_scale(&s, &st), scale);
    }
    s.layout = Layout::Desktop;
    assert_eq!(automatic_scale(&s, 800.0), 1.0);
    assert_eq!(automatic_scale(&s, 1440.0), 1.35);
}

/// The interface size in use. The menus are laid out for up to 130% (the 1280x800 handheld
/// screen); only the game itself, with no menu open, goes bigger.
pub fn zoom(sim: &Sim, st: &UiState) -> f32 {
    let menu = sim.screen != Screen::Playing || st.page.is_some() || sim.game.in_camp();
    base_scale(&sim.save.settings, st).clamp(0.75, if menu { 1.3 } else { 2.0 })
}

/// The chosen interface size, or the automatic one for this window.
pub fn base_scale(s: &facet_core::save::Settings, st: &UiState) -> f32 {
    if s.ui_auto == Some(true) { st.auto_scale } else { s.ui_scale }
}

/// The handheld layout is on (the setting, or "Auto" on a Steam Deck).
pub fn handheld(s: &facet_core::save::Settings) -> bool {
    use facet_core::save::Layout;
    match s.layout {
        Layout::Auto => crate::on_handheld(),
        Layout::Desktop => false,
        Layout::Handheld => true,
    }
}

/// Interface state shared between input, simulation and drawing.
#[derive(Resource)]
pub struct UiState {
    /// The automatic interface size for the current window (see `base_scale`).
    pub auto_scale: f32,
    pub speed: u32,
    pub paused: bool,
    pub book: bool,
    pub new_best: bool,
    /// The Race just finished was the fastest yet on this record.
    pub new_best_race: bool,
    pub banner: Option<(String, Color32, f32)>,
    pub shake: f32,
    pub vignette: f32,
    pub gate_flash: f32,
    report_wave: Option<u32>,
    /// The pointer was over the interface last frame (so board clicks are ignored).
    pub pointer_over_ui: bool,
    pub hover: Option<Cell>,
    /// With "click twice to place": the cell marked by the first click.
    pub marked: Option<Cell>,
    /// A gem in the bottom tray under the pointer (highlighted on the board).
    pub tray_hover: Option<usize>,
    /// Top of the tray and the reminders above it, while they show (messages go above).
    pub tray_top: Option<f32>,
    /// The wave whose start was last autosaved.
    pub autosaved: Option<u32>,
    /// Cached path preview for the hovered cell: (cell, board rev, route or None if blocking).
    pub preview: Option<(Cell, u64, Option<Vec<Cell>>)>,
    pub run_won: bool,
    pub run_ended: bool,
    /// A camera preset requested from the panel (false: angled, true: top-down).
    pub cam_request: Option<bool>,
    /// Open menu page, if any.
    pub page: Option<Page>,
    /// Title screen: the New Run page is open (otherwise the main menu).
    pub new_run: bool,
    pub report_tab: usize,
    pub journey: Option<facet_core::game::expedition::Expedition>,
    pub arcade: crate::arcade::Arcade,
    pub seed_open: bool,
    seed_input: String,
    seed_error: Option<&'static str>,
    pub seed: Option<u64>,
    /// Start the run on the New Run page (controller Start button).
    pub start_run: bool,
    /// Race: a click asked to watch a board (`Some(None)` = your own), applied by the
    /// interface since the HUD only reads the sim.
    pub watch_req: Option<Option<usize>>,
    /// A rock waiting for removal confirmation.
    pub confirm_rock: Option<usize>,
    /// Board cell and the choices to show for it.
    pub(crate) forge_menu: Option<(usize, ForgeMenu)>,
    /// The emergency powers menu is open (controller, during a wave).
    pub powers_menu: bool,
    /// A text field has keyboard focus (so shortcuts are ignored).
    pub typing: bool,
    /// Upcoming waves played against your board (background thread).
    pub forecast: crate::forecast::Forecaster,
    /// The wave being fought and the lives lost before it (for "clear it without a loss").
    pub wave_lives: Option<(u32, i32)>,
    /// Achievements just unlocked, with when they were first shown.
    pub toasts: Vec<(&'static facet_core::trophy::Achievement, Option<f32>)>,
    /// The race result has been checked for achievements.
    pub race_checked: bool,
    /// Race: your place, rival notices and wave results.
    pub race: crate::rivals::RaceUi,
    /// Debug: FACET3D_TOAST has been read.
    pub toast_env_read: bool,
    /// Damage dealt by each tower cell when the current (or last) wave started.
    pub wave_dmg: Vec<(usize, f32)>,
    /// The bare map's route length, by map name (see `Game::bare_route_len`).
    pub bare_len: Option<(String, usize)>,
    /// Handheld layout: which page of the side panel shows.
    pub side_page: SidePage,
    /// Handheld layout: the selection and wave phase last frame (the page follows changes).
    side_seen: (Option<usize>, bool),
    fonts_set: bool,
    title_routes: Vec<Vec<Cell>>,
}

impl Default for UiState {
    fn default() -> UiState {
        UiState {
            auto_scale: 1.0,
            speed: std::env::var("FACET3D_SPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, crate::MAX_SPEED),
            paused: false,
            book: false,
            new_best: false,
            new_best_race: false,
            banner: None,
            shake: 0.0,
            vignette: 0.0,
            gate_flash: 0.0,
            report_wave: None,
            pointer_over_ui: false,
            hover: None,
            marked: None,
            tray_hover: None,
            tray_top: None,
            autosaved: None,
            preview: None,
            run_won: false,
            run_ended: false,
            cam_request: None,
            page: None,
            new_run: false,
            report_tab: 0,
            journey: None,
            arcade: default(),
            seed_open: false,
            seed_input: String::new(),
            seed_error: None,
            seed: None,
            start_run: false,
            watch_req: None,
            confirm_rock: None,
            forge_menu: None,
            powers_menu: false,
            typing: false,
            forecast: Default::default(),
            wave_lives: None,
            toasts: Vec::new(),
            race_checked: false,
            race: Default::default(),
            toast_env_read: false,
            wave_dmg: Vec::new(),
            bare_len: None,
            side_page: SidePage::Waves,
            side_seen: (None, false),
            fonts_set: false,
            title_routes: Vec::new(),
        }
    }
}

impl UiState {
    /// Anything that stops the game clock (menus, book, confirmation).
    pub fn blocking(&self) -> bool {
        self.paused || self.book || self.page.is_some() || self.confirm_rock.is_some()
    }

    pub fn reset_run(&mut self) {
        let keep_speed = self.speed;
        let fonts = self.fonts_set;
        let routes = std::mem::take(&mut self.title_routes);
        let toasts = std::mem::take(&mut self.toasts);
        let mut arcade = std::mem::take(&mut self.arcade);
        arcade.open = false;
        arcade.preview = None;
        *self = UiState { arcade, speed: keep_speed, fonts_set: fonts, title_routes: routes, toasts, toast_env_read: self.toast_env_read, ..default() };
    }

    /// Reacts to simulation events with banners, shake and red flashes.
    pub fn effect(&mut self, e: &Event) {
        match e {
            Event::Combine { .. } => self.shake = self.shake.max(0.08),
            Event::Forge { .. } => self.shake = self.shake.max(0.15),
            Event::Death { boss: true, .. } => self.shake = self.shake.max(0.35),
            Event::GateWarning => self.gate_flash = 3.0,
            Event::Leak { lives } => {
                self.shake = self.shake.max(0.1 + *lives as f32 * 0.03);
                self.vignette = 1.0;
            }
            Event::WaveStart { boss, name, number } => {
                self.gate_flash = 0.0;
                let (t, col) = if *boss { (format!("Wave {number}  ·  {}", name.to_uppercase()), BAD) } else { (format!("Wave {number}  ·  {name}"), GOLD) };
                self.banner = Some((t, col, 0.0));
                if *boss {
                    self.shake = self.shake.max(0.12);
                }
            }
            Event::WaveClear => self.banner = Some(("Wave cleared".into(), GOOD, 0.0)),
            Event::Victory => self.banner = None,
            _ => {}
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some(b) = &mut self.banner {
            b.2 += dt;
            if b.2 > 2.4 {
                self.banner = None;
            }
        }
        self.shake = (self.shake - dt * 0.8).max(0.0);
        self.gate_flash = (self.gate_flash - dt).max(0.0);
        self.vignette = (self.vignette - dt * 1.5).max(0.0);
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("cinzel".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Cinzel.ttf"))));
    fonts.font_data.insert("lib".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"))));
    fonts.font_data.insert("libb".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "lib".into());
    fonts.families.insert(heading(), vec!["cinzel".into(), "lib".into()]);
    fonts.families.insert(bold(), vec!["libb".into(), "lib".into()]);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
    let v = &mut style.visuals;
    v.override_text_color = Some(TEXT);
    v.widgets.inactive.weak_bg_fill = STONE;
    v.widgets.inactive.bg_fill = STONE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, alpha(GOLD, 0.55));
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(58, 52, 44);
    v.widgets.hovered.bg_stroke = Stroke::new(1.5, GOLD);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(76, 66, 50);
    v.widgets.active.bg_stroke = Stroke::new(1.5, GOLD);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, alpha(GOLD, 0.2));
    style.spacing.item_spacing = V2::new(6.0, 5.0);
    style.spacing.button_padding = V2::new(8.0, 5.0);
    });
}

// ---------------------------------------------------------------------------------------------
// Small drawing helpers

/// A gem's own small picture on a ring in its quality's color.
fn gem_icon(p: &egui::Painter, c: Pos2, r: f32, g: &Game, kind: Kind, rank: usize) {
    let col = c32(g.color(kind));
    let Kind::Gem(n) = kind else { return plain_icon(p, c, r, col, GOLD) };
    let def = &g.bal.gems[n];
    let rim = tier_rim(rank);
    let Some(tex) = pictured(p.ctx(), (&def.name, rank, def.color), { let (name, color) = (def.name.clone(), def.color.map(|v| v as f32 / 255.0)); move |size| Some(crate::gems::picture(&name, color, rank, size)) }) else {
        return plain_icon(p, c, r, col, rim);
    };
    p.circle_filled(c, r * 0.95, lerp32(col, Color32::BLACK, 0.80));
    p.circle_stroke(c, r * 0.92, Stroke::new(r * 0.10, rim));
    p.image(tex.id(), Rect::from_center_size(c, V2::splat(r * 1.52)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// A simple crystal on a ring, until a picture is ready or where there is none.
fn plain_icon(p: &egui::Painter, c: Pos2, r: f32, col: Color32, rim: Color32) {
    p.circle_filled(c, r * 0.95, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
    p.circle_stroke(c, r * 0.92, Stroke::new(r * 0.12, rim));
    let (top, right, foot, left) = (c + V2::new(0.0, -r * 0.7), c + V2::new(r * 0.42, 0.0), c + V2::new(0.0, r * 0.7), c + V2::new(-r * 0.42, 0.0));
    p.add(Shape::convex_polygon(vec![top, c, left], lerp32(col, Color32::WHITE, 0.4), Stroke::NONE));
    p.add(Shape::convex_polygon(vec![top, right, c], col, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![left, c, foot], lerp32(col, Color32::BLACK, 0.15), Stroke::NONE));
    p.add(Shape::convex_polygon(vec![c, right, foot], lerp32(col, Color32::BLACK, 0.4), Stroke::NONE));
}

/// A small picture on its way from a background task, or finished (None: there isn't one).
#[derive(Clone)]
enum Picture {
    Coming(std::sync::Arc<std::sync::OnceLock<Option<Vec<u8>>>>),
    Ready(Option<egui::TextureHandle>),
}

/// A picture made once by `make` (given its size in pixels) and kept. None if there is none, or
/// not yet: drawing one takes many milliseconds, so it happens in the background.
fn pictured(ctx: &egui::Context, key: impl std::hash::Hash + std::fmt::Debug, make: impl FnOnce(usize) -> Option<Vec<u8>> + Send + 'static) -> Option<egui::TextureHandle> {
    const SIZE: usize = 96;
    let id = egui::Id::new(("picture", key));
    let coming = match ctx.data(|d| d.get_temp::<Picture>(id)) {
        Some(Picture::Ready(tex)) => return tex,
        Some(Picture::Coming(c)) => c,
        None => {
            let c = std::sync::Arc::new(std::sync::OnceLock::new());
            let out = c.clone();
            bevy::tasks::AsyncComputeTaskPool::get().spawn(async move { let _ = out.set(make(SIZE)); }).detach();
            ctx.data_mut(|d| d.insert_temp(id, Picture::Coming(c.clone())));
            c
        }
    };
    let Some(made) = coming.get() else {
        ctx.request_repaint();
        return None;
    };
    let tex = made.as_ref().map(|px| {
        let image = egui::ColorImage::from_rgba_unmultiplied([SIZE, SIZE], px);
        ctx.load_texture(format!("{id:?}"), image, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
    });
    ctx.data_mut(|d| d.insert_temp(id, Picture::Ready(tex.clone())));
    tex
}

/// Quality pips: one small diamond per quality (Rough … Radiant), filled up to `tier` in that
/// quality's color. Read left to right: more filled = better.
pub(crate) fn quality_pips(p: &egui::Painter, center: Pos2, tier: usize, max: usize, size: f32) {
    let n = max + 1;
    let gap = size * 1.15;
    let x0 = center.x - gap * (n as f32 - 1.0) / 2.0;
    for k in 0..n {
        let c = Pos2::new(x0 + gap * k as f32, center.y);
        let pts = vec![c + V2::new(0.0, -size * 0.55), c + V2::new(size * 0.42, 0.0), c + V2::new(0.0, size * 0.55), c + V2::new(-size * 0.42, 0.0)];
        if k <= tier {
            p.add(Shape::convex_polygon(pts, tier_rim(tier), Stroke::new(0.8, alpha(Color32::BLACK, 0.7))));
        } else {
            p.add(Shape::closed_line(pts, Stroke::new(1.0, alpha(DIM, 0.55))));
        }
    }
}

/// Quality pips plus "Faceted · 3 of 5" as a row in a layout.
pub(crate) fn quality_row(ui: &mut egui::Ui, g: &Game, tier: usize) {
    let max = g.bal.max_tier();
    ui.horizontal(|ui| {
        let w = 9.0 * 1.15 * (max + 1) as f32;
        let (r, _) = ui.allocate_exact_size(V2::new(w, 14.0), Sense::hover());
        quality_pips(ui.painter(), r.center(), tier, max, 9.0);
        let name = g.bal.tier_names.get(tier).cloned().unwrap_or_default();
        ui.label(RichText::new(format!("{name} · quality {} of {}", tier + 1, max + 1)).size(13.0).color(tier_rim(tier)));
    });
}

pub(crate) fn tower_icon(ui: &mut egui::Ui, g: &Game, t: &Tower, size: f32) {
    let (rect, _) = ui.allocate_exact_size(V2::splat(size), Sense::hover());
    if let Kind::Special(sp) = t.kind {
        special_icon(ui.painter(), rect, &g.bal.specials[sp].name, c32(g.color(t.kind)));
    } else {
        gem_icon(ui.painter(), rect.center(), size / 2.0, g, t.kind, t.rank);
    }
}

/// A special tower's own small picture on a gold ring, or a crystal if it has no model.
fn special_icon(p: &egui::Painter, rect: Rect, name: &str, col: Color32) {
    let (c, r) = (rect.center(), rect.width() / 2.0);
    let Some(tex) = pictured(p.ctx(), name, { let name = name.to_string(); move |size| crate::towers::picture(&name, size) }) else {
        return plain_icon(p, c, r, col, GOLD);
    };
    p.circle_filled(c, r * 0.95, lerp32(col, Color32::BLACK, 0.66));
    p.circle_stroke(c, r * 0.92, Stroke::new(r * 0.10, GOLD));
    p.image(tex.id(), Rect::from_center_size(c, V2::splat(r * 1.62)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// A panel button with a hover explanation (shown even when it's disabled).
fn button_tip(ui: &mut egui::Ui, label: &str, enabled: bool, tint: Color32, clicked: &mut bool, tip: &str) -> bool {
    let stroke = Stroke::new(1.2, alpha(tint, if enabled { 0.85 } else { 0.25 }));
    let mut resp = glyph::button(ui, label, 15.0, V2::new(ui.available_width(), 30.0), enabled, Some(stroke), None, None);
    if !tip.is_empty() {
        resp = resp.on_hover_text(tip).on_disabled_hover_text(tip);
    }
    let r = resp.nav_clicked();
    if r {
        *clicked = true;
    }
    r
}

pub(crate) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).family(heading()).size(17.0).color(GOLD));
    let (r, _) = ui.allocate_exact_size(V2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, alpha(GOLD, 0.3)));
    ui.add_space(2.0);
}

pub(crate) fn small(ui: &mut egui::Ui, text: impl Into<String>, col: Color32) {
    ui.label(RichText::new(text).size(13.5).color(col));
}

pub(crate) fn effects_text(s: &Stats) -> String {
    let mut v: Vec<String> = Vec::new();
    if s.splash > 0.0 {
        v.push(format!("Splash {:.1}", s.splash));
    }
    if s.slow > 0.0 {
        v.push(format!("Slow {:.0}%", s.slow * 100.0));
    }
    if s.poison > 0.0 {
        v.push(format!("Poison {:.0}/s", s.poison));
    }
    if s.chain > 0 {
        v.push(format!("Chains to {} more", s.chain));
    }
    if s.crit > 0.0 {
        v.push(format!("Crit {:.0}%", s.crit * 100.0));
    }
    if s.pierce {
        v.push("Ignores armor".into());
    }
    if s.shred > 0.0 {
        v.push(format!("Shreds {:.0} armor", s.shred));
    }
    if s.aura > 0.0 {
        v.push(format!("Aura: +{:.0}% damage to nearby towers", s.aura * 100.0));
    }
    if s.air_mult != 1.0 {
        v.push(format!("×{:.1} vs flyers", s.air_mult));
    }
    if s.ground_only {
        v.push("Can't hit flyers".into());
    }
    if s.burn > 0.0 {
        v.push(format!("Burning ground {:.0}/s", s.burn));
    }
    if s.bounty > 0.0 {
        v.push(format!("+{:.0} gold per kill", s.bounty.round()));
    }
    if s.detect {
        v.push("Reveals invisible".into());
    }
    if s.road > 0.0 {
        v.push(format!("+{:.0}% damage per road cell in range", s.road * 100.0));
    }
    if s.growth > 0.0 {
        v.push(format!("+{:.0}% damage per kill (up to +{:.0}%)", s.growth * 100.0, facet_core::game::GROWTH_CAP * 100.0));
    }
    v.join("  ·  ")
}

/// 1234 → "1234", 45600 → "45.6k", 2300000 → "2.3M".
fn short_num(x: f32) -> String {
    if x >= 1e6 {
        format!("{:.1}M", x / 1e6)
    } else if x >= 1e4 {
        format!("{:.1}k", x / 1e3)
    } else {
        format!("{x:.0}")
    }
}

fn wave_label(g: &Game) -> String {
    if let Some(p) = g.puzzle { return format!("Puzzle · W{}", p.wave); }
    if g.phase == Phase::Victory {
        format!("Wave {}/{}", g.wave, g.wave_count())
    } else if g.endless || g.wave >= g.wave_count() {
        format!("Wave {}", g.wave + 1)
    } else {
        format!("Wave {}/{}", g.wave + 1, g.wave_count())
    }
}

/// Theme ground color for minimaps.
fn map_ground(theme: &str) -> Color32 {
    match theme {
        "autumn" => Color32::from_rgb(110, 80, 40),
        "ash" => Color32::from_rgb(52, 46, 46),
        "marsh" => Color32::from_rgb(55, 78, 50),
        "snow" => Color32::from_rgb(205, 212, 225),
        _ => Color32::from_rgb(70, 100, 45),
    }
}

pub(crate) fn minimap(p: &egui::Painter, m: &MapDef, route: &[Cell], r: Rect, time: f32, dim: bool) {
    let cs = (r.width() / m.w as f32).min(r.height() / m.h as f32);
    let size = V2::new(cs * m.w as f32, cs * m.h as f32);
    let o = r.center() - size / 2.0;
    p.rect_filled(Rect::from_min_size(o, size), CornerRadius::same(3), map_ground(&m.theme));
    let water = m.wall_style == "water";
    for w in &m.walls {
        let wr = Rect::from_min_size(o + V2::new(w[0] as f32, w[1] as f32) * cs, V2::new(w[2] as f32, w[3] as f32) * cs);
        p.rect_filled(wr, CornerRadius::same(if water { 4 } else { 1 }), if water { Color32::from_rgb(40, 85, 105) } else { Color32::from_rgb(120, 112, 104) });
    }
    let pts: Vec<Pos2> = route.iter().map(|c| o + V2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * cs).collect();
    p.add(Shape::line(pts, Stroke::new((cs * 0.7).max(1.5), Color32::from_rgb(160, 128, 84))));
    let n = m.waypoints.len();
    for (j, wp) in m.waypoints.iter().enumerate() {
        let c = o + V2::new(wp.0 as f32 + 0.5, wp.1 as f32 + 0.5) * cs;
        let col = if j == 0 { Color32::from_rgb(170, 110, 255) } else if j == n - 1 { BAD } else { GOLD };
        let pulse = 0.8 + 0.2 * (time * 2.0 + j as f32).sin();
        p.circle_filled(c, (cs * 1.1).max(2.5) * pulse, col);
    }
    if dim {
        p.rect_filled(Rect::from_min_size(o, size), CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 0, 0, 110));
    }
}

// ---------------------------------------------------------------------------------------------
// The interface system

/// What the interface asks main to do.
#[derive(Default)]
pub struct UiOut {
    /// Start a run with the New Run page's choices.
    pub start: bool,
    pub daily: bool,
    pub editor: bool,
    pub select_map: Option<usize>,
    pub resume: bool,
    pub quit: bool,
}

#[allow(clippy::too_many_arguments)]
/// Settings page with the save's music/sound switches; saves when closed.
fn settings_page(ctx: &egui::Context, area: Rect, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) -> bool {
    let debug = sim.debug;
    let save = &mut sim.save;
    let (mut music, mut sfx) = (save.music, save.sfx);
    let close = menus::settings(ctx, area, &mut save.settings, &mut music, &mut sfx, clicked);
    save.music = music;
    save.sfx = sfx;
    if close {
        if save.settings.classic_music && !debug {
            let new = facet_core::trophy::grant(save, &["nostalgia"], &crate::today());
            st.toasts.extend(new.into_iter().map(|a| (a, None)));
        }
        save.store();
    }
    close
}

/// Records an unfinished run (so quitting still counts), then restarts / quits / goes endless.
pub fn handle_request(sim: &mut Sim, st: &mut UiState, r: Request) {
    // Leaving a run saves it to continue later; restarting ends it (counted as unfinished).
    let saves = crate::run::enabled(sim.debug) && sim.test_map.is_none() && crate::run::resumable(&sim.game);
    let leaving = matches!(r, Request::Quit | Request::Exit);
    if leaving && saves {
        sim.save_run(st.run_won);
    } else if !sim.game.exhibition() && matches!(r, Request::Restart | Request::Quit | Request::Exit) {
        let key = sim.run_key();
        let Sim { game: g, save, .. } = sim;
        if !sim.debug && sim.test_map.is_none() && !st.run_ended && !st.run_won && (g.waves_cleared() > 0 || g.phase == Phase::Wave) {
            save.record_end(&key, g.waves_cleared(), false);
        }
        if r == Request::Restart && sim.test_map.is_none() {
            sim.forget_saved_run();
        }
    }
    match r {
        Request::Exit => {
            // Already saved above; just quit.
            sim.screen = Screen::Title;
            sim.quit = true;
        }
        Request::Endless => {
            if !sim.rivals.is_empty() && !st.race_checked {
                return;
            }
            sim.game.continue_endless();
            st.page = None;
        }
        Request::Restart | Request::Replay if sim.game.expedition.is_some() => {
            sim.to_title();
            st.reset_run();
            crate::expedition::open(st);
        }
        Request::Restart | Request::Replay => {
            sim.restart(r == Request::Replay);
            st.reset_run();
        }
        Request::Quit => {
            let arcade = sim.game.exhibition();
            sim.to_title();
            st.reset_run();
            st.arcade.open = arcade;
        }
    }
}

pub fn interface(
    mut contexts: EguiContexts,
    mut sim: ResMut<Sim>,
    mut st: ResMut<UiState>,
    mut audio: ResMut<Audio>,
    mut pad: ResMut<Pad>,
    time: Res<Time>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !st.fonts_set {
        install_fonts(ctx);
        st.fonts_set = true;
        // New fonts take effect next frame.
        return Ok(());
    }
    // Debug: FACET3D_NOUI=1 hides the interface (clean scene shots, e.g. store artwork).
    if crate::no_ui() {
        return Ok(());
    }
    let zoom = zoom(&sim, &st);
    if (ctx.zoom_factor() - zoom).abs() > 0.001 {
        ctx.set_zoom_factor(zoom);
    }
    nav::begin(ctx, std::mem::take(&mut pad.nav), pad::active() && sim.screen != Screen::Editor);
    let dismiss_tip = std::mem::take(&mut pad.dismiss_tip);
    let t = time.elapsed_secs();
    let mut clicked = false;
    let screen = ctx.content_rect();
    match sim.screen {
        Screen::Title => {
            if t < 3.0 && std::env::var("FACET3D_EXPEDITION").as_deref() == Ok("intro") {
                st.journey = Some(facet_core::game::expedition::Expedition::new(9427));
            }
            if t < 3.0 && let Some(tab) = std::env::var("FACET3D_ARCADE").ok().and_then(|s| s.parse::<usize>().ok()) {
                st.arcade.open = true;
                st.arcade.tab = tab.min(3);
            }
            let out = title(ctx, &mut sim, &mut st, &mut audio, screen, t, &mut clicked);
            if let Some(m) = out.select_map {
                sim.select_map(m);
            }
            if out.start && st.page.is_none() {
                sim.save.store();
                sim.start_new(st.seed);
                st.reset_run();
            } else if out.daily && st.page.is_none() {
                sim.start_daily();
                st.reset_run();
            } else if out.editor && st.page.is_none() {
                sim.open_editor();
            } else if out.quit && st.page.is_none() {
                sim.quit = true;
            }
            // Debug: FACET3D_RESUME=1 continues the saved run straight away.
            let mut resume = (out.resume || (sim.resume_prompt && std::env::var_os("FACET3D_RESUME").is_some())) && st.page.is_none();
            // At startup, ask about a run left unfinished.
            if sim.resume_prompt && st.page.is_none() {
                match sim.saved.clone() {
                    Some(s) => match menus::resume_prompt(ctx, screen, &s, &mut clicked) {
                        Some(menus::ResumeChoice::Continue) => resume = true,
                        Some(menus::ResumeChoice::NewRun) => {
                            sim.discard_saved_run();
                            sim.resume_prompt = false;
                        }
                        Some(menus::ResumeChoice::Later) => sim.resume_prompt = false,
                        None => {}
                    },
                    None => sim.resume_prompt = false,
                }
            }
            if resume && let Err(e) = sim.resume_saved(&mut st) {
                sim.data_err = Some(format!("Couldn't continue the saved run: {e}"));
                sim.forget_saved_run();
                sim.resume_prompt = false;
            }
            // Debug: FACET3D_NEWRUN=1 opens the New Run page.
            if !st.new_run && t < 3.0 && std::env::var_os("FACET3D_SEEDMENU").is_some() {
                st.new_run = true;
                st.seed_open = true;
            }
            if !st.new_run && !st.start_run && t < 3.0 && std::env::var_os("FACET3D_NEWRUN").is_some() {
                st.new_run = true;
            }
            // Debug: FACET3D_SETTINGS=1 opens the Settings page.
            if st.page.is_none() && !st.start_run && t < 3.0 && std::env::var_os("FACET3D_SETTINGS").is_some() {
                st.page = Some(Page::Settings);
            }
            // Debug: FACET3D_TROPHIES=1 opens the Trophies page.
            if st.page.is_none() && !st.start_run && t < 3.0 && std::env::var_os("FACET3D_TROPHIES").is_some() {
                st.page = Some(Page::Trophies);
            }
            match st.page {
                Some(Page::Settings) => {
                    if settings_page(ctx, screen, &mut sim, &mut st, &mut clicked) {
                        st.page = None;
                    }
                }
                Some(Page::Trophies) => {
                    if menus::trophies(ctx, screen, &sim.save, &sim.bal, &sim.maps, &mut clicked) {
                        st.page = None;
                    }
                }
                Some(Page::Help) => {
                    if menus::help(ctx, screen, &mut clicked) {
                        st.page = None;
                    }
                }
                _ => {}
            }
        }
        Screen::Editor => {}
        Screen::Playing if sim.game.in_camp() => {
            crate::expedition::show(ctx, &mut sim, &mut st, &mut clicked);
        }
        Screen::Playing => {
            let menu = st.forge_menu.map(|(i, _)| i);
            st.forecast.update(&sim.game, menu);
            let view = Rect::from_min_max(screen.min, Pos2::new(screen.max.x - panel_w(&sim.save.settings), screen.max.y));
            panel(ctx, &mut sim, &mut st, screen, dismiss_tip, &mut clicked);
            hud(ctx, &sim, &mut st, view, &mut clicked);
            if !handheld(&sim.save.settings) {
                crate::rivals::notes(ctx, &mut st.race, view, t);
                crate::rivals::wave_strip(ctx, &mut st.race, &sim, view, t);
            }
            let ended = matches!(sim.game.phase, Phase::GameOver | Phase::Victory);
            let watching = sim.watch.is_some();
            if watching {
                watch_frame(ctx, &sim, &mut st, view, t, &mut clicked);
            }
            if !ended && !watching && sim.game.playback.is_none() && st.page.is_none() && !st.book {
                let hh = handheld(&sim.save.settings);
                tray(ctx, &mut sim.game, &mut st, view, t, hh, &mut clicked);
                power_bar(ctx, &mut sim.game, view, &mut clicked);
            } else {
                st.tray_hover = None;
                st.tray_top = None;
            }
            if st.book {
                // Handheld: the whole screen (the board view beside the panel is narrow there).
                let area = if handheld(&sim.save.settings) { screen } else { view };
                book(ctx, &mut sim.game, area, t, &mut st.book, &mut clicked);
            }
            let (bars, floats) = (sim.save.settings.health_bars, sim.save.settings.floating_text);
            if let (Ok((cam, ct)), Some(g)) = (cams.single(), sim.shown()) {
                overlay(ctx, g, &st, view, t, cam, ct, &|x, z| sim.scene.ground(x, z), bars, floats, sim.watch.is_none(), handheld(&sim.save.settings));
            }
            let ended = matches!(sim.game.phase, Phase::GameOver | Phase::Victory);
            let mut req = None;
            if st.page.is_none() && st.confirm_rock.is_none() && st.forge_menu.is_none() && !st.powers_menu && !st.book {
                if let Some(c) = st.hover
                    && (!st.pointer_over_ui || pad::active())
                {
                    // Next to the mouse, or next to the controller cursor's cell.
                    let at = if pad::active() {
                        cams.single().ok().and_then(|(cam, ct)| {
                            let p = bevy::math::Vec3::new(c.0 as f32 + 0.5, sim.scene.ground(c.0 as f32 + 0.5, c.1 as f32 + 0.5), c.1 as f32 + 0.5);
                            cam.world_to_viewport(ct, p).ok().map(|v| Pos2::new(v.x, v.y) / zoom)
                        })
                    } else {
                        ctx.pointer_hover_pos()
                    };
                    if let (Some(at), Some(g)) = (at, sim.shown()) {
                        // The path with a gem on this cell (your own board, while placing).
                        let preview = match &st.preview {
                            Some((pc, rev, r)) if *pc == c && *rev == g.rev && g.phase == Phase::Build && sim.watch.is_none() => Some(r.as_deref()),
                            _ => None,
                        };
                        menus::board_tooltip(ctx, g, c, at, view, preview);
                    }
                }
                // (While watching a rival play on, the results wait behind the "back" button.)
                if ended && !watching {
                    let standings = if sim.rivals.is_empty() || (sim.game.endless && sim.game.contest != Contest::LastStanding) { Vec::new() } else { race::standings("You", &sim.game, &sim.rivals) };
                    let mut watch = None;
                    let race_best = (sim.game.contest == Contest::Race && !sim.rivals.is_empty())
                        .then(|| sim.save.record(&sim.run_key()).best_race)
                        .flatten()
                        .map(|b| (b.time, st.new_best_race));
                    let share = sim.game.expedition.is_none() && !sim.game.exhibition() && sim.test_map.is_none() && sim.daily.is_none() && sim.maps.get(sim.map).is_some_and(|m| m.name == sim.game.map.name);
                    let code = share.then(|| crate::challenge::code(&sim.game, &sim.rivals)).flatten();
                    let best = if sim.game.expedition.is_some() {
                        let record = sim.save.record(&sim.run_key());
                        if sim.game.journal().is_some() {
                            record.expedition_points.map(|p| format!("Best · {p} pts"))
                        } else { record.best_win_lives.map(|l| format!("Best Expedition clear · {l} lives")) }
                    } else if let Some(p) = sim.game.puzzle {
                        sim.save.puzzles.get(&p.code()).map(|left| format!("Best · {left} gold remaining"))
                    } else if share {
                        sim.best.get(&sim.best_key()).and_then(|r| r.splits.last())
                            .map(|s| format!("Best · {}", crate::arcade::score(s, sim.game.contest == Contest::Race)))
                    } else { None };
                    req = menus::summary(ctx, view, &sim.game, &standings, share, code.as_deref(), best.as_deref(), st.new_best, race_best, t, &mut watch, &mut st.report_tab, &mut clicked);
                    if let Some(name) = watch {
                        st.watch_req = Some(sim.rivals.iter().position(|r| r.name == name));
                    }
                }
                if let Some(w) = st.watch_req.take() {
                    sim.watch = w.filter(|&k| k < sim.rivals.len());
                }
            }
            // However the menu closed (a pick, B, Esc), it picks its starting highlight afresh.
            if st.forge_menu.is_none() {
                ctx.data_mut(|d| d.remove::<usize>(egui::Id::new("forge_menu_focus")));
            }
            // Debug: FACET3D_XMENU=1 opens the controller's X menu on the first placed tower.
            if st.forge_menu.is_none() && t > 2.0 && t < 2.5 && std::env::var_os("FACET3D_XMENU").is_some() {
                let g = &sim.game;
                if let Some(i) = g.selected.or_else(|| (0..g.grid.len()).find(|&i| g.tower(i).is_some_and(|tw| !tw.fresh))) {
                    st.forge_menu = Some((i, ForgeMenu::All));
                }
            }
            if st.powers_menu {
                if sim.game.phase != Phase::Wave {
                    st.powers_menu = false;
                } else if let Some(pick) = menus::powers_menu(ctx, view, &sim.game, &mut clicked) {
                    if let Some(p) = pick {
                        sim.game.use_power(p);
                    }
                    st.powers_menu = false;
                }
            }
            if let Some((at, menu)) = st.forge_menu {
                let g = &mut sim.game;
                let opts = menu.options(g, at);
                if opts.is_empty() {
                    st.forge_menu = None;
                } else if let Some(pick) = menus::forge_menu(ctx, view, g, at, &opts, &st.forecast, &mut clicked) {
                    if let Some(o) = pick {
                        apply_forge_option(g, at, o);
                    }
                    st.forge_menu = None;
                }
            }
            if let Some(rock) = st.confirm_rock {
                let g = &mut sim.game;
                if !g.is_rock(rock) {
                    st.confirm_rock = None;
                } else {
                    let can = g.can_remove_rock(rock);
                    match menus::confirm_rock(ctx, view, g.rock_cost(), can, &mut clicked) {
                        Some(true) => {
                            g.remove_rock(rock);
                            st.confirm_rock = None;
                        }
                        Some(false) => st.confirm_rock = None,
                        None => {}
                    }
                }
            }
            match st.page {
                Some(Page::Pause) => {
                    if let Some(r) = menus::pause(ctx, view, &mut st.page, sim.game.expedition.is_some(), crate::run::enabled(sim.debug) && sim.test_map.is_none() && !sim.game.exhibition(), &mut clicked) {
                        req = Some(r);
                    }
                }
                Some(Page::Settings) => {
                    if settings_page(ctx, view, &mut sim, &mut st, &mut clicked) {
                        st.page = Some(Page::Pause);
                    }
                }
                Some(Page::Help) => {
                    if menus::help(ctx, view, &mut clicked) {
                        st.page = Some(Page::Pause);
                    }
                }
                // Only opened from the title screen.
                Some(Page::Trophies) => st.page = Some(Page::Pause),
                None => {}
            }
            if let Some(r) = req {
                handle_request(&mut sim, &mut st, r);
            }
        }
    }
    // Debug: FACET3D_TOAST=id,id,... shows those achievement notices (nothing is unlocked).
    if !st.toast_env_read {
        st.toast_env_read = true;
        if let Ok(v) = std::env::var("FACET3D_TOAST") {
            st.toasts.extend(v.split(',').filter_map(|id| facet_core::trophy::find(id.trim())).map(|a| (a, None)));
        }
    }
    if sim.screen != Screen::Editor {
        let area = if sim.screen == Screen::Playing { Rect::from_min_max(screen.min, Pos2::new(screen.max.x - panel_w(&sim.save.settings), screen.max.y)) } else { screen };
        toasts(ctx, &mut st, &mut audio, area, t);
    }
    if sim.screen == Screen::Editor {
        let dt = time.delta_secs();
        if let Some(mut ed) = sim.editor.take() {
            let (out, new_maps) = crate::editor::show(ctx, &mut ed, &sim.maps, dt, &mut clicked);
            sim.editor = Some(ed);
            if let Some(m) = new_maps {
                sim.maps = m;
                sim.map = sim.map.min(sim.maps.len() - 1);
            }
            match out {
                Some(crate::editor::EditorOut::Exit) => {
                    sim.editor = None;
                    sim.to_title();
                }
                Some(crate::editor::EditorOut::Playtest(m)) => {
                    sim.start_test(m);
                    st.reset_run();
                }
                None => {}
            }
        }
    }
    if clicked {
        audio.click();
    }
    st.pointer_over_ui = ctx.is_pointer_over_egui();
    st.typing = ctx.egui_wants_keyboard_input();
    Ok(())
}

fn seed_dialog(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, clicked: &mut bool) {
    nav::group(ctx, Group::Modal);
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "seed_bg".into()))
        .rect_filled(ctx.content_rect(), CornerRadius::ZERO, Color32::from_black_alpha(135));
    egui::Area::new("seed_entry".into()).anchor(Align2::CENTER_CENTER, V2::ZERO).show(ctx, |ui| {
        egui::Frame::new().inner_margin(Margin::same(24)).fill(Color32::from_rgb(17, 15, 12))
            .stroke(Stroke::new(1.5, GOLD)).corner_radius(CornerRadius::same(6)).show(ui, |ui| {
            ui.set_width(488.0);
            ui.label(RichText::new("Seed or challenge").family(heading()).size(26.0).color(GOLD));
            small(ui, "A number keeps your settings. An F1 code also sets the map, rules and rivals.", TEXT);
            ui.add_space(10.0);
            let edit = ui.add(egui::TextEdit::singleline(&mut st.seed_input).hint_text("Type or paste a seed or F1 code").char_limit(65).desired_width(488.0));
            if !pad::active() && !edit.has_focus() {
                edit.request_focus();
            }
            if edit.changed() { st.seed_error = None; }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            for row in [["1","2","3","F1-"],["4","5","6","-"],["7","8","9","Erase"],["Clear","0","Random","Back"]] {
                ui.horizontal(|ui| {
                    for key in row {
                        if ui.add_sized([115.0, 34.0], egui::Button::new(key)).nav_clicked() {
                            *clicked = true;
                            st.seed_error = None;
                            match key {
                                "Clear" => st.seed_input.clear(),
                                "Random" => { st.seed = None; st.seed_open = false; }
                                "Back" => st.seed_open = false,
                                "Erase" => { st.seed_input.pop(); }
                                _ if st.seed_input.len() + key.len() <= 64 => st.seed_input.push_str(key),
                                _ => {}
                            }
                        }
                    }
                });
            }
            ui.add_space(8.0);
            if let Some(error) = st.seed_error { small(ui, error, BAD); }
            let apply = egui::Button::new(RichText::new("Apply to New Run").color(Color32::BLACK).size(17.0)).fill(GOLD);
            if ui.add_sized([488.0, 40.0], apply).nav_clicked() || enter {
                *clicked = true;
                match crate::challenge::parse(&st.seed_input, &sim.bal, &sim.maps) {
                    Err(error) => st.seed_error = Some(error),
                    Ok((seed, rules)) => {
                        if let Some(rules) = rules {
                            sim.select_map(rules.map);
                            let s = &mut sim.save.settings;
                            s.run_diff = rules.diff;
                            s.run_length = rules.length;
                            s.run_mutators = rules.mutators;
                            s.run_draft = rules.draft;
                            s.run_contest = rules.contest;
                            s.run_rivals = rules.lineup.iter().map(|k| k.name().into()).collect();
                        }
                        st.seed = Some(seed);
                        st.seed_open = false;
                    }
                }
            }
        });
    });
}

fn title(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, audio: &mut Audio, screen: Rect, t: f32, clicked: &mut bool) -> UiOut {
    let mut out = UiOut::default();
    if st.journey.is_some() {
        crate::expedition::show(ctx, sim, st, clicked);
        return out;
    }
    if st.arcade.open {
        crate::arcade::show(ctx, sim, st, clicked);
        return out;
    }
    if st.seed_open {
        seed_dialog(ctx, sim, st, clicked);
        return out;
    }
    if st.title_routes.len() != sim.maps.len() {
        st.title_routes = sim.maps.iter().map(|m| full_route(m.w, m.h, &m.waypoints, &|x, y| m.is_wall(x, y)).unwrap_or_default()).collect();
    }
    nav::group(ctx, Group::Title);
    let cx = screen.center().x;
    let bg = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "title_bg".into()));
    // Darken the scene a little so text reads.
    bg.rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, if st.new_run { 110 } else { 70 }));

    egui::Area::new("title".into()).fixed_pos(screen.min).show(ctx, |ui| {
        ui.set_width(screen.width());
        ui.set_height(screen.height());
        let p = ui.painter().clone();
        // Short screens (handhelds, large interface sizes) get a tighter layout.
        let compact = screen.height() < if st.new_run { 830.0 } else { 760.0 };
        if st.new_run {
            new_run_page(ui, &p, sim, st, screen, compact, t, &mut out, clicked);
        } else {
            main_menu(ui, &p, sim, st, screen, compact, &mut out, clicked);
        }

        // Bottom line: controls, data errors, version.
        let onoff = |b: bool| if b { "on" } else { "off" };
        let hint = if pad::active() {
            if st.new_run {
                "{p:LS} Move / change     {p:A} Choose     {p:LB} {p:RB} Map     {p:Start} Start     {p:B} Back".to_string()
            } else {
                "{p:LS} Move     {p:A} Choose".to_string()
            }
        } else if st.new_run {
            "Click a choice to set it     {k:←} {k:→} Map     {k:Enter} Start     {k:Esc} Back".to_string()
        } else {
            format!("{{k:M}} Music: {}        {{k:N}} Sound: {}", onoff(audio.music_on), onoff(audio.sfx_on))
        };
        if st.new_run {
            let h = if compact { 36.0 } else { 48.0 };
            p.rect_filled(Rect::from_min_size(Pos2::new(screen.min.x, screen.max.y - h),
                V2::new(screen.width(), h)), 0, Color32::from_black_alpha(175));
        }
        glyph::line(&p, Pos2::new(cx, screen.max.y - if compact { 18.0 } else { 30.0 }), Align2::CENTER_CENTER, &hint, FontId::proportional(14.0), DIM);
        if let Some(e) = &sim.data_err {
            p.text(Pos2::new(cx, screen.max.y - 48.0), Align2::CENTER_CENTER, e, FontId::proportional(14.0), BAD);
        }
        p.text(Pos2::new(screen.min.x + 14.0, screen.max.y - 14.0), Align2::LEFT_BOTTOM, concat!("v", env!("CARGO_PKG_VERSION")), FontId::proportional(13.0), DIM);
    });

    if st.page.is_some() || st.seed_open || st.arcade.open || st.journey.is_some() {
        return out;
    }
    nav::group(ctx, Group::Title);
    menus::update_banner(ctx, screen, clicked);
    if st.new_run {
        if std::mem::take(&mut st.start_run) {
            out.start = true;
        }
        ctx.input(|i| {
            let n = sim.maps.len();
            if i.key_pressed(egui::Key::ArrowLeft) {
                out.select_map = Some((sim.map + n - 1) % n);
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                out.select_map = Some((sim.map + 1) % n);
            }
            if i.key_pressed(egui::Key::Enter) && !pad::active() {
                out.start = true;
            }
        });
    }
    out
}

/// One main-menu entry: a heading-font label with an optional line under it.
fn menu_item(ui: &mut egui::Ui, p: &egui::Painter, r: Rect, label: &str, sub: Option<&str>, tint: Color32, key: &str) -> egui::Response {
    let resp = ui.interact(r, ui.id().with(("menu", key)), Sense::click());
    let hot = resp.hovered() || nav::focused(&resp);
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgba_unmultiplied(44, 38, 30, 240) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 225) });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(if hot { 2.0 } else { 1.0 }, alpha(tint, if hot { 0.9 } else { 0.35 })), StrokeKind::Inside);
    match sub {
        Some(s) => {
            p.text(Pos2::new(r.center().x, r.min.y + 17.0), Align2::CENTER_CENTER, label, FontId::new(20.0, heading()), tint);
            p.text(Pos2::new(r.center().x, r.max.y - 13.0), Align2::CENTER_CENTER, s, FontId::proportional(13.0), DIM);
        }
        None => {
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::new(19.0, heading()), tint);
        }
    }
    resp
}

/// The title's main menu: one column of choices over the demo game.
#[allow(clippy::too_many_arguments)]
fn main_menu(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, out: &mut UiOut, clicked: &mut bool) {
    let cx = screen.center().x;
    let pick = |normal: f32, small: f32| if compact { small } else { normal };
    let ty = screen.min.y + screen.height() * pick(0.14, 0.09);
    let big = pick(96.0, 66.0);
    p.text(Pos2::new(cx + 3.0, ty + 4.0), Align2::CENTER_CENTER, "FACET", FontId::new(big, heading()), alpha(Color32::BLACK, 0.6));
    p.text(Pos2::new(cx, ty), Align2::CENTER_CENTER, "FACET", FontId::new(big, heading()), GOLD);
    p.text(Pos2::new(cx, ty + pick(66.0, 46.0)), Align2::CENTER_CENTER, "a gem maze defense", FontId::new(pick(20.0, 17.0), heading()), TEXT);

    let daily = crate::Daily::today(&sim.maps, sim.bal.difficulties.len());
    let drec = sim.save.record(&daily.key());
    let daily_sub = {
        let best = if drec.runs == 0 {
            String::new()
        } else if let Some(l) = drec.best_win_lives {
            format!("  ·  won, {l} lives left")
        } else {
            format!("  ·  best: wave {}", drec.best_cleared + 1)
        };
        let muts: Vec<&str> = daily.mutators.iter().map(|m| m.name()).collect();
        format!("{} · {} · {}{best}", sim.maps[daily.map].name, sim.bal.difficulties[daily.diff].name, muts.join(" + "))
    };
    // (label, subtitle, tint, action)
    let mut items: Vec<(&str, Option<String>, Color32, u8)> = Vec::new();
    if let Some(s) = &sim.saved {
        items.push(("Continue Run", Some(format!("{} · {}", s.title, s.detail)), GOLD, 0));
    }
    items.push(("New Run", Some("Choose a map, difficulty and length".into()), GOLD, 1));
    items.push(("Expedition", None, RECIPE, 9));
    items.push(("Daily Challenge", Some(daily_sub), INFO, 2));
    items.push(("Puzzles & Replays", None, GOOD, 8));
    let have = facet_core::trophy::ALL.iter().filter(|a| sim.save.trophies.unlocked.contains_key(a.id)).count();
    items.push(("Trophies", Some(format!("Medals and achievements · {have} of {} unlocked", facet_core::trophy::ALL.len())), GOLD, 7));
    items.push(("Map Editor", None, TEXT, 3));
    items.push(("Settings", None, TEXT, 4));
    items.push(("How to Play", None, TEXT, 5));
    items.push(("Quit", None, TEXT, 6));

    let w = 380.0f32.min(screen.width() - 40.0);
    let (tall, short, gap) = (pick(54.0, 48.0), pick(40.0, 34.0), pick(10.0, 7.0));
    let mut y = ty + pick(110.0, 72.0);
    let need: f32 = items.iter().map(|item| if item.1.is_some() { tall + gap } else { short + gap }).sum();
    let scale = ((screen.max.y - y - 40.0) / need).min(1.0);
    let (tall, short, gap) = (tall * scale, short * scale, gap * scale);
    let mut first = None;
    for (label, sub, tint, what) in items {
        let h = if sub.is_some() { tall } else { short };
        let r = Rect::from_min_size(Pos2::new(cx - w / 2.0, y), V2::new(w, h));
        let resp = menu_item(ui, p, r, label, sub.as_deref(), tint, label);
        first.get_or_insert(resp.id);
        let resp = if what == 2 { resp.on_hover_text("Today's map, difficulty and mutators, with the same gem rolls for every player.") } else { resp };
        if resp.nav_clicked() {
            match what {
                0 => out.resume = true,
                1 => {
                    st.new_run = true;
                    nav::focus(ui.ctx(), ui.id().with("start_run"));
                }
                2 => out.daily = true,
                3 => out.editor = true,
                4 => st.page = Some(Page::Settings),
                5 => st.page = Some(Page::Help),
                7 => st.page = Some(Page::Trophies),
                8 => st.arcade.open = true,
                9 => crate::expedition::open(st),
                _ => out.quit = true,
            }
            *clicked = true;
        }
        y += h + gap;
    }
}

/// A row on the New Run page: a label, then ‹ value › that left/right (or the arrows) change.
/// Returns -1 / +1 when changed.
#[allow(clippy::too_many_arguments)]
/// Steps `i` by `step` through `n` choices, wrapping at both ends.
fn wrap_step(i: usize, step: i32, n: usize) -> usize {
    (i as i32 + step).rem_euclid(n.max(1) as i32) as usize
}

/// The New Run page's "what you will start" line: map, difficulty, length (None = endless),
/// who you play against and the mutators.
fn run_summary(map: &str, diff: &str, length: Option<u32>, contest: &str, rivals: usize, mutators: &[&str]) -> String {
    let len = match length {
        None => "Endless".to_string(),
        Some(facet_core::data::BLITZ) => "Blitz · 10 waves".to_string(),
        Some(l) => format!("{l} waves"),
    };
    let vs = match rivals {
        0 => "Solo".to_string(),
        1 => format!("{contest} vs 1 rival"),
        n => format!("{contest} vs {n} rivals"),
    };
    let muts = if mutators.is_empty() { "No mutators".to_string() } else { mutators.join(", ") };
    format!("{map} · {diff} · {len} · {vs} · {muts}")
}

/// A New Run option row: every choice shown as a pill, the chosen one filled. The whole row is
/// one controller stop (left/right steps through the pills, wrapping); clicking a pill picks
/// it. A row that `enabled` is false for is dimmed, and the controller skips it. Returns the
/// newly chosen index.
#[allow(clippy::too_many_arguments)]
fn choice_row(ui: &mut egui::Ui, p: &egui::Painter, r: Rect, label: &str, opts: &[(String, Color32)], sel: usize, desc: &str, key: &str, enabled: bool, clicked: &mut bool) -> Option<usize> {
    let resp = ui.interact(r, ui.id().with(("row", key)), Sense::hover());
    // Debug: FACET3D_FOCUS=diff|length|contest focuses that row once per run.
    if std::env::var("FACET3D_FOCUS").is_ok_and(|v| v == key) {
        let flag = egui::Id::new("dbg_focus_done");
        if ui.ctx().data(|d| d.get_temp::<bool>(flag)).is_none() {
            nav::focus(ui.ctx(), resp.id);
            ui.ctx().data_mut(|d| d.insert_temp(flag, true));
        }
    }
    let step = if enabled { nav::stepper(&resp) } else { 0 };
    let focus = enabled && nav::focused(&resp);
    let hot = enabled && (resp.hovered() || focus);
    let fade = |c: Color32| if enabled { c } else { alpha(c, 0.35) };
    p.rect_filled(r, CornerRadius::same(4), if hot { Color32::from_rgba_unmultiplied(40, 35, 28, 235) } else { Color32::from_rgba_unmultiplied(16, 14, 12, 225) });
    if focus {
        p.rect_filled(Rect::from_min_size(r.min, V2::new(4.0, r.height())), CornerRadius::same(2), GOLD);
    }
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, label, FontId::new(17.0, heading()), if focus { GOLD } else { fade(DIM) });
    let arrow = alpha(GOLD, if focus { 1.0 } else if hot { 0.7 } else { 0.3 });
    let mut x = r.min.x + 150.0;
    p.text(Pos2::new(x - 4.0, r.center().y), Align2::CENTER_CENTER, "‹", FontId::new(26.0, heading()), if enabled { arrow } else { Color32::TRANSPARENT });
    x += 8.0;
    let mut picked = None;
    for (i, (text, tint)) in opts.iter().enumerate() {
        let cw = ui.ctx().fonts_mut(|f| f.layout_no_wrap(text.clone(), FontId::proportional(15.0), TEXT).size().x) + 26.0;
        let cr = Rect::from_min_size(Pos2::new(x, r.center().y - 15.0), V2::new(cw, 30.0));
        let pill = ui.interact(cr, ui.id().with(("pill", key, i)), Sense::click());
        let on = i == sel;
        let fill = if on { fade(*tint) } else if enabled && pill.hovered() { Color32::from_rgba_unmultiplied(60, 52, 40, 240) } else { fade(Color32::from_rgba_unmultiplied(30, 27, 24, 230)) };
        p.rect_filled(cr, CornerRadius::same(15), fill);
        p.text(cr.center(), Align2::CENTER_CENTER, text, FontId::proportional(15.0), if on { Color32::BLACK } else { fade(TEXT) });
        if enabled && pill.clicked() && !on {
            picked = Some(i);
        }
        x += cw + 6.0;
    }
    p.text(Pos2::new(x + 6.0, r.center().y), Align2::CENTER_CENTER, "›", FontId::new(26.0, heading()), if enabled { arrow } else { Color32::TRANSPARENT });
    let dx = x + 26.0;
    let galley = ui.ctx().fonts_mut(|f| f.layout(desc.to_string(), FontId::proportional(13.5), if enabled { TEXT } else { DIM }, (r.max.x - dx - 14.0).max(120.0)));
    let gh = galley.size().y;
    p.galley(Pos2::new(dx, r.center().y - gh / 2.0), galley, TEXT);
    if step != 0 {
        picked = Some(wrap_step(sel, step, opts.len()));
    }
    if picked.is_some() {
        *clicked = true;
    }
    picked
}

/// A mutator chip: a checkbox and its name (gold when on). Returns its response and width.
fn check_chip(ui: &mut egui::Ui, p: &egui::Painter, x: f32, cy: f32, text: &str, on: bool) -> (egui::Response, f32) {
    let cw = ui.ctx().fonts_mut(|f| f.layout_no_wrap(text.into(), FontId::proportional(14.0), TEXT).size().x) + 46.0;
    let cr = Rect::from_min_size(Pos2::new(x, cy - 14.0), V2::new(cw, 28.0));
    let resp = ui.interact(cr, ui.id().with(("mutator", text)), Sense::click());
    let hot = resp.hovered() || nav::focused(&resp);
    let fill = if on { GOLD } else if hot { Color32::from_rgba_unmultiplied(60, 52, 40, 240) } else { Color32::from_rgba_unmultiplied(30, 27, 24, 230) };
    p.rect_filled(cr, CornerRadius::same(14), fill);
    let ink = if on { Color32::BLACK } else { TEXT };
    let b = Rect::from_center_size(Pos2::new(x + 17.0, cy), V2::splat(12.0));
    p.rect_stroke(b, CornerRadius::same(2), Stroke::new(1.5, ink), StrokeKind::Inside);
    if on {
        p.line_segment([b.min + V2::new(2.0, 6.0), b.min + V2::new(5.0, 9.0)], Stroke::new(2.0, ink));
        p.line_segment([b.min + V2::new(5.0, 9.0), b.min + V2::new(10.5, 2.5)], Stroke::new(2.0, ink));
    }
    p.text(Pos2::new(x + 30.0, cy), Align2::LEFT_CENTER, text, FontId::proportional(14.0), ink);
    (resp, cw)
}

/// Something to make of a tower: forge a recipe, or (a new gem while choosing) combine it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum ForgeOpt {
    Forge(usize),
    /// Combine, this many qualities up.
    Combine(usize),
    /// Refine one quality up / recut one down, for this much gold.
    Refine(u32),
    Recut(u32),
    /// Keep this new gem (ends the choosing).
    Keep,
    /// Level up a special, for this much gold.
    Upgrade(u32),
    /// Remove this rock, for this much gold.
    RemoveRock(u32),
    /// Targeting (the current setting; the menu offers all four).
    Target(facet_core::game::Target),
}

/// Everything that can be done with the tower or rock at `at`, likeliest first (the
/// controller's X menu): keep / combine / forge a new gem; forge, upgrade, refine, recut and
/// targeting for a placed tower; removal for a rock.
pub(crate) fn all_options(g: &Game, at: usize) -> Vec<ForgeOpt> {
    let mut v = Vec::new();
    if g.is_rock(at) {
        if matches!(g.phase, Phase::Build | Phase::Choose) && !g.has(facet_core::game::Mutator::Bedrock) {
            v.push(ForgeOpt::RemoveRock(g.rock_cost()));
        }
        return v;
    }
    let Some(t) = g.tower(at) else { return v };
    if t.fresh {
        if g.phase == Phase::Choose {
            v.push(ForgeOpt::Keep);
            v.extend(forge_options(g, at));
        }
        return v;
    }
    v.extend(forge_options(g, at));
    v.extend(g.special_upgrade_cost(at).map(ForgeOpt::Upgrade));
    v.extend(g.refine_cost(at).map(ForgeOpt::Refine));
    v.extend(g.recut_cost(at).map(ForgeOpt::Recut));
    v.push(ForgeOpt::Target(t.target));
    v
}

/// Whether an option can be taken now (enough gold, the right moment).
pub(crate) fn option_ok(g: &Game, at: usize, o: ForgeOpt) -> bool {
    match o {
        ForgeOpt::Refine(c) | ForgeOpt::Recut(c) | ForgeOpt::Upgrade(c) => g.gold >= c,
        ForgeOpt::RemoveRock(_) => g.can_remove_rock(at),
        ForgeOpt::Keep => g.phase == Phase::Choose,
        _ => true,
    }
}

/// Places worth a look between waves, for the controller's Y: ready recipes, useful recuts,
/// specials you can afford to level up. (cell, what's there)
pub(crate) fn attention_spots(g: &Game) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = Vec::new();
    let mut add = |i: usize, why: String| {
        if !v.iter().any(|(j, _)| *j == i) {
            v.push((i, why));
        }
    };
    for (r, ings) in g.available_recipes() {
        add(ings[0], format!("{} is ready to forge: press X", g.bal.specials[r].name));
    }
    for (r, i, _) in g.recut_paths() {
        add(i, format!("Recut this gem for {}: press X", g.bal.specials[r].name));
    }
    for i in 0..g.grid.len() {
        if g.special_upgrade_cost(i).is_some_and(|c| g.gold >= c) {
            add(i, "You can afford to level this up: press X".to_string());
        }
    }
    v
}

/// What can be made of the tower at `at` right now: every ready recipe, then combining.
pub(crate) fn forge_options(g: &Game, at: usize) -> Vec<ForgeOpt> {
    let mut v: Vec<ForgeOpt> = g.recipes_for(at).into_iter().filter(|(_, ings)| ings.is_some()).map(|(r, _)| ForgeOpt::Forge(r)).collect();
    if g.phase == Phase::Choose && g.tower(at).is_some_and(|t| t.fresh) {
        let steps = g.combine_steps(at);
        if steps > 0 {
            v.push(ForgeOpt::Combine(steps));
        }
    }
    v
}

pub(crate) fn apply_forge_option(g: &mut Game, at: usize, o: ForgeOpt) {
    match o {
        ForgeOpt::Forge(r) => g.forge(r, at),
        ForgeOpt::Combine(_) => {
            g.selected = Some(at);
            g.keep(true);
        }
        ForgeOpt::Refine(_) => g.refine(at),
        ForgeOpt::Recut(_) => g.recut(at),
        ForgeOpt::Keep => {
            g.selected = Some(at);
            g.keep(false);
        }
        ForgeOpt::Upgrade(_) => g.upgrade_special(at),
        ForgeOpt::RemoveRock(_) => g.remove_rock(at),
        ForgeOpt::Target(t) => g.set_target(at, t),
    }
}

/// A rival skill's colour (names, chips, notices).
pub(crate) fn skill_color(s: bot::Skill) -> Color32 {
    match s {
        bot::Skill::Amateur => Color32::from_rgb(130, 200, 120),
        bot::Skill::Proficient => Color32::from_rgb(110, 170, 235),
        bot::Skill::Expert => Color32::from_rgb(235, 110, 95),
        bot::Skill::Mazer => Color32::from_rgb(200, 150, 240),
    }
}

/// The New Run page: map, difficulty, length and mutators, then Start.
#[allow(clippy::too_many_arguments)]
fn new_run_page(ui: &mut egui::Ui, p: &egui::Painter, sim: &mut Sim, st: &mut UiState, screen: Rect, compact: bool, t: f32, out: &mut UiOut, clicked: &mut bool) {
    let cx = screen.center().x;
    let pick = |normal: f32, small: f32| if compact { small } else { normal };
    let short = screen.height() < 680.0;
    let ty = screen.min.y + if short { 24.0 } else { pick(52.0, 30.0) };
    p.text(Pos2::new(cx, ty), Align2::CENTER_CENTER, "New Run", FontId::new(pick(40.0, 32.0), heading()), GOLD);

    // Map cards: as many as fit, scrolling to keep the selection visible. The whole strip is
    // one controller stop; left/right changes the map.
    let count = sim.maps.len();
    let fit = (((screen.width() - 120.0) / 164.0).floor() as usize).max(3);
    let shown = count.min(fit);
    let first = sim.map.saturating_sub(shown / 2).min(count - shown);
    let n = shown as f32;
    let card_w = pick(180.0, 132.0).min((screen.width() - 120.0) / n - 14.0);
    // Leave room for both result lines, the action row and the controller legend.
    // Shorten the map previews before reducing any text or button sizes.
    let rh = if short { 46.0 } else { pick(54.0, 50.0) };
    let show_summary = screen.height() >= 600.0;
    let my = ty + if short { 26.0 } else { pick(40.0, 30.0) };
    let gap = pick(6.0, 5.0);
    let group_gap = pick(10.0, 6.0);
    let row_space = pick(40.0, 30.0) + 5.0 * rh + 2.0 * (gap + group_gap);
    let summary_space = if show_summary { pick(24.0, 21.0) } else { 0.0 };
    let info_space = pick(30.0, 22.0) + summary_space + pick(54.0, 43.0);
    let bh = pick(46.0, 40.0);
    let card_limit = screen.max.y - my - row_space - info_space - bh - pick(65.0, 50.0);
    let card_h = (card_w * 0.8 + 34.0).min(card_limit.max(68.0));
    let total = n * card_w + (n - 1.0) * 14.0;
    let strip = Rect::from_min_size(Pos2::new(cx - total / 2.0, my), V2::new(total, card_h));
    let strip_resp = ui.interact(strip, ui.id().with("map_strip"), Sense::hover());
    let step = nav::stepper(&strip_resp);
    if step != 0 {
        out.select_map = Some((sim.map as i32 + step).rem_euclid(count as i32) as usize);
        *clicked = true;
    }
    let strip_hot = nav::focused(&strip_resp);
    for (side, glyph, dir) in [(-1.0, "‹", -1), (1.0, "›", 1)] {
        if count <= 1 {
            break;
        }
        let c = Pos2::new(cx + side * (total / 2.0 + 24.0), my + card_h / 2.0);
        let r = Rect::from_center_size(c, V2::new(34.0, card_h * 0.6));
        let resp = ui.interact(r, ui.id().with(("map_arrow", dir)), Sense::click());
        let a = if resp.hovered() || strip_hot { 1.0 } else { 0.5 };
        p.text(c, Align2::CENTER_CENTER, glyph, FontId::new(44.0, heading()), alpha(GOLD, a));
        if resp.clicked() {
            out.select_map = Some((sim.map as i32 + dir).rem_euclid(count as i32) as usize);
            *clicked = true;
        }
    }
    for k in first..first + shown {
        let slot = (k - first) as f32;
        let r = Rect::from_min_size(Pos2::new(cx - total / 2.0 + slot * (card_w + 14.0), my), V2::new(card_w, card_h));
        let resp = ui.interact(r, ui.id().with(("map", k)), Sense::click());
        let sel = k == sim.map;
        p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(14, 12, 10, 225));
        let mm = Rect::from_min_size(r.min + V2::new(8.0, 8.0), V2::new(r.width() - 16.0, r.height() - 44.0));
        minimap(p, &sim.maps[k], &st.title_routes[k], mm, t, !sel && !resp.hovered());
        let border = if sel { GOLD } else if resp.hovered() { alpha(GOLD, 0.6) } else { alpha(GOLD, 0.2) };
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(if sel { 2.5 } else { 1.2 }, border), StrokeKind::Inside);
        let name = &sim.maps[k].name;
        let width = p.layout_no_wrap(name.clone(), FontId::new(16.0, heading()), TEXT).size().x;
        let size = (16.0 * (card_w - 12.0) / width.max(1.0)).clamp(12.0, 16.0);
        p.with_clip_rect(r.shrink(3.0)).text(Pos2::new(r.center().x, r.max.y - 18.0), Align2::CENTER_CENTER,
            name, FontId::new(size, heading()), if sel { GOLD } else { TEXT });
        {
            let set = &sim.save.settings;
            let len = sim.run_length();
            if !set.run_draft && !sim.last_standing_picked() && let Some(md) = facet_core::trophy::medal(&sim.save, &sim.bal, &sim.maps[k].name, set.run_diff.min(sim.bal.difficulties.len() - 1), len) {
                medal_icon(p, Pos2::new(r.max.x - 16.0, r.min.y + 16.0), 9.0, Some(md));
            }
        }
        if resp.clicked() && !sel {
            out.select_map = Some(k);
            *clicked = true;
        }
    }
    let m = &sim.maps[sim.map];
    p.text(Pos2::new(cx, my + card_h + pick(20.0, 15.0)), Align2::CENTER_CENTER, &m.desc, FontId::proportional(15.0), TEXT);

    // Option rows: each is one controller stop (left/right changes it) with every choice shown.
    let w = 1000.0f32.min(screen.width() - 60.0);
    let x0 = cx - w / 2.0;
    let mut y = my + card_h + pick(40.0, 30.0);
    let row = |y: f32| Rect::from_min_size(Pos2::new(x0, y), V2::new(w, rh));
    // The line under the rows: what the hovered or focused chip does.
    let mut help = String::new();

    let nd = sim.bal.difficulties.len();
    let s = &mut sim.save.settings;
    s.run_diff = s.run_diff.min(nd - 1);
    let di = s.run_diff;
    let d = &sim.bal.difficulties[di];
    let boss = if d.boss_lives >= d.lives { "An escaped boss ends the run".to_string() } else { format!("Escaped boss: −{} lives", d.boss_lives) };
    let desc = format!("{}\n{} lives · {boss}", d.desc, d.lives);
    let opts: Vec<(String, Color32)> = sim.bal.difficulties.iter().enumerate().map(|(i, d)| (d.name.clone(), diff_color(i))).collect();
    if let Some(i) = choice_row(ui, p, row(y), "Difficulty", &opts, di, &desc, "diff", true, clicked) {
        sim.save.settings.run_diff = i;
    }
    y += rh + gap;

    let mut lengths = sim.bal.waves.lengths.clone();
    lengths.sort_unstable();
    let length = sim.run_length();
    let li = lengths.iter().position(|&l| l == length).unwrap_or(0);
    let last_kind = &sim.bal.waves.kinds[sim.bal.kind_for_wave(length - 1, length)];
    let desc = if sim.last_standing_picked() {
        // No length to pick: the run plays on until you're out. The row stays (dimmed and
        // skipped by the controller) so the rows below don't jump.
        "Endless: Last One Standing plays on until you're out.".to_string()
    } else {
        let name = if length == sim.bal.wave_count() { "Classic" } else if li + 1 == lengths.len() { "Long" } else { "Extended" };
        if length == facet_core::data::BLITZ {
            "+40 gold, better gems, half-price quality. Bosses on 5 and 10.".to_string()
        } else {
            format!("{name} ends with {}. Endless follows.", last_kind.name)
        }
    };
    let opts: Vec<(String, Color32)> = lengths.iter().map(|&l| {
        let label = if l == facet_core::data::BLITZ { "Blitz · 10".to_string() } else { format!("{l} waves") };
        (label, GOLD)
    }).collect();
    if let Some(i) = choice_row(ui, p, row(y), "Length", &opts, li, &desc, "length", !sim.last_standing_picked(), clicked) {
        sim.save.settings.run_length = lengths[i];
    }
    y += rh + group_gap;

    // Rivals: one chip per slot (click cycles its skill), then add / remove.
    let r = row(y);
    p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 225));
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, "Rivals", FontId::new(17.0, heading()), DIM);
    let mut lineup = race::parse_lineup(&sim.save.settings.run_rivals);
    let mut changed = false;
    let mut x = r.min.x + 150.0;
    let chip = |ui: &mut egui::Ui, x: f32, text: &str, fill: Color32, color: Color32| {
        let cw = ui.ctx().fonts_mut(|f| f.layout_no_wrap(text.into(), FontId::proportional(14.0), TEXT).size().x) + 24.0;
        let cr = Rect::from_min_size(Pos2::new(x, r.center().y - 13.0), V2::new(cw, 26.0));
        let b = egui::Button::new(RichText::new(text).size(14.0).color(color)).fill(fill).corner_radius(CornerRadius::same(13));
        (ui.put(cr, b), cw)
    };
    for k in 0..lineup.len() {
        let sk = lineup[k];
        let (resp, cw) = chip(ui, x, sk.name(), lerp32(skill_color(sk), Color32::BLACK, 0.55), lerp32(skill_color(sk), Color32::WHITE, 0.35));
        if resp.hovered() || nav::focused(&resp) {
            help = format!("{}: {} Press to pick another skill.", sk.name(), race::skill_blurb(sk));
        }
        if resp.nav_clicked() {
            let i = race::RIVAL_SKILLS.iter().position(|&s| s == sk).unwrap_or(0);
            lineup[k] = race::RIVAL_SKILLS[(i + 1) % race::RIVAL_SKILLS.len()];
            changed = true;
        }
        x += cw + 8.0;
    }
    let plain = Color32::from_rgba_unmultiplied(30, 27, 24, 230);
    if lineup.len() < race::MAX_RIVALS {
        let label = if lineup.is_empty() { "+ Add a rival" } else { "+" };
        let (resp, cw) = chip(ui, x, label, plain, GOLD);
        if resp.hovered() || nav::focused(&resp) {
            help = "Add a rival: a bot that plays the same map and gems.".to_string();
        }
        if resp.nav_clicked() {
            lineup.push(lineup.last().copied().unwrap_or(bot::Skill::Proficient));
            changed = true;
        }
        x += cw + 8.0;
    }
    if !lineup.is_empty() {
        let (resp, _) = chip(ui, x, "−", plain, TEXT);
        if resp.hovered() || nav::focused(&resp) {
            help = "Remove the last rival.".to_string();
        }
        if resp.nav_clicked() {
            lineup.pop();
            changed = true;
        }
    } else {
        p.text(Pos2::new(x + 6.0, r.center().y), Align2::LEFT_CENTER, "Play alone, or race up to 5 bots on the same map and gems.", FontId::proportional(13.5), DIM);
    }
    if changed {
        sim.save.settings.run_rivals = lineup.iter().map(|s| s.name().to_string()).collect();
        *clicked = true;
    }
    y += rh + gap;

    let contest = sim.save.settings.run_contest;
    let desc = match (lineup.is_empty(), contest) {
        (true, _) => "Add a rival to choose how the race is won.".to_string(),
        (false, Contest::Showdown) => format!("Clear {length} waves. Most lives wins, then fewest powers, then fastest combat. Build at your own pace."),
        (false, Contest::LastStanding) => "Last survivor wins. If eliminated on the same wave, survive longer to win.".to_string(),
        (false, Contest::Race) => format!(
            "Fastest over {length} waves wins. Build at 1×. All boards speed up together. +{}s per life lost.",
            facet_core::game::LIFE_PENALTY
        ),
    };
    let opts: Vec<(String, Color32)> = Contest::ALL.iter().map(|c| (c.name().to_string(), INFO)).collect();
    let ci = Contest::ALL.iter().position(|&c| c == contest).unwrap_or(0);
    if let Some(i) = choice_row(ui, p, row(y), "Contest", &opts, ci, &desc, "contest", !lineup.is_empty(), clicked) {
        sim.save.settings.run_contest = Contest::ALL[i];
    }
    y += rh + group_gap;

    // Mutators: a checklist (controller: left/right between them, A toggles).
    let r = row(y);
    p.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 225));
    p.text(Pos2::new(r.min.x + 16.0, r.center().y), Align2::LEFT_CENTER, "Mutators", FontId::new(17.0, heading()), DIM);
    let mut x = r.min.x + 150.0;
    for m in Mutator::ALL {
        let on = sim.save.settings.run_mutators.contains(&m);
        let (resp, cw) = check_chip(ui, p, x, r.center().y, m.name(), on);
        if resp.hovered() || nav::focused(&resp) {
            help = format!("{}: {}", m.name(), m.desc());
        }
        if resp.nav_clicked() {
            let list = &mut sim.save.settings.run_mutators;
            if on {
                list.retain(|x| *x != m);
            } else {
                list.push(m);
            }
            *clicked = true;
        }
        x += cw + 8.0;
    }
    if help.is_empty() && sim.save.settings.run_draft {
        help = "Draft · Choose one of three gems for each placement. Separate records.".to_string();
    }
    if sim.save.settings.run_mutators.is_empty() && help.is_empty() {
        help = "Mutators change the rules of the run. Pick any, or none.".to_string();
    }
    // Keep the match record readable over bright maps and the moving title demo.
    p.rect_filled(Rect::from_min_size(Pos2::new(x0, y + rh), V2::new(w, info_space - 3.0)),
        CornerRadius::same(4), Color32::from_rgba_unmultiplied(16, 14, 12, 200));
    y += rh + pick(6.0, 2.0);
    p.text(Pos2::new(cx, y), Align2::CENTER_TOP, &help, FontId::proportional(13.5), INFO);
    y += pick(24.0, 20.0);

    // What you will start, its record, then Back / Start.
    let s = &sim.save.settings;
    let rival_n = lineup.len();
    let muts: Vec<&str> = s.run_mutators.iter().map(|m| m.name()).collect();
    let mut summary = run_summary(&m.name, &sim.bal.difficulties[s.run_diff].name, (!sim.last_standing_picked()).then_some(length), contest.name(), rival_n, &muts);
    if s.run_draft {
        summary.push_str(" · Draft");
    }
    if show_summary {
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, summary, FontId::new(16.0, heading()), TEXT);
        y += summary_space;
    }

    // Record for this exact choice, then Back / Start.
    let s = &sim.save.settings;
    let d = &sim.bal.difficulties[s.run_diff];
    let rec = sim.save.record(&contest_key(record_key_with(&m.name, &d.name, length_tag(&sim.bal, length), &s.run_mutators), sim.last_standing_picked(), s.run_draft));
    let best = if rec.runs == 0 {
        "No runs yet with these choices".to_string()
    } else {
        let mut b = match rec.best_win_lives {
            Some(l) => format!("Cleared {} of {} runs  ·  best {l} lives left", rec.wins, rec.runs),
            None => format!("{} runs  ·  best: cleared {} of {length} waves", rec.runs, rec.best_cleared.min(length)),
        };
        if rec.best_cleared > length {
            b.push_str(&format!("  ·  endless wave {}", rec.best_cleared + 1));
        }
        b
    };
    // Racing on the clock: the fastest finish with these choices.
    let racing = s.run_contest == Contest::Race && !race::parse_lineup(&s.run_rivals).is_empty();
    let best = match rec.best_race {
        Some(b) if racing => format!("{best}  ·  best race {} (building {})", facet_core::game::clock_text(b.time), facet_core::game::clock_text(b.build)),
        _ => best,
    };
    let medal = if !s.run_draft && !sim.last_standing_picked() && s.run_mutators.is_empty() { facet_core::trophy::medal(&sim.save, &sim.bal, &m.name, s.run_diff, length) } else { None };
    let best = match medal {
        Some(md) => format!("{} medal  ·  {best}", md.name()),
        None => best,
    };
    let tr = p.text(Pos2::new(cx, y), Align2::CENTER_TOP, best, FontId::proportional(14.0), if rec.wins > 0 { GOLD } else { DIM });
    if medal.is_some() {
        medal_icon(p, Pos2::new(tr.min.x - 14.0, tr.center().y), 8.0, medal);
    }
    let results = rec.contests.get(s.run_contest.name()).filter(|_| !lineup.is_empty());
    if let Some(scores) = results {
        let vs = race::RIVAL_SKILLS.into_iter()
            .filter(|k| lineup.contains(k))
            .filter_map(|k| scores.opponents.get(k.name()).map(|c| format!("{} {}/{}", k.name(), c.wins, c.races)))
            .collect::<Vec<_>>();
        y += pick(24.0, 19.0);
        let mut line = format!("{} wins {}/{}  ·  Podiums {}", s.run_contest.name(), scores.wins, scores.played, scores.podiums);
        if !vs.is_empty() {
            line.push_str(&format!("  ·  vs {}", vs.join("  ·  ")));
        }
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, line, FontId::proportional(14.0), TEXT);
        y += pick(30.0, 24.0);
    } else if !lineup.is_empty() && !rec.rivals.is_empty() {
        // Before per-board results, one overall win counted once per skill across modes.
        let legacy = race::RIVAL_SKILLS.into_iter()
            .filter_map(|k| rec.rivals.get(k.name()).map(|c| format!("{} {}/{}", k.name(), c.wins, c.races)))
            .collect::<Vec<_>>();
        y += pick(24.0, 19.0);
        let line = format!("Past match wins by lineup skill  ·  {}", legacy.join("  ·  "));
        p.text(Pos2::new(cx, y), Align2::CENTER_TOP, line, FontId::proportional(14.0), DIM);
        y += pick(30.0, 24.0);
    } else {
        // Reserve the head-to-head row so adding a rival never moves Start.
        y += pick(54.0, 43.0);
    }
    let slot = |offset: f32, width: f32| Rect::from_min_size(Pos2::new(cx + offset, y), V2::new(width, bh));
    let back = slot(-350.0, 104.0);
    let start = slot(120.0, 230.0);
    let draft = sim.save.settings.run_draft;
    let label = if draft { "Draft · On" } else { "Draft · Off" };
    let toggle = egui::Button::new(RichText::new(label).size(16.0).color(if draft { GOOD } else { TEXT })).selected(draft);
    let r = ui.put(slot(-234.0, 130.0), toggle).on_hover_text("Choose one of three gems at each placement. Separate records.");
    if r.nav_clicked() {
        sim.save.settings.run_draft = !draft;
        *clicked = true;
    }
    let seed = st.seed.map_or("Seed / Challenge".into(), |v| format!("Seed {v}"));
    let r = ui.put(slot(-92.0, 200.0), egui::Button::new(RichText::new(seed).size(14.0).color(INFO)));
    if r.nav_clicked() {
        st.seed_open = true;
        st.seed_input = st.seed.map(|v| v.to_string()).unwrap_or_default();
        st.seed_error = None;
        *clicked = true;
    }
    if ui.put(back, egui::Button::new(RichText::new("Back").family(heading()).size(18.0))).nav_clicked() {
        st.new_run = false;
        *clicked = true;
    }
    let sb = egui::Button::new(RichText::new("Start Run").family(heading()).size(22.0).color(Color32::BLACK)).fill(GOLD);
    let resp = ui.put(start, sb);
    // `nav::focus` targets this id when the page opens.
    let resp = ui.interact(resp.rect, ui.id().with("start_run"), Sense::click()) | resp;
    if resp.nav_clicked() {
        out.start = true;
        *clicked = true;
    }
}

fn pinned_recipe(ui: &mut egui::Ui, g: &Game, r: usize) {
    let slots = g.recipe_slots(r);
    let owned = slots.iter().filter(|(_, at)| at.is_some()).count();
    let name = &g.bal.specials[r].name;
    ui.label(RichText::new(format!("Pinned · {name}   {owned}/{}", slots.len())).family(bold()).size(15.0).color(RECIPE));
    for (ing, at) in slots {
        let (tag, color) = match at.and_then(|i| g.tower(i)) {
            Some(t) if t.fresh => ("Placed", GOOD),
            Some(_) => ("Owned", GOOD),
            None => ("Need", GOLD),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(g.ing_name(ing)).size(13.5).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(tag).size(13.0).color(color));
            });
        });
    }
    ui.separator();
}

/// The side panel: what's selected, recipes, gem quality, the next wave; the recipe book and
/// camera at the bottom. The wave / lives / gold card, speed buttons and this round's gems live
/// on the board view instead (`hud`, `tray`).
fn panel(ctx: &egui::Context, sim: &mut Sim, st: &mut UiState, screen: Rect, dismiss_tip: bool, clicked: &mut bool) {
    nav::group(ctx, Group::None);
    let watched = sim.watched().map(|r| r.name.clone());
    // Handheld: one page at a time (no scrolling with a controller). The page follows what
    // you do: selecting a tower shows it, a wave starting shows the waves.
    let hh = handheld(&sim.save.settings);
    let pw = panel_w(&sim.save.settings);
    let racing = !sim.rivals.is_empty();
    let seen = (sim.game.selected, sim.game.phase == Phase::Wave);
    if seen.0 != st.side_seen.0 {
        // Nothing selected: the Tower page would be empty.
        st.side_page = if seen.0.is_some() { SidePage::Tower } else { SidePage::Waves };
    }
    let report = sim.game.phase == Phase::Build && !sim.game.escapes.is_empty() && st.report_wave != Some(sim.game.wave);
    if report {
        st.report_wave = Some(sim.game.wave);
    }
    if report || (seen.1 && !st.side_seen.1) || (!racing && st.side_page == SidePage::Rivals) {
        st.side_page = SidePage::Waves;
    }
    st.side_seen = seen;
    if hh && racing && sim.time < 3.0 && std::env::var_os("FACET3D_RIVALS").is_some() {
        st.side_page = SidePage::Rivals;
    }
    // Height of the block pinned to the bottom of the panel.
    let bottom = if hh { 44.0 } else { 130.0 };
    let frame = egui::Frame::new().fill(PANEL_BG).inner_margin(Margin::symmetric(18, 14)).stroke(Stroke::new(1.0, alpha(GOLD, 0.35)));
    egui::Area::new("panel".into()).fixed_pos(Pos2::new(screen.max.x - pw, screen.min.y)).show(ctx, |ui| {
        frame.show(ui, |ui| {
            let inner = pw - 36.0;
            ui.set_width(inner);
            ui.set_min_height(screen.height() - 28.0);
            ui.set_max_width(inner);
            if hh {
                side_tabs(ui, st, inner, racing, clicked);
                if let Some((label, fraction)) = sim.shown().and_then(boss_status) {
                    small(ui, label, TEXT);
                    let percent = if fraction < 0.01 { "<1%".to_owned() } else { format!("{:.0}%", fraction * 100.0) };
                    ui.add(egui::ProgressBar::new(fraction).fill(Color32::from_rgb(185, 44, 32)).text(percent));
                    ui.add_space(4.0);
                }
            }
            // Outside the scrolling body, so a tip, tab or unrelated selection can't hide it.
            let ready = sim.game.available_recipes();
            if watched.is_none() && sim.game.playback.is_none() && !ready.is_empty() {
                ready_specials(ui, &mut sim.game, st, &ready, clicked);
            }
            if watched.is_none() && let Some(r) = sim.game.pinned && matches!(sim.game.phase, Phase::Build | Phase::Choose) {
                pinned_recipe(ui, &sim.game, r);
            }
            if hh && racing && st.side_page == SidePage::Rivals {
                scoreboard(ui, sim, st, clicked);
                glyph::rich(ui, "Watch a board  {O|L3}", 13.5, INFO);
                if let Some((wave, _)) = st.race.strip {
                    section(ui, &format!("Wave {} results", wave + 1));
                    for name in std::iter::once("You").chain(sim.rivals.iter().map(|r| r.name.as_str())) {
                        if let Some(lost) = st.race.lost.get(&(name.to_string(), wave)) {
                            let result = if *lost == 0 { "Clean".into() } else { format!("−{lost}") };
                            small(ui, format!("{name}   {result}"), if *lost == 0 { GOOD } else { BAD });
                        }
                    }
                }
                return;
            }
            // The body scrolls if it doesn't fit above the bottom block (small screens, big
            // interface sizes).
            // Handheld: less the tabs and the frame's top margin.
            let body = screen.max.y - bottom - ui.cursor().min.y - 8.0;
            egui::ScrollArea::vertical().max_height(body.max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
            ui.set_max_width(inner);

            if !sim.game.exhibition() && sim.game.expedition.is_none() && watched.is_none() && st.page.is_none() && st.confirm_rock.is_none()
                && st.forge_menu.is_none() && !st.powers_menu && !st.book
                && menus::tips(ui, &sim.game, &mut sim.save.settings, dismiss_tip, clicked)
            {
                sim.save.store();
            }
            let g = &mut sim.game;
            if hh && watched.is_none() && !g.exhibition() && matches!(g.phase, Phase::Build | Phase::Choose) {
                handheld_reminders(ui, g, st, ready.is_empty(), clicked);
            }
            let show_tower = !hh || st.side_page == SidePage::Tower;
            let show_waves = !hh || st.side_page == SidePage::Waves;
            if let Some(r) = watched {
                // The panel is always about your own run; say so while another board is shown.
                section(ui, "Your Run");
                glyph::rich(ui, &format!("You're watching {}'s board. This panel is still yours. Press {{Esc|B}} to return to your board.", r), 13.5, INFO);
            }
            if show_tower {
            let offers = g.draft_offers();
            if let Some(hand) = offers {
                let (gem, tier) = hand[g.draft_pick];
                let t = Tower::new(Kind::Gem(gem), tier, true);
                let stats = g.stats(&t);
                section(ui, &format!("Pick · {}", g.tower_name(&t)));
                small(ui, format!("Dmg {:.0} · Range {:.1} · {:.1}s", stats.damage, stats.range, stats.cooldown), TEXT);
                let effects = effects_text(&stats);
                if !effects.is_empty() {
                    small(ui, effects, INFO);
                }
                if let Some((r, 1)) = g.draft_links(&hand)[g.draft_pick] {
                    small(ui, format!("Completes {}", g.bal.specials[r].name), GOOD);
                }
            }
            if let Some(i) = g.selected.filter(|i| g.phase == Phase::Choose && g.placed.contains(i)) {
                section(ui, "Next wave");
                for action in all_options(g, i) {
                    let label = match action {
                        ForgeOpt::Keep => "Keep".to_owned(),
                        ForgeOpt::Combine(_) => "Combine".to_owned(),
                        ForgeOpt::Forge(r) => g.bal.specials[r].name.clone(),
                        _ => continue,
                    };
                    let f = st.forecast.choice(g, i, action);
                    let result = f.map_or_else(|| "…".into(), |f| outcome(f, g.lives));
                    let col = match f {
                        Some(f) if f.safe() => GOOD,
                        Some(f) if !f.timed_out && f.lives >= g.lives => BAD,
                        Some(f) if !f.timed_out => GOLD,
                        _ => TEXT,
                    };
                    small(ui, format!("{label}  ·  {result}"), col);
                }
            }
            match g.selected {
                Some(sel) => selected(ui, g, sel, &mut st.confirm_rock, hh, clicked),
                None if offers.is_some() => {}
                None => {
                    section(ui, "Selected");
                    let t = if pad::active() { "Move the cursor onto a tower or rock and press {p:A} to see it here." } else { "Click a tower or rock on the board to see it here." };
                    glyph::rich(ui, t, 13.5, DIM);
                }
            }

            // Ready recipes have a dedicated panel above the tabs' contents.
            let close = if matches!(g.phase, Phase::Build | Phase::Choose) { g.near_recipes().into_iter().take(3).collect() } else { Vec::new() };
            if !close.is_empty() {
                section(ui, "Almost ready");
                let cuts = g.recut_paths();
                for (r, missing) in close {
                    match cuts.iter().find(|p| p.0 == r) {
                        Some(&(_, at, steps)) => {
                            let from = g.tower(at).map(|t| g.tower_name(t)).unwrap_or_default();
                            let text = format!("Close: {}. Recut your {from} to {} ({} gold)", g.bal.specials[r].name, g.ing_name(missing), steps as u32 * g.bal.recut_cost);
                            if ui.add(egui::Label::new(RichText::new(text).size(13.0).color(RECIPE)).sense(Sense::click())).on_hover_text("Click to select that gem").clicked() {
                                g.selected = Some(at);
                                *clicked = true;
                            }
                        }
                        None => small(ui, format!("Close: {} (need {})", g.bal.specials[r].name, g.ing_name(missing)), alpha(RECIPE, 0.75)),
                    }
                }
            }

            }
            if !show_waves {
                return;
            }

            if !g.escapes.is_empty() {
                section(ui, if g.phase == Phase::Wave { "Escaped" } else { "Last escapes" });
                for e in &g.escapes {
                    small(ui, escape_text(g, e), BAD);
                }
                if sim.watch.is_none() && let Some(gap) = st.forecast.last_gap(g) {
                    small(ui, &gap.label, GOLD);
                }
            }

            if g.puzzle.is_some() {
                section(ui, "No leaks");
                small(ui, "Fixed hand. Spend your starting gold on upgrades, rocks or powers. No kill rewards.", TEXT);
            } else {
                // Gem quality: the odds of each quality, worst to best.
                section(ui, "Gem Quality");
                let odds = g.bal.luck_odds[g.luck.min(g.bal.luck_odds.len() - 1)].clone();
                let total: u32 = odds.iter().sum::<u32>().max(1);
                small(ui, format!("Level {} of {} · odds for each gem you place", g.luck + 1, g.bal.luck_odds.len()), DIM);
                ui.add_space(2.0);
                let tiers = g.bal.tier_names.len();
                let colw = ui.available_width() / tiers as f32;
                let (r, _) = ui.allocate_exact_size(V2::new(ui.available_width(), 54.0), Sense::hover());
                let p = ui.painter();
                for (tier, name) in g.bal.tier_names.iter().enumerate() {
                    let x = r.min.x + colw * (tier as f32 + 0.5);
                    let o = odds.get(tier).copied().unwrap_or(0);
                    let on = o > 0;
                    p.text(Pos2::new(x, r.min.y + 7.0), Align2::CENTER_CENTER, name, FontId::proportional(12.5), if on { tier_rim(tier) } else { alpha(tier_rim(tier), 0.4) });
                    quality_pips(p, Pos2::new(x, r.min.y + 24.0), tier, tiers - 1, 9.0);
                    let pct = format!("{}%", o * 100 / total);
                    p.text(Pos2::new(x, r.min.y + 44.0), Align2::CENTER_CENTER, pct, FontId::new(14.0, bold()), if on { TEXT } else { alpha(DIM, 0.5) });
                    if tier > 0 {
                        p.text(Pos2::new(r.min.x + colw * tier as f32, r.min.y + 7.0), Align2::CENTER_CENTER, "›", FontId::proportional(12.0), alpha(DIM, 0.6));
                    }
                }
                let label = match g.luck_cost() {
                    Some(c) => format!("Upgrade quality ({c} gold)  {{U|Up}}"),
                    None => "Quality maxed".into(),
                };
                let can = g.luck_cost().is_some_and(|c| g.gold >= c) && !matches!(g.phase, Phase::GameOver | Phase::Victory);
                if button_tip(ui, &label, can, GOLD, clicked, "Improves the odds of rolling higher-quality gems from now on.") {
                    g.buy_luck();
                }
            }

            // Next wave.
            if !matches!(g.phase, Phase::GameOver | Phase::Victory) {
                section(ui, if g.phase == Phase::Wave { "Current Wave" } else { "Next Wave" });
                if g.contest == Contest::LastStanding && g.run_seed.is_some() {
                    let level = g.pressure(g.wave);
                    let next = g.length + 5 * (level + 1);
                    let msg = if level == 0 {
                        format!("Wave {next} adds escorts and stronger enemies.")
                    } else {
                        format!("Pressure {level} · +{}% HP · +{}% speed · Next rise W{next}", level * 6, level.min(5) * 2)
                    };
                    small(ui, msg, GOLD);
                }
                if let Some(groups) = g.mixed_groups(g.wave) {
                    for group in &groups {
                        wave_group(ui, g, group, true);
                    }
                } else {
                    wave_group(ui, g, &g.wave_info(g.wave), false);
                }
                if g.phase != Phase::Wave && !forecast_ready(g) {
                    ui.add_space(3.0);
                    small(ui, "Forecast: once you've kept a gem, this plays each coming wave against your board and shows the lives it would cost.", DIM);
                } else if g.phase != Phase::Wave
                    && let Some((f, fresh)) = st.forecast.get(g.wave)
                {
                    ui.add_space(3.0);
                    let (head, col) = forecast_head(g, f);
                    let when = if g.phase == Phase::Choose && g.selected.is_some_and(|i| g.placed.contains(&i)) {
                        "Forecast with the selected gem kept: the wave played against your board as it is now."
                    } else {
                        "Forecast: the wave played against your board as it is now (the gem you keep this round isn't counted yet)."
                    };
                    let resp = ui.label(RichText::new(head).family(bold()).size(14.0).color(if fresh { col } else { alpha(col, 0.5) })).on_hover_text(when);
                    let _ = resp;
                    if let Some(advice) = forecast_advice(g, f) {
                        small(ui, advice, if fresh { TEXT } else { DIM });
                    }
                }

                // The few waves after that, one line each (details on hover).
                let last = if g.puzzle.is_some() { g.wave + 1 } else if g.endless { u32::MAX } else { g.wave_count() };
                let upcoming: Vec<u32> = (g.wave + 1..last).take(if hh { 3 } else { 4 }).collect();
                if !upcoming.is_empty() {
                    ui.add_space(4.0);
                    small(ui, "Coming up", GOLD);
                    for w in upcoming {
                        let wi = g.wave_info(w);
                        let groups = g.mixed_groups(w);
                        let resp = ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add_sized(V2::new(54.0, 16.0), egui::Label::new(RichText::new(format!("Wave {}", w + 1)).size(13.0).color(DIM)));
                            let summary = if let Some(groups) = &groups {
                                groups.iter().map(|part| format!("{} ×{}", part.name, part.count)).collect::<Vec<_>>().join(" + ")
                            } else {
                                format!("{} ×{}", wi.name, wi.count)
                            };
                            ui.label(RichText::new(summary).size(13.5).color(TEXT));
                            if wi.boss {
                                ui.label(RichText::new("BOSS").size(12.0).color(BAD));
                            } else if groups.is_some() {
                                ui.label(RichText::new("MIXED").size(12.0).color(INFO));
                            } else if wi.air {
                                ui.label(RichText::new("FLYING").size(12.0).color(INFO));
                            } else if wi.elite {
                                ui.label(RichText::new("ELITE").size(12.0).color(GOLD));
                            }
                            if forecast_ready(g)
                                && let Some((f, fresh)) = st.forecast.get(w)
                            {
                                let (txt, col) = if f.timed_out { ("uncertain".into(), DIM) } else if f.safe() { ("holds".to_string(), GOOD) } else { (format!("−{} {}", f.lives, if f.lives == 1 { "life" } else { "lives" }), if f.lives >= g.lives { BAD } else { GOLD }) };
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(txt).size(12.5).color(if fresh { col } else { alpha(col, 0.5) }));
                                });
                            }
                        })
                        .response;
                        let mut tip = if let Some(groups) = groups {
                            groups.iter().map(|p| format!("{} · HP {} · Armor {} · Speed {:.1}", p.name, p.hp, p.armor, p.speed))
                                .collect::<Vec<_>>().join("\n")
                        } else {
                            format!("HP {}  ·  Armor {}  ·  Speed {:.1}", wi.hp, wi.armor, wi.speed)
                        };
                        if !wi.desc.is_empty() {
                            tip = format!("{tip}\n{}", wi.desc);
                        }
                        if forecast_ready(g)
                            && let Some((f, _)) = st.forecast.get(w)
                        {
                            tip = format!("{tip}\n\n{}", forecast_head(g, f).0);
                            if let Some(a) = forecast_advice(g, f) {
                                tip = format!("{tip}\n{a}");
                            }
                            tip.push_str("\n(Played against your board as it is now; more towers by then will help.)");
                        }
                        resp.on_hover_text(tip);
                    }
                }
            }

            crate::expedition::inventory(ui, g);

            // Damage by tower in the wave being fought (or the last one, between waves).
            if !st.wave_dmg.is_empty() && !matches!(g.phase, Phase::GameOver | Phase::Victory) {
                let mut rows: Vec<(usize, f32)> = st
                    .wave_dmg
                    .iter()
                    .filter_map(|&(i, base)| g.tower(i).map(|t| (i, (t.damage_dealt - base).max(0.0))))
                    .filter(|(_, d)| *d > 0.0)
                    .collect();
                if !rows.is_empty() {
                    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let total: f32 = rows.iter().map(|r| r.1).sum();
                    section(ui, if g.phase == Phase::Wave { "This Wave" } else { "Last Wave" });
                    let shown = if hh { 4 } else { 6 };
                    for &(i, d) in rows.iter().take(shown) {
                        let Some(tw) = g.tower(i) else { continue };
                        let col = lerp32(c32(g.color(tw.kind)), Color32::WHITE, 0.25);
                        let (r, resp) = ui.allocate_exact_size(V2::new(ui.available_width(), 20.0), Sense::click());
                        let p = ui.painter();
                        let frac = d / total.max(1.0);
                        let bar = Rect::from_min_size(r.min + V2::new(0.0, 15.0), V2::new(r.width() * frac, 3.0));
                        p.rect_filled(bar, CornerRadius::same(1), alpha(col, 0.8));
                        p.text(r.min + V2::new(0.0, 7.0), Align2::LEFT_CENTER, g.tower_name(tw), FontId::proportional(13.0), if resp.hovered() { GOLD } else { col });
                        p.text(Pos2::new(r.max.x, r.min.y + 7.0), Align2::RIGHT_CENTER, format!("{}  {:.0}%", short_num(d), frac * 100.0), FontId::proportional(12.5), DIM);
                        if resp.clicked() {
                            g.selected = Some(i);
                            *clicked = true;
                        }
                    }
                    if rows.len() > shown {
                        small(ui, format!("+{} more towers", rows.len() - shown), DIM);
                    }
                }
            }
            });
        });
    });

    // Bottom of the panel: recipe book and camera. Handheld: only the controls (the
    // controller has buttons for the book and views).
    if hh {
        egui::Area::new("panel_bottom".into())
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(screen.max.x - pw + 18.0, screen.max.y - bottom + 2.0))
            .show(ctx, |ui| {
                let inner = pw - 36.0;
                ui.set_width(inner);
                st.race.notes.retain(|n| sim.time - n.at < crate::rivals::NOTE_SECS);
                if let Some(note) = st.race.notes.last() {
                    small(ui, &note.text, note.color);
                    return;
                }
                let line = if pad::active() { "{p:R3} View   {p:Select} Recipes   {p:Start} Menu" } else { "{k:B} Recipes   {k:V} Top-down   {k:Esc} Menu" };
                let (r, _) = ui.allocate_exact_size(V2::new(inner, 30.0), Sense::hover());
                glyph::line(ui.painter(), r.left_center(), Align2::LEFT_CENTER, line, FontId::proportional(13.5), DIM);
            });
        return;
    }
    egui::Area::new("panel_bottom".into())
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(screen.max.x - pw + 18.0, screen.max.y - 104.0))
        .show(ctx, |ui| {
            let inner = pw - 36.0;
            ui.set_width(inner);
            let book_label = format!("{}  {{B|Select}}", if st.book { "Close Recipe Book" } else { "Recipe Book" });
            if button_tip(ui, &book_label, true, RECIPE, clicked, "Every special tower and its ingredients.") {
                st.book = !st.book;
            }
            ui.horizontal(|ui| {
                let bw = (inner - 6.0) / 2.0;
                for (label, top, tip) in [
                    ("Reset view  {Home|R3}", false, "Back to the default angled view of the whole board."),
                    ("Top-down  {V|R3}", true, "Look straight down at the board."),
                ] {
                    if glyph::button(ui, label, 14.0, V2::new(bw, 28.0), true, None, None, None).on_hover_text(tip).nav_clicked() {
                        st.cam_request = Some(top);
                        *clicked = true;
                    }
                }
            });
            let line = if pad::active() { "{p:RS} Turn / zoom   {p:R3} View   {p:Start} Menu" } else { "{k:WASD} Pan   {k:Q}{k:E} Rotate   {k:Esc} Menu" };
            let (r, _) = ui.allocate_exact_size(V2::new(inner, 20.0), Sense::hover());
            glyph::line(ui.painter(), r.left_center(), Align2::LEFT_CENTER, line, FontId::proportional(13.5), DIM);
        });
}

/// In mixed waves each group has its own stats, movement and mutator-adjusted count.
fn wave_group(ui: &mut egui::Ui, g: &Game, wi: &facet_core::game::WaveInfo, mixed: bool) {
    let tag = if wi.boss {
        if g.boss_cost() >= g.lives { "BOSS: escape = defeat".to_string() } else { format!("BOSS: costs {} lives", g.boss_cost()) }
    } else if wi.air {
        "FLYING".to_string()
    } else if mixed {
        "GROUND".to_string()
    } else if wi.elite {
        "ELITE".to_string()
    } else {
        String::new()
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{} ×{}", wi.name, wi.count)).family(bold()).size(15.0));
        ui.label(RichText::new(tag).size(13.0).color(if wi.boss { BAD } else if wi.elite && !wi.air { GOLD } else { INFO }));
    });
    if wi.boss && g.journal().is_some() && let Some(c) = g.creeps.iter().find(|c| c.boss && c.hp > 0.0) {
        small(ui, format!("HP {:.0}/{:.0}    Armor {:.0}    Speed {:.1}", c.hp.ceil(), c.max_hp, c.armor, c.speed), DIM);
    } else {
        small(ui, format!("HP {}    Armor {}    Speed {:.1}", wi.hp, wi.armor, wi.speed), DIM);
    }
    if !wi.desc.is_empty() && (!mixed || wi.boss) {
        small(ui, &wi.desc, if wi.boss { BAD } else { INFO });
    }
}

/// How much of the enemies' way a tower at cell `i` covers, as a line of text: road cells in
/// range and roughly how long one enemy of the next wave spends there (the flight line
/// instead when the next wave flies).
pub(crate) fn reach_text(g: &Game, i: usize, s: &facet_core::game::Stats) -> String {
    let c = g.center(i);
    let wi = g.wave_info(g.wave);
    if let Some(groups) = g.mixed_groups(g.wave) {
        let cells = g.road_in_range(i, s.range);
        let air = groups.iter().find(|group| group.air);
        if let Some(flyers) = air.filter(|_| !s.ground_only) {
            let n = g.flight_line().iter().filter(|p| p.distance(c) <= s.range).count();
            return format!("Road {cells} cells · ~{:.1}s per flyer", n as f32 * 0.25 / flyers.speed.max(0.1));
        }
        return format!("Road {cells} cells · ground only");
    }
    let speed = wi.speed.max(0.1);
    if wi.air && !s.ground_only {
        let pts = g.flight_line();
        let n = pts.iter().filter(|p| p.distance(c) <= s.range).count();
        // Flight-line points are a quarter cell apart.
        return if n == 0 { "Out of reach of the flight line".into() } else { format!("Flight line in range: ~{:.1}s per flyer", n as f32 * 0.25 / speed) };
    }
    let cells = g.route.iter().filter(|&&q| g.center(g.idx(q)).distance(c) <= s.range).count();
    if cells == 0 {
        return "No road in range".into();
    }
    format!("Road in range: {cells} cells · ~{:.1}s per enemy", cells as f32 / speed)
}

pub(crate) fn medal_color(m: facet_core::trophy::Medal) -> Color32 {
    use facet_core::trophy::Medal;
    match m {
        Medal::Bronze => Color32::from_rgb(205, 127, 62),
        Medal::Silver => Color32::from_rgb(205, 212, 224),
        Medal::Gold => Color32::from_rgb(255, 204, 64),
    }
}

/// A medal: a coin with a rim, or an empty ring when not earned.
pub(crate) fn medal_icon(p: &egui::Painter, c: Pos2, r: f32, m: Option<facet_core::trophy::Medal>) {
    match m {
        Some(m) => {
            let col = medal_color(m);
            p.circle_filled(c, r, lerp32(col, Color32::BLACK, 0.35));
            p.circle_filled(c, r * 0.78, col);
            p.circle_stroke(c, r * 0.5, Stroke::new((r * 0.12).max(1.0), lerp32(col, Color32::WHITE, 0.45)));
        }
        None => {
            p.circle_stroke(c, r * 0.85, Stroke::new(1.2, alpha(DIM, 0.45)));
        }
    }
}

/// The colour of an achievement tier (bronze, silver, gold).
pub(crate) fn tier_color(tier: facet_core::trophy::Tier) -> Color32 {
    use facet_core::trophy::{Medal, Tier};
    medal_color(match tier {
        Tier::Easy => Medal::Bronze,
        Tier::Medium => Medal::Silver,
        Tier::Hard => Medal::Gold,
    })
}

/// An achievement badge: a trophy cup on a coin of the tier's colour, or an empty ring when
/// locked. `scale` (0..) lets the toast pop it in.
pub(crate) fn trophy_icon(p: &egui::Painter, c: Pos2, r: f32, tier: Option<facet_core::trophy::Tier>) {
    let Some(tier) = tier else {
        p.circle_stroke(c, r * 0.85, Stroke::new(1.2, alpha(DIM, 0.45)));
        let cup = alpha(DIM, 0.35);
        cup_shape(p, c, r, cup);
        return;
    };
    let col = tier_color(tier);
    p.circle_filled(c, r, lerp32(col, Color32::BLACK, 0.45));
    p.circle_filled(c, r * 0.86, lerp32(col, Color32::BLACK, 0.12));
    p.circle_stroke(c, r * 0.86, Stroke::new((r * 0.07).max(1.0), lerp32(col, Color32::WHITE, 0.4)));
    cup_shape(p, c, r, lerp32(col, Color32::from_rgb(30, 22, 10), 0.72));
}

/// A trophy cup silhouette inside a badge of radius `r`.
fn cup_shape(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let s = r / 20.0;
    let at = |x: f32, y: f32| Pos2::new(c.x + x * s, c.y + y * s);
    // Bowl: a wide top tapering to the stem.
    let bowl = vec![at(-9.0, -10.0), at(9.0, -10.0), at(8.0, -3.0), at(4.5, 2.0), at(0.0, 3.5), at(-4.5, 2.0), at(-8.0, -3.0)];
    p.add(egui::Shape::convex_polygon(bowl, col, Stroke::NONE));
    // Handles.
    let w = Stroke::new(2.2 * s, col);
    p.circle_stroke(at(-9.0, -5.5), 3.6 * s, w);
    p.circle_stroke(at(9.0, -5.5), 3.6 * s, w);
    // Stem and base.
    p.rect_filled(Rect::from_min_max(at(-1.6, 3.0), at(1.6, 8.0)), 0.0, col);
    p.rect_filled(Rect::from_min_max(at(-6.0, 8.0), at(6.0, 11.0)), CornerRadius::same((1.5 * s) as u8), col);
}

/// Achievement unlock notices, top centre, one after another: the badge pops in, the banner
/// slides open beside it, then it all folds away. Rare (hard) ones stay longer and shimmer.
pub(crate) fn toasts(ctx: &egui::Context, st: &mut UiState, audio: &mut crate::audio::Audio, area: Rect, t: f32) {
    use facet_core::trophy::Tier;
    let show = |a: &facet_core::trophy::Achievement| if a.tier == Tier::Hard { 7.0 } else { 5.5 };
    st.toasts.retain(|(a, at)| at.is_none_or(|s| t - s < show(a)));
    let more = st.toasts.len().saturating_sub(1);
    let Some((a, at)) = st.toasts.first_mut() else { return };
    let a: &facet_core::trophy::Achievement = a;
    if at.is_none() {
        audio.achievement(a.tier);
    }
    let start = *at.get_or_insert(t);
    let (age, total) = (t - start, show(a));
    let left = total - age;
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        1.0 - (1.0 - x).powi(3)
    };
    // Badge: pops in with a little overshoot, shrinks away at the end.
    let pop = if age < 0.35 {
        let x = age / 0.35;
        (x * 1.15).min(1.15) - ((x - 0.75).max(0.0) * 0.6)
    } else {
        1.0
    } * ease(left / 0.3);
    // Banner: opens after the pop, folds before the badge goes.
    let open = ease((age - 0.25) / 0.45).min(ease((left - 0.3) / 0.45));
    let text_a = ((age - 0.45) / 0.3).clamp(0.0, 1.0).min(((left - 0.55) / 0.25).clamp(0.0, 1.0));

    let rare = a.tier == Tier::Hard;
    let col = tier_color(a.tier);
    let head = if rare { "Rare achievement unlocked" } else { "Achievement unlocked" };
    let more = if more > 0 { format!("   +{more} more") } else { String::new() };
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toast")));
    let g_head = painter.layout_no_wrap(head.to_string(), FontId::proportional(13.0), col);
    let g_more = painter.layout_no_wrap(more, FontId::proportional(12.5), DIM);
    let g_name = painter.layout_no_wrap(a.name.to_string(), FontId::new(21.0, heading()), if rare { GOLD } else { TEXT });
    let g_desc = painter.layout_no_wrap(a.desc.to_string(), FontId::proportional(14.0), lerp32(TEXT, DIM, 0.25));

    let h = 78.0;
    let badge = h - 12.0;
    let text_w = (g_head.size().x + g_more.size().x).max(g_name.size().x).max(g_desc.size().x);
    let full_w = (h + text_w + 30.0).clamp(400.0, area.width() - 40.0);
    let w = h + (full_w - h) * open;
    let top = area.min.y + 64.0;
    let x0 = area.center().x - full_w / 2.0;
    let pill = Rect::from_min_size(Pos2::new(x0, top), V2::new(w, h));
    let round = CornerRadius::same((h / 2.0) as u8);
    if open > 0.0 {
        if rare {
            // A warm glow around rare banners.
            for k in 1..=4 {
                let g = k as f32 * 3.0;
                painter.rect_filled(pill.expand(g), CornerRadius::same((h / 2.0 + g) as u8), alpha(col, 0.07 * open));
            }
        }
        painter.rect_filled(pill, round, Color32::from_rgba_unmultiplied(16, 14, 12, (240.0 * open.max(0.6)) as u8));
        painter.rect_stroke(pill, round, Stroke::new(if rare { 2.2 } else { 1.6 }, alpha(col, 0.9)), egui::StrokeKind::Inside);
        let clip = painter.with_clip_rect(pill.shrink(2.0));
        if rare {
            // A band of light sweeping across, twice.
            let sweep = ((age - 0.7) / 1.4) % 1.0;
            if age > 0.7 && age < 3.5 {
                let x = pill.min.x + sweep * (pill.width() + 120.0) - 60.0;
                for k in 0..8 {
                    let dx = k as f32 * 6.0;
                    let a = 0.1 * (1.0 - (k as f32 - 3.5).abs() / 4.0);
                    clip.line_segment([Pos2::new(x + dx, pill.max.y), Pos2::new(x + dx + 30.0, pill.min.y)], Stroke::new(6.0, alpha(Color32::WHITE, a)));
                }
            }
        }
        if text_a > 0.0 {
            let tx = pill.min.x + h + 10.0;
            let mut y = pill.min.y + 9.0;
            let fade = |c: Color32| alpha(c, text_a);
            clip.galley_with_override_text_color(Pos2::new(tx, y), g_head.clone(), fade(col));
            clip.galley_with_override_text_color(Pos2::new(tx + g_head.size().x, y), g_more, fade(DIM));
            y += g_head.size().y + 1.0;
            clip.galley_with_override_text_color(Pos2::new(tx, y), g_name.clone(), fade(if rare { GOLD } else { TEXT }));
            y += g_name.size().y;
            clip.galley_with_override_text_color(Pos2::new(tx, y), g_desc, fade(lerp32(TEXT, DIM, 0.25)));
        }
    }
    // The badge sits over the banner's left end.
    let c = Pos2::new(x0 + h / 2.0, top + h / 2.0);
    if pop > 0.01 {
        let r = badge / 2.0 * pop;
        if rare {
            // Sparkles circling the badge.
            for k in 0..6 {
                let ang = age * 1.6 + k as f32 * std::f32::consts::TAU / 6.0;
                let d = r * 1.25;
                let p = Pos2::new(c.x + ang.cos() * d, c.y + ang.sin() * d);
                let tw = 0.5 + 0.5 * (age * 7.0 + k as f32).sin();
                painter.circle_filled(p, 1.6 + 1.4 * tw, alpha(Color32::from_rgb(255, 240, 190), 0.8 * tw * pop.min(1.0)));
            }
        }
        painter.circle_filled(c, r + 3.0, Color32::from_rgba_unmultiplied(16, 14, 12, 240));
        trophy_icon(&painter, c, r, Some(a.tier));
    }
    ctx.request_repaint();
}

fn boss_status(g: &Game) -> Option<(String, f32)> {
    let c = g.creeps.iter().find(|c| c.boss && c.hp > 0.0)?;
    if let Some(label) = g.boss_phase_label() {
        return Some((label.into(), (c.hp / c.max_hp).clamp(0.0, 1.0)));
    }
    let kind = &g.bal.waves.kinds[c.kind];
    let mut traits = Vec::new();
    if c.air { traits.push("Flying"); }
    if c.unslowable || c.immune { traits.push("Slow immune"); }
    if c.regen > 0.0 { traits.push("Regen"); }
    if kind.split_kind.is_some() { traits.push("Splits"); }
    if kind.summon_kind.is_some() { traits.push("Summons"); }
    if c.rally > 0.0 { traits.push("Rally"); }
    let label = if traits.is_empty() { kind.name.clone() } else { format!("{}  ·  {}", kind.name, traits.join(" · ")) };
    Some((label, (c.hp / c.max_hp).clamp(0.0, 1.0)))
}

pub(crate) fn escape_text(g: &Game, e: &facet_core::game::Escape) -> String {
    let k = &g.bal.waves.kinds[e.kind];
    let hp = (e.hp_fraction_sum * 100.0 / e.count as f32).ceil().clamp(1.0, 100.0);
    let detail = if e.unseen > 0 {
        format!("{} unseen", e.unseen)
    } else if k.air {
        "flyers".into()
    } else {
        format!("{:.1}s without a hit", e.longest_unhit)
    };
    format!("{} ×{} · {hp:.0}% avg HP · {detail}", k.name, e.count)
}

/// Whether forecasts are worth showing: an empty board loses every wave, which says nothing.
fn forecast_ready(g: &Game) -> bool {
    g.grid.iter().any(|o| matches!(o, facet_core::game::Occ::Tower(_)))
}

/// A short result for the concrete action on this board.
pub(crate) fn outcome(f: &facet_core::game::Forecast, lives: i32) -> String {
    match () {
        _ if f.timed_out => "Uncertain".into(),
        _ if f.lives >= lives => "Defeat".into(),
        _ if f.safe() => "Clean".into(),
        _ => format!("−{} {}", f.lives, if f.lives == 1 { "life" } else { "lives" }),
    }
}

/// The forecast's verdict in a few words, and its colour.
fn forecast_head(g: &Game, f: &facet_core::game::Forecast) -> (String, Color32) {
    if f.timed_out {
        ("Forecast incomplete · still fighting at the time limit".into(), DIM)
    } else if f.safe() {
        ("Forecast: your defense holds".into(), GOOD)
    } else if f.lives >= g.lives {
        ("Forecast: this wave would end your run".into(), BAD)
    } else {
        (format!("Forecast: about {} {} lost", f.lives, if f.lives == 1 { "life" } else { "lives" }), if f.lives >= 3 { BAD } else { GOLD })
    }
}

/// What to do about a forecast leak, in a sentence.
fn forecast_advice(g: &Game, f: &facet_core::game::Forecast) -> Option<String> {
    use facet_core::game::Gap;
    let k = f.costliest?;
    let kind = &g.bal.waves.kinds[k];
    let wi = g.kind_info(k, f.wave);
    let pct = |x: f32| (x * 100.0).round() as i32;
    let advice = match f.gap? {
        Gap::Detection { seen } => {
            let path = if wi.air { "flight line" } else { "road" };
            format!("Towers reveal {}% of the {path}. Add an Amethyst nearby or use Revealing Light.", pct(seen))
        }
        Gap::AirReach { reach } => format!("Anti-air towers cover {}% of the flight line. Place one by the dashed line or use Skyhook.", pct(reach)),
        Gap::AirDamage => "Upgrade anti-air damage or use Skyhook. Amethyst and Sky Lance hit flyers hardest.".into(),
        Gap::Damage if wi.boss => "Try Strongest targeting to focus the boss. Save Starfall for a finishing hit.".into(),
        Gap::Damage if wi.armor >= 6.0 => "Amethyst, Obsidian Eye and poison bypass heavy armor.".into(),
        Gap::Damage if kind.unslowable || kind.immune => "Slows won't work. Upgrade damage or save gold for Starfall.".into(),
        Gap::Damage => "Add or upgrade a damage tower, or use Frost or Starfall during the wave.".into(),
    };
    Some(format!("{} · {advice}", wi.name))
}

/// Top of the board view: wave, lives and gold on the left; game speed on the right.
fn hud(ctx: &egui::Context, sim: &Sim, st: &mut UiState, view: Rect, clicked: &mut bool) {
    nav::group(ctx, Group::None);
    let g = &sim.game;
    let hh = handheld(&sim.save.settings);
    let strip = hh && !sim.rivals.is_empty();
    // Keep the standings above flyer health bars on the first row of The Coil.
    let inset = if strip { 5.0 } else { 12.0 };
    let card = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(12, 11, 10, 215))
        .inner_margin(Margin::symmetric(12, if strip { 4 } else { 7 }))
        .stroke(Stroke::new(1.0, alpha(GOLD, 0.35)))
        .corner_radius(CornerRadius::same(4));
    let enemies = || {
        let n = g.creeps.len() as u32 + g.spawn_left();
        RichText::new(format!("{n} {} left", if n == 1 { "enemy" } else { "enemies" })).size(13.0).color(DIM)
    };
    let wave = egui::Area::new("hud".into()).fixed_pos(view.min + V2::new(12.0, inset)).show(ctx, |ui| {
        card.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if view.width() < 700.0 { 8.0 } else { 16.0 };
                ui.label(RichText::new(wave_label(g)).family(bold()).size(18.0));
                let lives_col = if g.lives <= 5 { BAD } else { TEXT };
                if g.puzzle.is_some() {
                    ui.label(RichText::new("No leaks").family(bold()).size(18.0).color(INFO));
                } else {
                    ui.label(RichText::new(format!("{} lives", g.lives)).family(bold()).size(18.0).color(lives_col));
                }
                ui.label(RichText::new(format!("{} gold", g.gold)).family(bold()).size(18.0).color(GOLD));
                if let Some(j) = g.journal() {
                    ui.label(RichText::new(format!("{} pts",j.points().total())).family(bold()).size(16.0).color(INFO));
                }
                crate::rivals::rank_line(ui, &st.race, sim, sim.time);
            });
            if g.playback.is_some() {
                small(ui, format!("Replay  ·  {}", facet_core::game::clock_text(g.stats.clock as f32)), INFO);
            }
            if let Some(line) = crate::arcade::comparison(g) { small(ui, line, INFO); }
            let bare = match &st.bare_len {
                Some((name, n)) if *name == g.map.name => *n,
                _ => {
                    let n = g.bare_route_len();
                    st.bare_len = Some((g.map.name.clone(), n));
                    n
                }
            };
            let mut mode = format!("{} · {}", g.bal.difficulties[g.diff].name, g.map.name);
            if let Some(e) = &g.expedition {
                mode = format!("{}/4 · {} · {}", e.path.len(), e.current().name(), g.map.name);
                if g.wave == 4 && matches!(g.phase, Phase::Build | Phase::Choose) && g.journal().is_some() {
                    small(ui, if e.current() == facet_core::game::expedition::Encounter::Boss {
                        "Hydra · Broods at 67% and 33% HP"
                    } else { "Juggernaut · Slow it below half HP" }, RECIPE);
                }
                if g.twin_ready() && matches!(g.phase, Phase::Build | Phase::Choose) {
                    small(ui, "Twin Prism · Keep an extra gem this wave", RECIPE);
                }
            }
            if g.draft { mode.push_str(" · Draft"); }
            if g.contest == Contest::LastStanding && g.run_seed.is_some() {
                let next = g.length + 5 * (g.pressure(g.wave) + 1);
                mode.push_str(&format!(" · Harder W{next}"));
            } else if g.endless {
                mode.push_str(" · Endless");
            }
            if sim.daily.is_some() {
                mode = format!("Daily · {mode}");
            }
            ui.horizontal(|ui| {
                crate::rivals::race_clock(ui, sim);
                ui.label(RichText::new(mode).size(13.0).color(diff_color(g.diff)));
                let ratio = g.route.len() as f32 / bare.max(1) as f32;
                let path = if view.width() < 700.0 && g.contest == Contest::Race {
                    format!("Path {}", g.route.len())
                } else {
                    format!("·  Path {} ({:.1}×)", g.route.len(), ratio)
                };
                ui.label(RichText::new(path).size(13.0).color(TEXT)).on_hover_text(format!(
                    "The enemies' path is {} cells long: {:.1}× the shortest it could be on this map ({} cells). Every gem and rock can make it longer.",
                    g.route.len(),
                    ratio,
                    bare
                ));
                if !g.mutators.is_empty() {
                    let names: Vec<&str> = g.mutators.iter().map(|m| m.name()).collect();
                    ui.label(RichText::new(names.join(" · ")).size(12.5).color(INFO))
                        .on_hover_text(g.mutators.iter().map(|m| format!("{}: {}", m.name(), m.desc())).collect::<Vec<_>>().join("\n"));
                }
            });
            if g.phase == Phase::Wave && !strip {
                ui.label(enemies());
            }
            if !sim.rivals.is_empty() && !hh {
                scoreboard(ui, sim, st, clicked);
            }
        });
    });

    // Speed and pause.
    let speed = egui::Area::new("speed".into()).pivot(Align2::RIGHT_TOP).fixed_pos(Pos2::new(view.max.x - 12.0, view.min.y + inset)).show(ctx, |ui| {
        card.show(ui, |ui| {
            // Handheld: one speed button (tap to step through the speeds) to leave room for
            // the wave card.
            if hh {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let on = !st.paused;
                    let speed = if st.powers_menu && sim.save.settings.slow_power_menu { 1 } else { st.speed };
                    let label = format!("{{|LT}} {speed}× {{|RT}}");
                    let r = glyph::button(ui, &label, 15.0, V2::new(if pad::active() { 92.0 } else { 44.0 }, 28.0), true, None, Some(if on { Color32::from_rgb(70, 58, 36) } else { STONE }), Some(if on { GOLD } else { TEXT }));
                    if r.on_hover_text("Game speed").nav_clicked() {
                        st.speed = if st.speed >= crate::MAX_SPEED { 1 } else { st.speed * 2 };
                        st.paused = false;
                        *clicked = true;
                    }
                    let b = egui::Button::new(RichText::new(if st.paused { "Play" } else { "Pause" }).size(15.0).color(if st.paused { GOLD } else { TEXT }))
                        .min_size(V2::new(58.0, 28.0))
                        .fill(if st.paused { Color32::from_rgb(70, 58, 36) } else { STONE });
                    if ui.add(b).on_hover_ui(|ui| glyph::rich(ui, "Pause  {Space|Down}", 14.0, TEXT)).nav_clicked() {
                        st.paused = !st.paused;
                        *clicked = true;
                    }
                });
                if strip && g.phase == Phase::Wave {
                    ui.label(enemies());
                }
                if crate::race_building(g, !sim.rivals.is_empty()) {
                    ui.label(RichText::new("Race: building at 1×").size(12.5).color(DIM));
                }
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (sp, key) in crate::SPEEDS {
                    let label = format!("{sp}×");
                    let on = st.speed == sp && !st.paused;
                    let b = egui::Button::new(RichText::new(&label).size(15.0).color(if on { GOLD } else { TEXT }))
                        .min_size(V2::new(40.0, 28.0))
                        .fill(if on { Color32::from_rgb(70, 58, 36) } else { STONE });
                    let tip = format!("Game speed {label}  {{{key}|LT}}{{|RT}}");
                    if ui.add(b).on_hover_ui(|ui| glyph::rich(ui, &tip, 14.0, TEXT)).nav_clicked() {
                        st.speed = sp;
                        st.paused = false;
                        *clicked = true;
                    }
                }
                let b = egui::Button::new(RichText::new(if st.paused { "Play" } else { "Pause" }).size(15.0).color(if st.paused { GOLD } else { TEXT }))
                    .min_size(V2::new(58.0, 28.0))
                    .fill(if st.paused { Color32::from_rgb(70, 58, 36) } else { STONE });
                if ui.add(b).on_hover_ui(|ui| glyph::rich(ui, "Pause  {Space|Down}", 14.0, TEXT)).nav_clicked() {
                    st.paused = !st.paused;
                    *clicked = true;
                }
            });
            if crate::race_building(g, !sim.rivals.is_empty()) {
                ui.label(RichText::new("Race: building runs at 1×").size(12.5).color(DIM))
                    .on_hover_text("The race clock is shared, and placing gems takes real time, so while you build it always runs at normal speed. Your speed setting applies to waves.");
            }
        });
    });
    if strip {
        let top = wave.response.rect.bottom().max(speed.response.rect.bottom()) + 3.0;
        let pos = Pos2::new(view.left() + 12.0, top);
        egui::Area::new("race_strip".into()).fixed_pos(pos).show(ctx, |ui| {
            let rows = race::standings("You", g, &sim.rivals);
            let (bar, _) = ui.allocate_exact_size(V2::new(view.width() - 24.0, 23.0), Sense::hover());
            let width = bar.width() / rows.len() as f32;
            // Allow for a long name and two digits of lives, even with five rivals.
            let size = (width / 9.1).clamp(10.0, 14.0);
            let p = ui.painter();
            p.rect_filled(bar, CornerRadius::same(4), card.fill);
            p.rect_stroke(bar, CornerRadius::same(4), card.stroke, StrokeKind::Inside);
            for (rank, row) in rows.iter().enumerate() {
                let left = bar.left() + width * rank as f32;
                let cell = Rect::from_min_size(Pos2::new(left, bar.top()), V2::new(width, bar.height()));
                if rank > 0 {
                    p.vline(left, bar.top() + 4.0..=bar.bottom() - 4.0, card.stroke);
                }
                let k = rival_index(sim, row);
                let (name_col, col) = standing_colors(sim, st, row, k);
                let active = k.is_some() || sim.watch.is_some();
                let resp = ui.interact(cell, ui.id().with(&row.name), if active { Sense::click() } else { Sense::hover() });
                if active && (resp.hovered() || sim.watch == k) {
                    p.rect_filled(cell.shrink(1.0), CornerRadius::same(3), alpha(INFO, 0.13));
                }
                let label = format!("{}. {}", row.place, row.name);
                let value = match row.status.lives {
                    _ if row.status.out => "Out".into(),
                    1 => "1 life".into(),
                    n => format!("{n} lives"),
                };
                let name = p.layout_no_wrap(label, FontId::new(size, bold()), name_col);
                let score = p.layout_no_wrap(value, FontId::proportional(size - 1.0), col);
                let mut x = cell.center().x - (name.size().x + score.size().x + 6.0) * 0.5;
                for text in [name, score] {
                    let pos = Pos2::new(x, cell.center().y - text.size().y * 0.5);
                    x += text.size().x + 6.0;
                    p.galley(pos, text, TEXT);
                }
                watch_link(resp, sim, st, row, k, clicked);
            }
        });
    }
}

fn rival_index(sim: &Sim, row: &race::Standing) -> Option<usize> {
    if row.player { None } else { sim.rivals.iter().position(|r| r.name == row.name) }
}

fn standing_colors(sim: &Sim, st: &UiState, s: &race::Standing, k: Option<usize>) -> (Color32, Color32) {
    let hurt = st.race.flash.get(&s.name).map_or(0.0, |&at| (1.0 - (sim.time - at) / 2.0).max(0.0));
    let base = if s.player { GOLD } else if s.status.out { alpha(DIM, 0.8) } else { TEXT };
    let col = lerp32(base, BAD, hurt);
    let name_col = match s.skill {
        _ if k.is_some() && sim.watch == k => INFO,
        Some(sk) if !s.status.out => lerp32(skill_color(sk), BAD, hurt),
        _ => col,
    };
    (name_col, col)
}

/// The live strip and full standings both let you tap a rival to watch, or yourself to return.
fn watch_link(resp: egui::Response, sim: &Sim, st: &mut UiState, s: &race::Standing, k: Option<usize>, clicked: &mut bool) {
    if k.is_none() && sim.watch.is_none() {
        return;
    }
    let skill = s.skill.map(|sk| format!("{} ({})\n", sk.name(), race::skill_blurb(sk))).unwrap_or_default();
    let back = k.is_none() || k == sim.watch;
    let tip = format!("{skill}{}", if back { "Back to your board  {Esc|B}" } else { "Watch this board  {O|L3}" });
    if resp.on_hover_ui(|ui| glyph::rich(ui, &tip, 14.0, TEXT)).clicked() {
        st.watch_req = Some(if back { None } else { k });
        *clicked = true;
    }
}

/// Full standings in the desktop HUD and handheld Rivals tab.
fn scoreboard(ui: &mut egui::Ui, sim: &Sim, st: &mut UiState, clicked: &mut bool) {
    ui.add_space(2.0);
    ui.separator();
    let rows = race::standings("You", &sim.game, &sim.rivals);
    egui::Grid::new("race_board").num_columns(4).spacing(V2::new(12.0, 3.0)).show(ui, |ui| {
        for s in &rows {
            let k = rival_index(sim, s);
            let state = if s.status.out {
                format!("Out, wave {}", s.status.wave)
            } else if let (Contest::Race, Some(time)) = (sim.game.contest, s.status.time) {
                format!("Done {}", facet_core::game::clock_text(time))
            } else if s.status.won && !sim.game.endless && sim.game.contest != Contest::LastStanding {
                "Finished".to_string()
            } else if s.status.fighting {
                format!("Wave {}", s.status.wave)
            } else {
                if sim.game.contest == Contest::Race { format!("Building {}", s.status.wave) } else { format!("Ready for {}", s.status.wave) }
            };
            let (name_col, col) = standing_colors(sim, st, s, k);
            let peeking = k.is_some() && sim.watch == k;
            ui.label(RichText::new(format!("{}.", s.place)).size(14.0).color(DIM));
            let name = RichText::new(&s.name).size(14.0).family(bold()).color(name_col);
            let watching = sim.watch.is_some();
            let resp = ui.add(egui::Label::new(if peeking { name.underline() } else { name }).sense(if k.is_some() || watching { Sense::click() } else { Sense::hover() }));
            ui.label(RichText::new(format!("{} lives", s.status.lives)).size(14.0).color(col));
            ui.label(RichText::new(state).size(13.0).color(DIM));
            ui.end_row();
            watch_link(resp, sim, st, s, k, clicked);
        }
    });
}

/// Watching a rival's board: a blue frame around the view, a name tag at the top and a bar
/// at the bottom (in place of the gem tray) to move between boards. Your own run carries on
/// meanwhile; the bar says when it's waiting for you.
fn watch_frame(ctx: &egui::Context, sim: &Sim, st: &mut UiState, view: Rect, t: f32, clicked: &mut bool) {
    let Some(r) = sim.watched() else { return };
    let k = sim.watch.unwrap_or(0);
    let s = r.status();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "watch_frame".into()));
    // The frame: a solid edge fading inwards.
    for (inset, w, a) in [(2.0, 4.0, 0.95), (7.0, 6.0, 0.22), (14.0, 8.0, 0.08)] {
        p.rect_stroke(view.shrink(inset), CornerRadius::ZERO, Stroke::new(w, alpha(INFO, a)), StrokeKind::Middle);
    }
    // Name tag hanging from the top edge.
    let title = format!("{}'s board", r.name);
    let font = FontId::new(22.0, heading());
    let tw = ctx.fonts_mut(|f| f.layout_no_wrap(title.clone(), font.clone(), INFO).size().x);
    let tag = Rect::from_min_size(Pos2::new(view.center().x - tw / 2.0 - 22.0, view.min.y), V2::new(tw + 44.0, 52.0));
    p.rect_filled(tag, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Color32::from_rgba_unmultiplied(10, 22, 34, 235));
    p.rect_stroke(tag, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Stroke::new(1.5, INFO), StrokeKind::Inside);
    p.text(Pos2::new(tag.center().x, tag.min.y + 6.0), Align2::CENTER_TOP, "WATCHING", FontId::new(11.0, bold()), alpha(INFO, 0.8));
    p.text(Pos2::new(tag.center().x, tag.max.y - 6.0), Align2::CENTER_BOTTOM, &title, font, INFO);

    nav::group(ctx, Group::None);
    let card = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(10, 18, 26, 235))
        .inner_margin(Margin::symmetric(16, 10))
        .stroke(Stroke::new(1.5, alpha(INFO, 0.7)))
        .corner_radius(CornerRadius::same(5));
    let many = sim.rivals.len() > 1;
    egui::Area::new("watch_bar".into()).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(view.center().x, view.max.y - 16.0)).show(ctx, |ui| {
        card.show(ui, |ui| {
            ui.set_min_width(440.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&r.name).family(heading()).size(20.0).color(INFO));
                let state = if s.out {
                    format!("Out on wave {}", s.wave)
                } else if s.won && !r.game().is_some_and(|g| g.endless) {
                    "Cleared every wave".to_string()
                } else if s.fighting {
                    format!("Fighting wave {}", s.wave)
                } else {
                    format!("Building for wave {}", s.wave)
                };
                ui.label(RichText::new(format!("{state}  ·  {} lives  ·  {} kills", s.lives, s.kills)).size(15.0).color(TEXT));
            });
            // Your own run, in a line, when it needs you.
            let g = &sim.game;
            let mine = match g.phase {
                Phase::Build | Phase::Choose => Some(("Your gems are waiting to be placed.", GOLD)),
                Phase::Wave if g.lives <= 5 => Some(("Your lives are running low!", BAD)),
                Phase::GameOver | Phase::Victory => Some(("Your run is over: your results are on your board.", DIM)),
                _ => None,
            };
            if let Some((text, col)) = mine {
                let a = if col == GOLD { 0.75 + 0.25 * (t * 4.0).sin() } else { 1.0 };
                ui.label(RichText::new(text).size(14.0).family(bold()).color(alpha(col, a)));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = if many { 140.0 } else { 210.0 };
                let btn = |ui: &mut egui::Ui, label: &str, tint: Color32| {
                    let stroke = Stroke::new(1.2, alpha(tint, 0.85));
                    glyph::button(ui, label, 15.0, V2::new(w, 30.0), true, Some(stroke), None, None).nav_clicked()
                };
                let n = sim.rivals.len();
                if many && btn(ui, "‹ Previous", INFO) {
                    st.watch_req = Some(Some((k + n - 1) % n));
                    *clicked = true;
                }
                if btn(ui, "Your board  {Esc|B}", GOLD) {
                    st.watch_req = Some(None);
                    *clicked = true;
                }
                if many && btn(ui, "Next ›  {O|L3}", INFO) {
                    st.watch_req = Some(Some((k + 1) % n));
                    *clicked = true;
                }
            });
        });
    });
}

/// The highlighted offer is only consumed after a legal placement.
fn draft_tray(ui: &mut egui::Ui, g: &mut Game, offers: &[(usize, usize); 3], tracked: &[(Ing, Option<usize>)], width: f32, pad: bool, clicked: &mut bool) {
    let links = g.draft_links(offers);
    let w = ((width - 78.0) / 3.0).clamp(90.0, 182.0);
    let compact = w < 154.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Draft {}/{}", g.placed.len()+1, g.bal.gems_per_round)).family(bold()).size(15.0).color(GOLD));
        for &i in &g.placed {
            if let Some(t) = g.tower(i) {
                tower_icon(ui, g, t, 19.0);
            }
        }
        let hint = if pad { "{p:LB} {p:RB} Pick    {p:A} Place" } else { "Click or {k:Tab} to pick · Place on the board" };
        glyph::rich(ui, hint, 13.0, TEXT);
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (k, &(gem, tier)) in offers.iter().enumerate() {
            let t = Tower::new(Kind::Gem(gem),tier,true);
            let ing = Ing::Gem(gem,tier);
            let pinned = tracked.iter().any(|&(need, at)| need == ing && at.is_none());
            let pair = g.placed.iter().any(|&i| g.tower(i).is_some_and(|tower| g.ing_of(tower) == ing)) && tier < g.bal.max_tier();
            let (tag, color) = match links[k] {
                Some((_, 1)) if pinned => ("Pinned · completes", GOOD),
                Some((_, 1)) => ("Completes recipe", GOOD),
                _ if pinned => ("Pinned ingredient", RECIPE),
                _ if pair => ("Combine", INFO),
                Some((r, 2)) => (g.bal.specials[r].name.as_str(), RECIPE),
                _ => ("", DIM),
            };
            let (r, resp) = ui.allocate_exact_size(V2::new(w, if compact { 77.0 } else { 64.0 }), Sense::click());
            if resp.clicked() {
                g.draft_pick = k;
                *clicked = true;
            }
            let picked = g.draft_pick == k;
            let p = ui.painter();
            let fill = if picked { Color32::from_rgb(57,45,25) } else { Color32::from_rgb(22,20,18) };
            let rim = if picked { GOLD } else if resp.hovered() { TEXT } else { alpha(color, 0.55) };
            p.rect_filled(r, CornerRadius::same(5), fill);
            p.rect_stroke(r, CornerRadius::same(5), Stroke::new(if picked { 2.5 } else { 1.0 }, rim), StrokeKind::Inside);
            let icon = if compact { Pos2::new(r.center().x,r.top()+17.0) } else { Pos2::new(r.left()+22.0, r.center().y) };
            gem_icon(p, icon, if compact { 14.0 } else { 17.0 }, g, t.kind, tier);
            let x = if compact { r.center().x } else { r.center().x+16.0 };
            let y = r.bottom()-if tag.is_empty() { 24.0 } else { 33.0 };
            p.text(Pos2::new(x,y), Align2::CENTER_CENTER, g.ing_name(ing), FontId::new(13.0,bold()), if picked { GOLD } else { TEXT });
            p.text(Pos2::new(x,y+17.0), Align2::CENTER_CENTER, tag, FontId::proportional(12.0), color);
            let s = g.stats(&t);
            let mut tip = format!("{} · Dmg {:.0} · Range {:.1} · {:.1}s", g.ing_name(ing), s.damage, s.range, s.cooldown);
            if let Some((id,n)) = links[k] {
                tip.push_str(&format!("\n{} · {} more after this pick", g.bal.specials[id].name,n-1));
            }
            resp.on_hover_text(tip);
        }
    });
}

/// This round's gems and the keep / combine actions at the bottom of the board.
fn tray(ctx: &egui::Context, g: &mut Game, st: &mut UiState, view: Rect, t: f32, hh: bool, clicked: &mut bool) {
    st.tray_hover = None;
    st.tray_top = None;
    if !matches!(g.phase, Phase::Build | Phase::Choose) {
        return;
    }
    nav::group(ctx, Group::None);
    let padded = pad::active();
    let ready = if g.phase == Phase::Choose { g.available_recipes() } else { Vec::new() };
    let tracked = g.pinned.map(|r| g.recipe_slots(r)).unwrap_or_default();
    let card = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(12, 11, 10, 225))
        .inner_margin(Margin::symmetric(14, if hh { 5 } else { 9 }))
        .stroke(Stroke::new(1.0, alpha(GOLD, 0.4)))
        .corner_radius(CornerRadius::same(5));
    let tray = egui::Area::new("tray".into()).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(view.center().x, view.max.y - 12.0)).show(ctx, |ui| {
        card.show(ui, |ui| {
            if let Some(offers) = g.draft_offers() {
                draft_tray(ui, g, &offers, &tracked, view.width(), padded, clicked);
                return;
            }
            // What to do now.
            let hint_text = match g.phase {
                Phase::Build if g.no_room && g.placed.is_empty() => "No room for new gems. Remove rocks to make space, or start the wave.".to_string(),
                Phase::Build if st.marked.is_some() && !padded => "Click the marked cell again to place the gem there.".to_string(),
                Phase::Build if g.puzzle.is_some() => {
                    let p = g.puzzle.unwrap();
                    format!("Place {} {} next. Keep one gem or forge.", g.bal.tier_names[p.tier], g.bal.gems[p.gems[g.placed.len()]].name)
                }
                Phase::Build => format!("Place {} more gem{}. Each gem is also a wall: shape the maze!", g.bal.gems_per_round - g.placed.len(), if g.bal.gems_per_round - g.placed.len() == 1 { "" } else { "s" }),
                _ if padded => "Compare gems with {p:LB} {p:RB}. Unused gems become rocks.".to_string(),
                _ => "Pick a gem (here, on the board, or {k:Tab}), then keep it. The others turn to rock.".to_string(),
            };
            let hint_col = if st.marked.is_some() && g.phase == Phase::Build { GOLD } else { TEXT };
            if !hh || !padded {
                glyph::rich(ui, &hint_text, 14.5, hint_col);
                ui.add_space(2.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for k in 0..g.bal.gems_per_round {
                    let cell = g.placed.get(k).copied();
                    let tw = cell.and_then(|i| g.tower(i)).cloned();
                    let sense = if tw.is_some() { Sense::click() } else { Sense::hover() };
                    let (r, resp) = ui.allocate_exact_size(if hh { V2::new(52.0, 58.0) } else { V2::new(58.0, 68.0) }, sense);
                    let sel = cell.is_some() && g.selected == cell;
                    let hovered = resp.hovered() && tw.is_some();
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(4), if sel { Color32::from_rgb(52, 44, 30) } else { Color32::from_rgb(16, 15, 13) });
                    // Any matching duplicate may serve as the forge location.
                    let ingredient = tw.as_ref().is_some_and(|t| ready.iter().any(|(id, _)| g.bal.recipes[*id].contains(&g.ing_of(t))));
                    if ingredient || cell.is_some_and(|i| tracked.iter().any(|(_, at)| *at == Some(i))) {
                        p.rect_stroke(r.shrink(3.5), CornerRadius::same(3), Stroke::new(2.0, RECIPE), StrokeKind::Inside);
                    }
                    let border = if sel { Stroke::new(2.0, GOLD) } else if hovered { Stroke::new(1.5, alpha(GOLD, 0.8)) } else { Stroke::new(1.0, alpha(GOLD, 0.3)) };
                    p.rect_stroke(r, CornerRadius::same(4), border, StrokeKind::Inside);
                    match &tw {
                        Some(t) => {
                            gem_icon(p, r.center() - V2::new(0.0, 8.0), if hh { 16.0 } else { 19.0 }, g, t.kind, t.rank);
                            quality_pips(p, Pos2::new(r.center().x, r.max.y - 10.0), t.rank, g.bal.max_tier(), 8.5);
                        }
                        None if g.puzzle.is_some() => {
                            let puzzle = g.puzzle.unwrap();
                            let kind = Kind::Gem(puzzle.gems[k]);
                            let next = k == g.placed.len();
                            if next { p.rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0, GOLD), StrokeKind::Inside); }
                            resp.clone().on_hover_text(format!("{} {}", g.bal.tier_names[puzzle.tier], g.bal.gems[puzzle.gems[k]].name));
                            gem_icon(p, r.center() - V2::new(0.0, 8.0), if next { 16.0 } else { 12.0 }, g, kind, puzzle.tier);
                            let label = if next { "Next".to_string() } else { format!("#{}", k + 1) };
                            p.text(Pos2::new(r.center().x, r.max.y - 10.0), Align2::CENTER_CENTER, label, FontId::new(13.0, bold()), if next { GOLD } else { DIM });
                        }
                        None => {
                            p.text(r.center(), Align2::CENTER_CENTER, "?", FontId::new(20.0, heading()), DIM);
                        }
                    }
                    if let (Some(i), Some(t)) = (cell, &tw) {
                        if hovered {
                            st.tray_hover = Some(i);
                        }
                        let s = g.stats(t);
                        let resp = resp.on_hover_text(format!("{}\nDmg {:.0} · Range {:.1} · {:.1}s{}", g.tower_name(t), s.damage, s.range, s.cooldown, {
                            let fx = effects_text(&s);
                            if fx.is_empty() { String::new() } else { format!("\n{fx}") }
                        }));
                        if resp.clicked() {
                            g.selected = Some(i);
                            *clicked = true;
                        }
                    }
                }
                // Keep / combine (choosing), or skip a round with no room.
                if g.phase == Phase::Choose {
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let sel_fresh = g.selected.filter(|&i| g.tower(i).is_some_and(|t| t.fresh));
                        if padded {
                            if hh {
                                glyph::rich(ui, "Compare  {p:LB} {p:RB}", 14.0, TEXT);
                            }
                            if button_tip(ui, "Gem actions  {p:X}", sel_fresh.is_some(), GOLD, clicked, "Keep, combine or forge the selected gem.") {
                                st.forge_menu = sel_fresh.map(|i| (i, ForgeMenu::All));
                            }
                            return;
                        }
                        if button_tip(ui, "Keep  {K|X}", sel_fresh.is_some(), GOLD, clicked, "Keep the selected new gem. The other new gems turn into rocks.") {
                            g.keep(false);
                        }
                        let steps = sel_fresh.map_or(0, |i| g.combine_steps(i));
                        // (On a controller, X opens the menu with Keep, Combine and any forges.)
                        let keys = "{C|X}";
                        let label = match sel_fresh {
                            Some(i) if steps > 0 => {
                                let tw = g.tower(i).unwrap();
                                format!("{} → {}  {keys}", if steps == 2 { "Four of a kind" } else { "Combine" }, g.bal.tier_names[tw.rank + steps])
                            }
                            _ => "Combine (needs a pair)".into(),
                        };
                        if button_tip(ui, &label, steps > 0, GOLD, clicked, "Two matching new gems (same type and quality) make one gem a quality higher. Four of a kind jumps two.") {
                            g.keep(true);
                        }
                    });
                } else if g.no_room && g.placed.is_empty() {
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        if button_tip(ui, "Start the wave", true, GOLD, clicked, "Skip placing gems this round.") {
                            g.skip_round();
                        }
                    });
                } else if hh && padded {
                    let left = g.bal.gems_per_round - g.placed.len();
                    ui.vertical(|ui| {
                        ui.set_width(163.0);
                        glyph::rich(ui, &format!("Place {left} more gem{}  {{p:A}}", if left == 1 { "" } else { "s" }), 14.5, GOLD);
                        if let Some(p) = g.puzzle {
                            let gem = p.gems[g.placed.len()];
                            small(ui, format!("{} {}", g.bal.tier_names[p.tier], g.bal.gems[gem].name), TEXT);
                        } else {
                            small(ui, "Bend the dotted path.", DIM);
                        }
                    });
                }
            });
        });
    });
    if hh {
        st.tray_top = Some(tray.response.rect.min.y);
        return;
    }
    let top = callouts(ctx, g, &st.forecast, &mut st.forge_menu, view, tray.response.rect.min.y - 8.0, t, clicked);
    st.tray_top = Some(top);
}

/// Emergency powers, bottom centre during a wave: name, price and key; greyed out (with the
/// reason) when they can't be used.
fn power_bar(ctx: &egui::Context, g: &mut Game, view: Rect, clicked: &mut bool) {
    use facet_core::game::Power;
    if g.phase != Phase::Wave {
        return;
    }
    let padded = pad::active();
    egui::Area::new("power_bar".into()).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(view.center().x, view.max.y - 14.0)).show(ctx, |ui| {
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(12, 11, 10, 215))
            .inner_margin(Margin::symmetric(10, 7))
            .stroke(Stroke::new(1.0, alpha(GOLD, 0.35)))
            .corner_radius(CornerRadius::same(5))
            .show(ui, |ui| {
                // Wraps onto two rows when the board view is narrow (handheld, big interface).
                ui.set_max_width(view.width() - 44.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if padded {
                        glyph::rich(ui, "{p:Y} Powers", 14.0, DIM);
                    }
                    for (k, p) in Power::ALL.into_iter().enumerate() {
                        let blocked = g.power_blocked(p);
                        let used = g.powers_used.get(k).copied().unwrap_or(false);
                        let col = c32(p.color());
                        let price = g.power_price(p);
                        let key = if padded { String::new() } else { format!("  {{{}|}}", k + 5) };
                        let label = if used { format!("{} (used)", p.name()) } else { format!("{} · {price}{key}", p.name()) };
                        let can = blocked.is_none();
                        let stroke = Stroke::new(1.3, alpha(col, if can { 0.9 } else { 0.25 }));
                        let w = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(14.0), TEXT).size().x + 30.0;
                        let resp = glyph::button(ui, &label, 14.0, V2::new(w, 30.0), can, Some(stroke), None, Some(if can { lerp32(col, Color32::WHITE, 0.35) } else { DIM }));
                        let tip = match blocked {
                            Some(why) => format!("{}\n{}\n{why}.", p.name(), p.desc()),
                            None => format!("{} ({price} gold)\n{}", p.name(), p.desc()),
                        };
                        if resp.on_hover_text(tip).clicked() && can {
                            g.use_power(p);
                            *clicked = true;
                        }
                    }
                });
            });
    });
}

fn coming_threat(g: &Game, fc: &crate::forecast::Forecaster) -> Option<facet_core::game::Forecast> {
    // A coming wave the board can't handle for a reason you can prepare for (detection,
    // anti-air), or one that would end the run: the nearest such wave.
    // Quiet for the first two build rounds: a new board can't answer far-off waves yet.
    let early = g.wave < 2 || !forecast_ready(g);
    (g.wave..g.wave + if g.puzzle.is_some() { 1 } else { crate::forecast::AHEAD }).filter(|_| !early).find_map(|w| {
        let (f, fresh) = fc.get(w)?;
        let prep = !matches!(f.gap, Some(facet_core::game::Gap::Damage) | None);
        (fresh && !f.timed_out && !f.safe() && (prep || f.lives >= g.lives)).then(|| f.clone())
    })
}

#[derive(Clone, Copy)]
pub(crate) enum ForgeMenu {
    All,
    Forges,
    Recipe(usize),
}

impl ForgeMenu {
    fn options(self, g: &Game, at: usize) -> Vec<ForgeOpt> {
        match self {
            Self::All => all_options(g, at),
            Self::Forges => forge_options(g, at),
            Self::Recipe(r) => g.recipe_ingredients(r, at).map_or_else(Vec::new, |_| vec![ForgeOpt::Forge(r)]),
        }
    }
}

/// Show every craftable special, including recipes sharing the same ingredient.
/// Tapping one previews that exact forge. Only confirmation consumes the ingredients.
fn ready_specials(ui: &mut egui::Ui, g: &mut Game, st: &mut UiState, ready: &[(usize, Vec<usize>)], clicked: &mut bool) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(Color32::from_rgb(47, 22, 46))
        .inner_margin(Margin::symmetric(9, 7))
        .stroke(Stroke::new(1.5, alpha(RECIPE, 0.9)))
        .corner_radius(CornerRadius::same(5))
        .show(ui, |ui| {
            ui.set_width(width - 21.0);
            let title = if ready.len() == 1 { "Special tower ready".into() } else { format!("{} special towers ready", ready.len()) };
            ui.label(RichText::new(title).family(bold()).size(16.0).color(RECIPE));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = V2::new(5.0, 4.0);
                for (r, cells) in ready {
                    let label = RichText::new(&g.bal.specials[*r].name).family(bold()).size(14.5).color(TEXT);
                    let b = egui::Button::new(label).fill(Color32::from_rgb(88, 40, 81))
                        .stroke(Stroke::new(1.0, alpha(RECIPE, 0.7))).min_size(V2::new(0.0, 26.0));
                    let ingredients = g.bal.recipes[*r].iter().map(|&ing| g.ing_name(ing)).collect::<Vec<_>>().join(" + ");
                    if ui.add(b).on_hover_text(ingredients).clicked() && st.forge_menu.is_none() {
                        let at = g.selected.filter(|&i| g.recipe_ingredients(*r, i).is_some()).unwrap_or(cells[0]);
                        g.selected = Some(at);
                        st.forge_menu = Some((at, ForgeMenu::Recipe(*r)));
                        *clicked = true;
                    }
                }
            });
            let hint = if pad::active() { "{p:Y} Find gem    {p:X} Actions" } else { "Click a name to preview the forge." };
            glyph::rich(ui, hint, 13.0, TEXT);
        });
    ui.add_space(3.0);
}

/// Keep the board clear on narrow screens. Y cycles through recipes and recuts.
fn handheld_reminders(ui: &mut egui::Ui, g: &mut Game, st: &mut UiState, show_recut: bool, clicked: &mut bool) {
    if let Some(cost) = g.luck_cost()
        && st.side_page == SidePage::Tower && g.phase == Phase::Build && g.placed.is_empty() && g.gold >= cost && !g.no_room
        && button_tip(ui, &format!("Upgrade quality ({cost} gold)  {{U|Up}}"), true, GOLD, clicked, "Improve the odds before placing this round’s gems.")
    {
        g.buy_luck();
    }
    if show_recut && let Some((r, i, _)) = g.recut_paths().into_iter().next() {
        let name = &g.bal.specials[r].name;
        let hint = if g.selected == Some(i) { "X" } else { "Y" };
        if button_tip(ui, &format!("Recut for {name}  {{|{hint}}}"), true, RECIPE, clicked, "Select the ingredient and show its actions.") {
            g.selected = Some(i);
            st.forge_menu = Some((i, ForgeMenu::All));
        }
    }
    if let Some(f) = coming_threat(g, &st.forecast) {
        small(ui, format!("Wave {} · {} · {}", f.wave + 1, g.wave_info(f.wave).name, outcome(&f, g.lives)), BAD);
    }
}

/// Reminders above the tray for things that are easy to miss: a gem quality upgrade you can
/// afford before placing this round's gems, and recipes ready to forge. Returns their top.
fn callouts(ctx: &egui::Context, g: &mut Game, fc: &crate::forecast::Forecaster, forge_req: &mut Option<(usize, ForgeMenu)>, view: Rect, bottom: f32, t: f32, clicked: &mut bool) -> f32 {
    let upgrade = match g.luck_cost() {
        Some(c) if g.phase == Phase::Build && g.placed.is_empty() && g.gold >= c && !g.no_room => Some(c),
        _ => None,
    };
    let ready = g.available_recipes();
    let threat = coming_threat(g, fc);
    // Nothing ready, but a recipe is a recut away.
    let cut = if ready.is_empty() && matches!(g.phase, Phase::Build | Phase::Choose) { g.recut_paths().into_iter().next() } else { None };
    if upgrade.is_none() && ready.is_empty() && threat.is_none() && cut.is_none() {
        return bottom + 8.0;
    }
    let pulse = 0.5 + 0.5 * (t * 4.0).sin();
    let card = |col: Color32| {
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(14, 12, 10, 235))
            .inner_margin(Margin::symmetric(12, 7))
            .stroke(Stroke::new(1.5 + pulse, alpha(col, 0.55 + 0.45 * pulse)))
            .corner_radius(CornerRadius::same(5))
    };
    let area = egui::Area::new("callouts".into()).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(view.center().x, bottom)).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if !ready.is_empty() {
            card(RECIPE).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(300.0);
                        let mut names: Vec<&str> = ready.iter().map(|(r, _)| g.bal.specials[*r].name.as_str()).collect();
                        names.dedup();
                        let more = names.len().saturating_sub(2);
                        names.truncate(2);
                        let mut title = format!("Recipe ready: {}", names.join(", "));
                        if more > 0 {
                            title.push_str(&format!(" +{more} more"));
                        }
                        ui.label(RichText::new(title).family(bold()).size(15.5).color(RECIPE));
                        let sel = g.selected.filter(|&i| g.tower(i).is_some());
                        let here = sel.is_some_and(|i| g.recipes_for(i).iter().any(|(_, ings)| ings.is_some()));
                        let combines_here = g.phase == Phase::Choose && sel.is_some_and(|i| g.tower(i).is_some_and(|t| t.fresh) && g.combine_steps(i) > 0);
                        let choices = sel.map_or(0, |i| forge_options(g, i).len());
                        let how = if !pad::active() {
                            "Forge the pink-ringed gems into a special tower."
                        } else if here && choices > 1 {
                            "Press {p:X} to choose what to make of it."
                        } else if here {
                            "Press {p:X} to forge it here."
                        } else if combines_here {
                            "Press {p:Y} to go to a pink-ringed gem, then {p:X} to forge it."
                        } else {
                            "Press {p:Y} to go to a pink-ringed gem, then {p:X} to forge it."
                        };
                        glyph::rich(ui, how, 13.0, TEXT);
                    });
                    if !pad::active()
                        && let Some((r, at)) = g.ready_forge()
                    {
                        ui.add_space(8.0);
                        let here = g.selected == Some(at);
                        let several = here && forge_options(g, at).iter().filter(|o| matches!(o, ForgeOpt::Forge(_))).count() > 1;
                        let label = if several {
                            "Forge…  {F|}".to_string()
                        } else if here {
                            format!("Forge {}  {{F|}}", g.bal.specials[r].name)
                        } else {
                            "Show me  {F|}".to_string()
                        };
                        let stroke = Stroke::new(1.5, alpha(RECIPE, 0.9));
                        // Wide enough for the longest special names ("Forge Philosopher's Stone").
                        let w = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(14.5), TEXT).size().x + 48.0;
                        if glyph::button(ui, &label, 14.5, V2::new(w.max(150.0), 30.0), true, Some(stroke), None, None).nav_clicked() {
                            if several {
                                *forge_req = Some((at, ForgeMenu::Forges));
                            } else if here {
                                g.forge(r, at);
                            } else {
                                g.selected = Some(at);
                            }
                            *clicked = true;
                        }
                    }
                });
            });
        }
        if let Some((r, at, steps)) = cut {
            card(RECIPE).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(300.0);
                        let from = g.tower(at).map(|t| g.tower_name(t)).unwrap_or_default();
                        let to = g.tower(at).map_or(0, |t| t.rank).saturating_sub(steps);
                        ui.label(RichText::new(format!("Recut for {}", g.bal.specials[r].name)).family(bold()).size(15.5).color(RECIPE));
                        let cost = steps as u32 * g.bal.recut_cost;
                        let what = format!("Your {from} → {} ({cost} gold)", g.bal.tier_names[to]);
                        let how = if !pad::active() {
                            format!("{what}. Select it and press {{k:Shift+L}}.")
                        } else if g.selected == Some(at) {
                            format!("{what}. Press {{p:X}} to recut it.")
                        } else {
                            format!("{what}. Press {{p:Y}} to go to it.")
                        };
                        glyph::rich(ui, &how, 13.0, TEXT);
                    });
                    if !pad::active() {
                        ui.add_space(8.0);
                        let here = g.selected == Some(at);
                        let label = if here { "Recut  {Shift+L|}" } else { "Show me" };
                        let stroke = Stroke::new(1.5, alpha(RECIPE, 0.9));
                        if glyph::button(ui, label, 14.5, V2::new(130.0, 30.0), true, Some(stroke), None, None).nav_clicked() {
                            if here {
                                g.recut(at);
                            } else {
                                g.selected = Some(at);
                            }
                            *clicked = true;
                        }
                    }
                });
            });
        }
        if let Some(f) = &threat {
            let wi = g.wave_info(f.wave);
            let col = if f.lives >= g.lives || f.lives >= 3 { BAD } else { GOLD };
            card(col).show(ui, |ui| {
                ui.set_max_width(520.0f32.min(view.width() - 50.0));
                let when = match f.wave - g.wave {
                    0 => "next".to_string(),
                    1 => "in 2 waves".to_string(),
                    k => format!("in {} waves", k + 1),
                };
                let head = forecast_head(g, f).0.replacen("Forecast: ", "", 1);
                ui.label(RichText::new(format!("Wave {} {} ({when}): {head}", f.wave + 1, wi.name)).family(bold()).size(15.5).color(col));
                if let Some(a) = forecast_advice(g, f) {
                    ui.label(RichText::new(a).size(13.0).color(TEXT));
                }
            });
        }
        if let Some(cost) = upgrade {
            card(GOLD).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("You can upgrade gem quality").family(bold()).size(15.5).color(GOLD));
                        ui.label(RichText::new("Do it before placing: this round's gems get the better odds.").size(13.0).color(TEXT));
                    });
                    ui.add_space(8.0);
                    let stroke = Stroke::new(1.5, alpha(GOLD, 0.9));
                    if glyph::button(ui, &format!("Upgrade ({cost} gold)  {{U|Up}}"), 14.5, V2::new(190.0, 30.0), true, Some(stroke), None, None).nav_clicked() {
                        g.buy_luck();
                        *clicked = true;
                    }
                });
            });
        }
    });
    area.response.rect.min.y
}

/// Handheld: the side panel's page tabs (tap, or the D-pad's left / right).
fn side_tabs(ui: &mut egui::Ui, st: &mut UiState, inner: f32, racing: bool, clicked: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let w = if racing { (inner - 12.0) / 3.0 } else { (inner - 6.0) / 2.0 };
        let tabs = [(SidePage::Tower, "{|Left} Tower"), (SidePage::Waves, if racing { "Run" } else { "Run {|Right}" }), (SidePage::Rivals, "Rivals {|Right}")];
        for (page, name) in tabs.into_iter().take(if racing { 3 } else { 2 }) {
            let on = st.side_page == page;
            let stroke = Stroke::new(if on { 1.5 } else { 1.0 }, alpha(GOLD, if on { 0.9 } else { 0.3 }));
            let fill = if on { Color32::from_rgb(70, 58, 36) } else { STONE };
            let r = glyph::button(ui, name, if racing { 14.0 } else { 16.0 }, V2::new(w, 32.0), true, Some(stroke), Some(fill), Some(if on { GOLD } else { DIM }));
            if r.clicked() {
                st.side_page = page;
                *clicked = true;
            }
        }
    });
    ui.add_space(2.0);
}

/// `compact`: the handheld layout (recipes this gem is only part of go on one line).
fn selected(ui: &mut egui::Ui, g: &mut Game, sel: usize, confirm: &mut Option<usize>, compact: bool, clicked: &mut bool) {
    if g.is_rock(sel) {
        section(ui, "Rock");
        small(ui, "Rocks are walls. Remove one to reshape your maze (between waves only).", DIM);
        let label = format!("Remove rock ({} gold)  {{X|X}}", g.rock_cost());
        if button_tip(ui, &label, g.can_remove_rock(sel), GOLD, clicked, "Rocks can only be removed between waves.") {
            *confirm = Some(sel);
        }
        return;
    }
    let Some(tw) = g.tower(sel).cloned() else { return };
    let def = g.def(tw.kind).clone();
    let col = c32(g.color(tw.kind));
    section(ui, if matches!(tw.kind, Kind::Special(_)) { "Special Tower" } else { "Selected" });
    let s = g.stats(&tw);
    ui.horizontal(|ui| {
        tower_icon(ui, g, &tw, 36.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(g.tower_name(&tw)).family(bold()).size(17.0).color(lerp32(col, Color32::WHITE, 0.3)));
            // Auras from nearby towers, times what this tower earns from road and kills.
            let bonus = (1.0 + g.aura_bonus(sel)) * g.earned_mult(sel) - 1.0;
            let dmg = if bonus > 0.005 { format!("Dmg {:.0} (+{:.0}%)", s.damage, bonus * 100.0) } else { format!("Dmg {:.0}", s.damage) };
            small(ui, format!("{dmg}    Range {:.1}    {:.1}s", s.range, s.cooldown), TEXT);
            small(ui, reach_text(g, sel, &s), DIM);
        });
    });
    if let Kind::Gem(_) = tw.kind {
        quality_row(ui, g, tw.rank);
    }
    let fx = effects_text(&s);
    if !fx.is_empty() {
        small(ui, fx, INFO);
    }
    small(ui, &def.detail, DIM);
    if !tw.fresh {
        small(ui, format!("Damage dealt {:.0}    Kills {}", tw.damage_dealt, tw.kills), DIM);
        // Targeting.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("Target").size(13.5).color(DIM)).on_hover_ui(|ui| glyph::rich(ui, "Which enemy in range this tower shoots at.  {T|X}", 14.0, TEXT));
            for m in Target::ALL {
                let on = tw.target == m;
                let b = egui::Button::new(RichText::new(m.name()).size(13.0).color(if on { GOLD } else { TEXT }))
                    .fill(if on { Color32::from_rgb(70, 58, 36) } else { STONE })
                    .stroke(Stroke::new(1.0, alpha(GOLD, if on { 0.9 } else { 0.3 })));
                if ui.add(b).on_hover_text(m.desc()).clicked() {
                    g.set_target(sel, m);
                    *clicked = true;
                }
            }
        });
    }
    let ended = matches!(g.phase, Phase::GameOver | Phase::Victory);
    match tw.kind {
        Kind::Special(_) => match g.special_upgrade_cost(sel) {
            Some(cost) => {
                // Levels past the third are Mastery: dearer, and each adds a little less.
                let next = tw.rank + 2;
                let gain = g.bal.special_level_mult[tw.rank + 1] / g.bal.special_level_mult[tw.rank];
                let what = if next > 3 { format!("Mastery Lv {next}") } else { format!("Upgrade to Lv {next}") };
                let label = format!("{what} ({cost} gold)  {{L|X}}");
                let tip = format!("×{gain:.2} damage, a little more range.{}", if next > 3 { " Mastery levels cost more and add less than the first three." } else { "" });
                if button_tip(ui, &label, g.gold >= cost && !ended, GOLD, clicked, &tip) {
                    g.upgrade_special(sel);
                }
            }
            None => {
                ui.label(RichText::new("Fully mastered").family(bold()).size(14.0).color(GOLD));
            }
        },
        Kind::Gem(_) if !tw.fresh => match g.refine_cost(sel) {
            Some(cost) => {
                let next = &g.bal.tier_names[tw.rank + 1];
                let gain = g.bal.tier_damage_mult[tw.rank + 1] / g.bal.tier_damage_mult[tw.rank];
                let label = format!("Refine to {next} ({cost} gold)  {{L|X}}");
                let tip = format!("Raise this gem one quality where it stands: ×{gain:.1} damage, a little more range. It no longer counts as {} in recipes.", g.tower_name(&tw));
                if button_tip(ui, &label, g.gold >= cost && !ended, GOLD, clicked, &tip) {
                    g.refine(sel);
                }
            }
            None if !g.bal.refine_costs.is_empty() => {
                ui.label(RichText::new("Highest quality").family(bold()).size(14.0).color(GOLD));
            }
            None => {}
        },
        Kind::Gem(_) => {}
    }
    if let (Kind::Gem(_), Some(cost)) = (tw.kind, g.recut_cost(sel)) {
        let lower = &g.bal.tier_names[tw.rank - 1];
        let pad_key = if g.refine_cost(sel).is_some() { "X" } else { "" };
        let label = format!("Recut to {lower} ({cost} gold)  {{Shift+L|{pad_key}}}");
        // Say so when this recut is the way to a recipe.
        let goal = g.recut_paths().into_iter().find(|p| p.1 == sel).map(|(r, _, steps)| (g.bal.specials[r].name.clone(), steps));
        let tip = match &goal {
            Some((name, 1)) => format!("Lower this gem one quality. That completes {name}!"),
            Some((name, n)) => format!("Lower this gem one quality. {n} recuts complete {name}."),
            None => "Lower this gem one quality, for a recipe that needs a lower one (at high gem quality, Rough and Cut gems rarely turn up). It deals less damage.".to_string(),
        };
        if button_tip(ui, &label, g.gold >= cost && !ended, if goal.is_some() { RECIPE } else { TEXT }, clicked, &tip) {
            g.recut(sel);
        }
    }
    let recipes = g.recipes_for(sel);
    if compact {
        let part: Vec<String> = recipes.iter().filter(|(_, ings)| ings.is_none()).map(|(r, _)| g.bal.specials[*r].name.clone()).collect();
        if !part.is_empty() {
            small(ui, format!("Part of: {}", part.join(" · ")), alpha(RECIPE, 0.8));
        }
    }
    for (r, ings) in recipes {
        if compact && ings.is_none() {
            continue;
        }
        let name = g.bal.specials[r].name.clone();
        let label = match ings {
            Some(_) => format!("Forge {name}!  {{F|X}}"),
            None => format!("Part of: {name}"),
        };
        let tip = if ings.is_some() { "Combine the ingredients into this special tower here." } else { "You don't own all the ingredients yet. See the Recipe Book (B)." };
        if button_tip(ui, &label, ings.is_some(), RECIPE, clicked, tip) {
            g.forge(r, sel);
        }
    }
}

fn book(ctx: &egui::Context, g: &mut Game, view: Rect, _t: f32, open: &mut bool, clicked: &mut bool) {
    let mut pinned = g.pinned;
    nav::group(ctx, Group::Modal);
    let w = (view.width() - 60.0).min(900.0);
    // Dim the board behind the book.
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, "book_dim".into())).rect_filled(view, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
    let frame = egui::Frame::new().fill(Color32::from_rgb(12, 10, 9)).inner_margin(Margin::same(22)).stroke(Stroke::new(1.5, alpha(GOLD, 0.6)));
    egui::Area::new("book".into())
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(view.center().x - w / 2.0, view.min.y + 30.0))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(w - 44.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Recipe Book").family(heading()).size(30.0).color(GOLD));
                    ui.add_space(16.0);
                    ui.label(RichText::new("Pin one recipe to track it. Green means owned.").size(14.0).color(DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glyph::button(ui, "Close  {B|B}", 14.0, V2::new(110.0, 28.0), true, None, None, None).nav_clicked() {
                            *open = false;
                            *clicked = true;
                        }
                    });
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(view.height() - 150.0).min_scrolled_height(view.height() - 150.0).show(ui, |ui| {
                    nav::scroll(ui);
                    // Regular specials first, then the ascended ones (data order keeps saves'
                    // indexes, so later additions would otherwise trail the ascended).
                    let mut order: Vec<(usize, &facet_core::data::TowerDef)> = g.bal.specials.iter().enumerate().collect();
                    order.sort_by_key(|(r, sp)| (sp.ascended, *r));
                    for (r, sp) in order {
                        let col = c32(rgb(sp.color));
                        let probe = Tower::new(Kind::Special(r), 0, false);
                        ui.separator();
                        ui.horizontal(|ui| {
                            let tracked = pinned == Some(r);
                            if ui.add(egui::Button::new(if tracked { "Unpin" } else { "Pin" }).selected(tracked).min_size(V2::new(62.0, 28.0))).nav_clicked() {
                                pinned = (!tracked).then_some(r);
                                *clicked = true;
                            }
                            tower_icon(ui, g, &probe, 40.0);
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(&sp.name).family(heading()).size(20.0).color(lerp32(col, Color32::WHITE, 0.2)));
                                    ui.add_space(14.0);
                                    for (ing, at) in g.recipe_slots(r) {
                                        let own = at.is_some();
                                        let gp = match ing {
                                            Ing::Gem(gem, tier) => Tower::new(Kind::Gem(gem), tier, false),
                                            Ing::Special(sp) => Tower::new(Kind::Special(sp), 0, false),
                                        };
                                        tower_icon(ui, g, &gp, 22.0);
                                        ui.label(RichText::new(g.ing_name(ing)).size(14.0).color(if own { GOOD } else { DIM }));
                                        ui.add_space(8.0);
                                    }
                                });
                                let s = g.stats(&probe);
                                small(ui, format!("Dmg {:.0}, Range {:.1}, {:.1}s.  {}", s.damage, s.range, s.cooldown, effects_text(&s)), TEXT);
                                small(ui, &sp.detail, DIM);
                            });
                        });
                    }
                });
            });
        });
    g.pinned = pinned;
}

#[allow(clippy::too_many_arguments)]
fn overlay(
    ctx: &egui::Context,
    g: &Game,
    st: &UiState,
    view: Rect,
    t: f32,
    cam: &Camera,
    ct: &GlobalTransform,
    ground: &dyn Fn(f32, f32) -> f32,
    show_bars: bool,
    show_floats: bool,
    own: bool,
    hh: bool,
) {
    // Background order: under every window, panel and tray, but still over the 3D view.
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "overlay".into()));
    let cx = view.center().x;
    let zoom = ctx.zoom_factor();
    let to_screen = |x: f32, y: f32, z: f32| cam.world_to_viewport(ct, bevy::math::Vec3::new(x, y, z)).ok().map(|v| Pos2::new(v.x, v.y) / zoom);

    // Mark the actual matching cells, including kept ingredients from earlier rounds.
    if own && let Some(r) = g.pinned && matches!(g.phase, Phase::Build | Phase::Choose) {
        for (_, at) in g.recipe_slots(r) {
            let Some(i) = at else { continue };
            let pos = g.center(i);
            if let Some(at) = to_screen(pos.x, ground(pos.x, pos.y) + 0.1, pos.y) && view.contains(at) {
                p.circle_stroke(at, 10.0, Stroke::new(3.0, alpha(Color32::BLACK, 0.65)));
                p.circle_stroke(at, 10.0, Stroke::new(1.6, RECIPE));
            }
        }
    }

    // Checkpoint markers so the order is easy to follow.
    let n = g.map.waypoints.len();
    for (k, wp) in g.map.waypoints.iter().enumerate() {
        let (x, z) = (wp.0 as f32 + 0.5, wp.1 as f32 + 0.5);
        let Some(sp) = to_screen(x, ground(x, z) + 1.1, z) else { continue };
        if !view.contains(sp) {
            continue;
        }
        let (label, col) = match k {
            0 => ("Start".to_string(), Color32::from_rgb(190, 140, 255)),
            _ if k == n - 1 => ("Exit".to_string(), BAD),
            _ => (k.to_string(), GOLD),
        };
        if k == n - 1 && own && g.phase == Phase::Wave && st.gate_flash > 0.0 {
            let pulse = (t * 3.0).fract();
            p.circle_stroke(sp, 25.0 + 16.0 * pulse, Stroke::new(3.0, alpha(BAD, 1.0 - pulse)));
        }
        let font = FontId::new(15.0, heading());
        let w = ctx.fonts_mut(|f| f.layout_no_wrap(label.clone(), font.clone(), col).size().x).max(12.0) + 12.0;
        let r = Rect::from_center_size(sp, V2::new(w, 22.0));
        p.rect_filled(r, CornerRadius::same(11), alpha(Color32::BLACK, 0.65));
        p.rect_stroke(r, CornerRadius::same(11), Stroke::new(1.2, alpha(col, 0.8)), StrokeKind::Inside);
        p.text(sp + V2::new(0.0, 1.0), Align2::CENTER_CENTER, label, font, col);
    }

    // Health bars for damaged enemies, drawn flat on screen so they stay steady.
    for c in g.creeps.iter().filter(|_| show_bars) {
        let shielded = c.max_shield > 0.0 && c.shield < c.max_shield;
        if c.boss || !c.visible() || (c.hp >= c.max_hp && !shielded) {
            continue;
        }
        let size = g.bal.waves.kinds[c.kind].size;
        let y = ground(c.pos.x, c.pos.y) + if c.air { 1.5 } else { 0.0 } + size * 2.75 + 0.25;
        let Some(sp) = to_screen(c.pos.x, y, c.pos.y) else { continue };
        if !view.contains(sp) {
            continue;
        }
        let w = 24.0 + size * 30.0;
        let f = (c.hp / c.max_hp).clamp(0.0, 1.0);
        let r = Rect::from_center_size(sp, V2::new(w, 5.0));
        p.rect_filled(r.expand(1.5), CornerRadius::same(1), alpha(Color32::BLACK, 0.8));
        let col = if f > 0.5 {
            Color32::from_rgb(90, 225, 80)
        } else if f > 0.25 {
            Color32::from_rgb(240, 190, 50)
        } else {
            Color32::from_rgb(240, 65, 50)
        };
        p.rect_filled(Rect::from_min_size(r.min, V2::new(w * f, 5.0)), CornerRadius::ZERO, col);
        if c.max_shield > 0.0 && c.shield > 0.0 {
            let sf = (c.shield / c.max_shield).clamp(0.0, 1.0);
            let sr = Rect::from_min_size(r.min - V2::new(0.0, 4.5), V2::new(w * sf, 3.0));
            p.rect_filled(sr, CornerRadius::ZERO, Color32::from_rgb(110, 180, 255));
        }
    }

    // Floating texts (gold, crits).
    for fx in g.fx.iter().filter(|_| show_floats) {
        if let FxKind::Text(pos, s) = &fx.kind {
            let k = (fx.t / fx.life).clamp(0.0, 1.0);
            if let Some(sp) = to_screen(pos.x, 1.0 + k * 0.8, pos.y) {
                let col = alpha(c32(fx.color), 1.0 - k);
                p.text(sp + V2::new(1.0, 1.0), Align2::CENTER_CENTER, s, FontId::new(15.0, bold()), alpha(Color32::BLACK, 1.0 - k));
                p.text(sp, Align2::CENTER_CENTER, s, FontId::new(15.0, bold()), col);
            }
        }
    }

    // Red flash at the edges when enemies get through.
    if st.vignette > 0.0 {
        for k in 0..6 {
            let inset = k as f32 * 6.0;
            let a = st.vignette * 0.5 * (1.0 - k as f32 / 6.0);
            p.rect_stroke(view.shrink(inset), CornerRadius::ZERO, Stroke::new(6.0, alpha(Color32::from_rgb(255, 30, 30), a)), StrokeKind::Inside);
        }
    }

    // Boss health bar.
    if !hh && let Some((label, f)) = boss_status(g) {
        let w = view.width() * 0.45;
        // Below the wave card on narrow views (handhelds, big interface sizes).
        let top = if view.width() < 900.0 { 135.0 } else { 100.0 };
        let r = Rect::from_min_size(Pos2::new(cx - w / 2.0, view.min.y + top), V2::new(w, 14.0));
        let title = p.layout_no_wrap(label, FontId::new(15.0, bold()), TEXT);
        let pos = Pos2::new(cx - title.size().x / 2.0, r.min.y - title.size().y - 4.0);
        p.rect_filled(Rect::from_min_size(pos, title.size()).expand(4.0), CornerRadius::same(3), alpha(Color32::BLACK, 0.8));
        p.galley(pos, title, TEXT);
        p.rect_filled(r.expand(2.0), CornerRadius::same(2), alpha(Color32::BLACK, 0.8));
        p.rect_filled(Rect::from_min_size(r.min, V2::new(w * f, 14.0)), CornerRadius::ZERO, Color32::from_rgb(190, 30, 25));
        p.rect_filled(Rect::from_min_size(r.min, V2::new(w * f, 5.0)), CornerRadius::ZERO, alpha(Color32::from_rgb(255, 110, 90), 0.6));
        p.rect_stroke(r.expand(2.0), CornerRadius::same(2), Stroke::new(1.5, GOLD), StrokeKind::Outside);
    }

    // Wave banner.
    if let Some((text, col, time)) = &st.banner {
        let a = (time / 0.3).min(1.0) * ((2.4 - time) / 0.6).clamp(0.0, 1.0);
        let y = view.min.y + view.height() * 0.28 - (1.0 - (time / 0.3).min(1.0)) * 20.0;
        let font = FontId::new(40.0, heading());
        let width = ctx.fonts_mut(|f| f.layout_no_wrap(text.clone(), font.clone(), *col).size().x) + 80.0;
        let r = Rect::from_center_size(Pos2::new(cx, y), V2::new(width, 64.0));
        p.rect_filled(r, CornerRadius::ZERO, alpha(Color32::BLACK, 0.6 * a));
        p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, alpha(GOLD, 0.7 * a)));
        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.5, alpha(GOLD, 0.7 * a)));
        p.text(Pos2::new(cx + 2.0, y + 3.0), Align2::CENTER_CENTER, text, font.clone(), alpha(Color32::BLACK, 0.6 * a));
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, text, font, alpha(*col, a));
    }

    // Short messages from the game ("Can't block the path!").
    if let Some((msg, mt)) = g.message.as_ref().filter(|_| own) {
        let a = mt.min(1.0);
        let font = FontId::new(17.0, bold());
        let width = ctx.fonts_mut(|f| f.layout_no_wrap(msg.clone(), font.clone(), TEXT).size().x);
        // Above the gem tray (and its reminders) while it's showing.
        let y = st.tray_top.map_or(view.max.y - 60.0, |top| top - 26.0);
        p.rect_filled(Rect::from_center_size(Pos2::new(cx, y), V2::new(width + 32.0, 34.0)), CornerRadius::same(3), alpha(Color32::BLACK, 0.7 * a));
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, msg, font, alpha(TEXT, a));
    }

    if st.paused {
        p.text(Pos2::new(cx, view.min.y + 160.0), Align2::CENTER_CENTER, "Paused", FontId::new(44.0, heading()), alpha(TEXT, 0.85));
    }

    let _ = t;
}

#[cfg(test)]
mod forge_tests {
    use super::*;
    use facet_core::data::{Balance, Ing, MapDef};
    use facet_core::game::{Kind, Occ, Tower};

    /// A gem that two ready recipes share offers both (the bug: Y and F took the first), and
    /// a new pair while choosing offers combining too.
    #[test]
    fn every_choice_is_offered() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        // Two recipes made only of gems that share an ingredient.
        let gems_only = |r: usize| bal.recipes[r].iter().all(|i| matches!(i, Ing::Gem(..)));
        let (a, b, shared) = (0..bal.recipes.len())
            .flat_map(|a| (a + 1..bal.recipes.len()).map(move |b| (a, b)))
            .filter(|&(a, b)| gems_only(a) && gems_only(b))
            .find_map(|(a, b)| bal.recipes[a].iter().find(|i| bal.recipes[b].contains(i)).map(|&i| (a, b, i)))
            .expect("two recipes share a gem");
        let mut g = Game::new(bal.clone(), map, 0);
        // Put every ingredient of both on free cells (the shared one once).
        let mut free = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty)).collect::<Vec<_>>().into_iter();
        let mut at = None;
        let mut wanted: Vec<Ing> = bal.recipes[a].clone();
        for i in &bal.recipes[b] {
            if *i != shared || !wanted.contains(i) {
                wanted.push(*i);
            }
        }
        for ing in wanted {
            let Ing::Gem(gem, rank) = ing else { unreachable!() };
            let c = free.next().unwrap();
            g.grid[c] = Occ::Tower(Tower::new(Kind::Gem(gem), rank, false));
            if ing == shared && at.is_none() {
                at = Some(c);
            }
        }
        let at = at.unwrap();
        let opts = forge_options(&g, at);
        assert!(opts.contains(&ForgeOpt::Forge(a)) && opts.contains(&ForgeOpt::Forge(b)), "{opts:?}");
        // Both names stay available with nothing selected. Each opens only its own confirmation.
        g.selected = None;
        let ready = g.available_recipes();
        for id in [a, b] {
            assert!(ready.iter().any(|(r, _)| *r == id));
            assert_eq!(ForgeMenu::Recipe(id).options(&g, at), [ForgeOpt::Forge(id)]);
        }
        assert_eq!(g.stats.forged, 0);
        // The controller's X menu: the forges first, then refine / recut / targeting.
        let all = all_options(&g, at);
        assert!(matches!(all[0], ForgeOpt::Forge(_)), "{all:?}");
        assert!(all.iter().any(|o| matches!(o, ForgeOpt::Target(_))));
        // Y only goes to them: the ready recipe is the first spot worth a look.
        let spots = attention_spots(&g);
        assert!(!spots.is_empty() && spots[0].1.contains("ready to forge"), "{spots:?}");
    }

    /// X on a rock offers its removal; on a new gem while choosing, Keep comes first, and
    /// nothing in the menu happens until it's picked.
    #[test]
    fn x_menu_contents() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut g = Game::new(bal, map, 0);
        let free: Vec<usize> = (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Empty)).take(2).collect();
        g.grid[free[0]] = Occ::Rock;
        assert_eq!(all_options(&g, free[0]), vec![ForgeOpt::RemoveRock(g.bal.rock_removal_cost)]);
        g.gold = 0;
        assert!(!option_ok(&g, free[0], ForgeOpt::RemoveRock(g.bal.rock_removal_cost)), "can't afford it: shown greyed out");
        // Play the round's placements, then the menu on a new gem.
        while g.phase == facet_core::game::Phase::Build {
            facet_core::bot::act_as(&mut g, facet_core::bot::Skill::Proficient, 0);
        }
        let fresh = g.placed[0];
        let opts = all_options(&g, fresh);
        assert_eq!(opts.first(), Some(&ForgeOpt::Keep), "{opts:?}");
        assert_eq!(g.phase, facet_core::game::Phase::Choose, "opening the menu changed nothing");
    }

    /// The help text and tips (menus.rs, forecast notes) name gems, specials and qualities by
    /// hand; renaming one in balance.json must fail here, not leave stale text.
    #[test]
    fn help_text_names_exist_in_data() {
        let (bal, _) = Balance::load();
        for g in ["Ruby", "Sapphire", "Emerald", "Topaz", "Amethyst", "Diamond"] {
            assert!(bal.gems.iter().any(|d| d.name == g), "gem {g}");
        }
        for s in ["Frostfire", "Ember Crown", "Inferno", "Obsidian Eye", "Wayfinder", "Bloodstone", "Skyreaver"] {
            assert!(bal.specials.iter().any(|d| d.name == s), "special {s}");
        }
        for q in ["Rough", "Cut", "Faceted", "Brilliant", "Radiant"] {
            assert!(bal.tier_names.iter().any(|n| n == q), "quality {q}");
        }
    }
}

#[cfg(test)]
mod new_run_tests {
    use super::*;

    #[test]
    fn draft_has_independent_records() {
        assert_eq!(contest_key("Classic".into(), false, false), "Classic");
        assert_eq!(contest_key("Classic".into(), false, true), "Classic · Draft");
        assert_eq!(contest_key("Classic".into(), true, true), "Classic · Draft · Last One Standing");
    }

    /// Left/right on an option row wraps at both ends, and a one-choice row stays put.
    #[test]
    fn choices_wrap() {
        assert_eq!(wrap_step(0, -1, 3), 2);
        assert_eq!(wrap_step(2, 1, 3), 0);
        assert_eq!(wrap_step(1, 1, 3), 2);
        assert_eq!(wrap_step(0, 1, 1), 0);
        assert_eq!(wrap_step(0, 1, 0), 0);
    }

    /// The summary names what will start: solo or against rivals, endless or a length.
    #[test]
    fn summary_text() {
        assert_eq!(run_summary("Maze", "Normal", Some(20), "Showdown", 0, &[]), "Maze · Normal · 20 waves · Solo · No mutators");
        assert_eq!(
            run_summary("Maze", "Hard", None, "Last One Standing", 2, &["Horde", "Haste"]),
            "Maze · Hard · Endless · Last One Standing vs 2 rivals · Horde, Haste"
        );
        assert!(run_summary("Maze", "Hard", Some(30), "Race", 1, &[]).contains("Race vs 1 rival ·"));
    }
}
