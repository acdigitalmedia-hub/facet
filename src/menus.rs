//! Menus and helpers layered over the game: pause menu, settings, how to play, first-game
//! tips, the rock-removal confirmation, board tooltips and the end-of-run summary.

use bevy_egui::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2 as V2};
use facet_core::race::{self, Outcome, Standing};
use facet_core::game::{Contest, Game, Kind, Occ, Phase};
use facet_core::save::{Quality, Settings};

use crate::nav::{self, Group, NavExt};
use crate::glyph;
use crate::pad;
use crate::ui::{alpha, bold, c32, diff_color, effects_text, heading, lerp32, small, tower_icon, BAD, DIM, GOLD, GOOD, INFO, RECIPE, TEXT};

/// Which menu page is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Pause,
    Settings,
    Help,
    Trophies,
    Bestiary,
    Mazes,
}

/// Something the menus ask the game to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    Restart,
    Replay,
    /// Back to the title (saving the run).
    Quit,
    /// Quit the game (saving the run).
    Exit,
    Endless,
    /// Keep this maze as the map's plan.
    KeepMaze,
    /// Open the maze planner.
    Plan,
}

pub(crate) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(14, 12, 10))
        .inner_margin(Margin::same(22))
        .stroke(Stroke::new(1.5, alpha(GOLD, 0.6)))
        .corner_radius(CornerRadius::same(4))
}

pub(crate) fn dim_behind(ctx: &egui::Context, area: Rect, id: &'static str) {
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id.into())).rect_filled(area, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 140));
}

pub(crate) fn big_button(ui: &mut egui::Ui, label: &str, w: f32, clicked: &mut bool) -> bool {
    let b = egui::Button::new(RichText::new(label).family(heading()).size(19.0)).min_size(V2::new(w, 38.0));
    let r = ui.add(b).nav_clicked();
    if r {
        *clicked = true;
    }
    r
}

/// The pause menu. Returns a request when a button asks for one.
/// `saves`: leaving keeps the run to continue later (not for editor playtests).
pub fn pause(ctx: &egui::Context, view: Rect, page: &mut Option<Page>, plan: bool, expedition: bool, saves: bool, clicked: &mut bool) -> Option<Request> {
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, view, "pause_dim");
    let mut req = None;
    egui::Area::new("pause".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(view.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(300.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Paused").family(heading()).size(34.0).color(GOLD));
                ui.add_space(10.0);
                let w = 260.0;
                if big_button(ui, "Resume", w, clicked) {
                    *page = None;
                }
                if plan && big_button(ui, "Plan Your Maze", w, clicked) {
                    req = Some(Request::Plan);
                }
                if big_button(ui, if expedition { "Restart Expedition" } else { "Restart" }, w, clicked) {
                    req = Some(Request::Restart);
                }
                if big_button(ui, "Settings", w, clicked) {
                    *page = Some(Page::Settings);
                }
                if big_button(ui, "How to Play", w, clicked) {
                    *page = Some(Page::Help);
                }
                if big_button(ui, "Bestiary", w, clicked) {
                    *page = Some(Page::Bestiary);
                }
                if big_button(ui, if saves { "Save & Quit to Title" } else { "Quit to Title" }, w, clicked) {
                    req = Some(Request::Quit);
                }
                if big_button(ui, if saves { "Save & Quit Game" } else { "Quit Game" }, w, clicked) {
                    req = Some(Request::Exit);
                }
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(V2::new(260.0, 20.0), Sense::hover());
                glyph::line(ui.painter(), r.center(), Align2::CENTER_CENTER, "Press {Esc|B} to resume", FontId::proportional(13.5), DIM);
            });
        });
    });
    req
}

/// The settings page. Returns true when the player closes it.
pub fn settings(ctx: &egui::Context, area: Rect, s: &mut Settings, music: &mut bool, sfx: &mut bool, clicked: &mut bool) -> bool {
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, area, "settings_dim");
    let mut close = false;
    egui::Area::new("settings".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Settings").family(heading()).size(30.0).color(GOLD));
            ui.add_space(6.0);
            let label = |ui: &mut egui::Ui, t: &str| {
                ui.add_sized(V2::new(150.0, 22.0), egui::Label::new(RichText::new(t).size(16.0)));
            };
            egui::Grid::new("settings_grid").num_columns(2).spacing(V2::new(12.0, 2.5)).show(ui, |ui| {
                label(ui, "Music");
                ui.horizontal(|ui| {
                    let r = ui.checkbox(music, "");
                    nav::toggle(&r, music);
                    let r = ui.add_enabled(*music, egui::Slider::new(&mut s.music_volume, 0.0..=1.0).show_value(false));
                    nav::slider(&r, &mut s.music_volume);
                });
                ui.end_row();
                label(ui, "Soundtrack");
                ui.horizontal(|ui| {
                    for (classic, name) in [(false, "Orchestral"), (true, "Classic")] {
                        if ui.selectable_label(s.classic_music == classic, RichText::new(name).size(15.0)).nav_clicked() {
                            s.classic_music = classic;
                            *clicked = true;
                        }
                    }
                })
                .response
                .on_hover_text("Orchestral: one melody through every map, wave and boss, played by an orchestra. Classic: the soundtrack Facet had before.");
                ui.end_row();
                label(ui, "Sound effects");
                ui.horizontal(|ui| {
                    let r = ui.checkbox(sfx, "");
                    nav::toggle(&r, sfx);
                    let r = ui.add_enabled(*sfx, egui::Slider::new(&mut s.sfx_volume, 0.0..=1.0).show_value(false));
                    nav::slider(&r, &mut s.sfx_volume);
                });
                ui.end_row();
                label(ui, "Surroundings");
                ui.horizontal(|ui| {
                    // In line with the sliders above, which have a box before them.
                    ui.add_space(ui.spacing().icon_width + ui.spacing().item_spacing.x + 4.0);
                    let r = ui.add_enabled(*sfx, egui::Slider::new(&mut s.surroundings_volume, 0.0..=1.0).show_value(false));
                    nav::slider(&r, &mut s.surroundings_volume);
                    r.on_hover_text("Birds, wind, water and embers around the board. Silent when sound effects are off.");
                });
                ui.end_row();
                label(ui, if pad::active() { "Fullscreen" } else { "Fullscreen  [F11]" });
                let r = ui.checkbox(&mut s.fullscreen, "");
                nav::toggle(&r, &mut s.fullscreen);
                ui.end_row();
                label(ui, "Graphics");
                ui.horizontal(|ui| {
                    for (q, name) in [(Quality::Low, "Low"), (Quality::Medium, "Medium"), (Quality::High, "High")] {
                        if ui.selectable_label(s.quality == q, RichText::new(name).size(15.0)).nav_clicked() {
                            s.quality = q;
                            *clicked = true;
                        }
                    }
                })
                .response
                .on_hover_text("Low: no shadows or glow. Medium: no anti-aliasing. High: everything.");
                ui.end_row();
                label(ui, "Interface size");
                ui.horizontal(|ui| {
                    // Handheld screens are small and dense: a bigger size there.
                    let sizes: &[(f32, &str)] = if crate::ui::handheld(s) { &[(1.0, "100%"), (1.15, "115%"), (1.3, "130%"), (1.45, "145%")] } else { &[(1.0, "100%"), (1.15, "115%"), (1.3, "130%")] };
                    let auto = s.ui_auto == Some(true);
                    let label = if crate::ui::handheld(s) {
                        format!("Auto ({:.0}%)", crate::ui::HANDHELD_SCALE * 100.0)
                    } else {
                        "Auto".into()
                    };
                    if ui.selectable_label(auto, RichText::new(label).size(15.0)).nav_clicked() {
                        s.ui_auto = Some(true);
                        *clicked = true;
                    }
                    for &(k, name) in sizes {
                        if ui.selectable_label(!auto && (s.ui_scale - k).abs() < 0.01, RichText::new(name).size(15.0)).nav_clicked() {
                            s.ui_scale = k;
                            s.ui_auto = Some(false);
                            *clicked = true;
                        }
                    }
                })
                .response
                .on_hover_text("Auto uses the handheld default or scales with window height on desktop.");
                ui.end_row();
                label(ui, "Layout");
                ui.horizontal(|ui| {
                    use facet_core::save::Layout;
                    for (l, name) in [(Layout::Auto, "Auto"), (Layout::Desktop, "Desktop"), (Layout::Handheld, "Handheld")] {
                        if ui.selectable_label(s.layout == l, RichText::new(name).size(15.0)).nav_clicked() {
                            s.layout = l;
                            if !crate::ui::handheld(s) {
                                s.ui_scale = s.ui_scale.min(1.3);
                            }
                            *clicked = true;
                        }
                    }
                })
                .response
                .on_hover_text("Handheld: the side panel shows one page at a time (switch with the D-pad's left / right) so nothing needs scrolling, and the interface can go up to 145%. Auto picks it on a Steam Deck.");
                ui.end_row();
                label(ui, "Health bars");
                let r = ui.checkbox(&mut s.health_bars, "");
                nav::toggle(&r, &mut s.health_bars);
                ui.end_row();
                label(ui, "Floating gold / crits");
                let r = ui.checkbox(&mut s.floating_text, "");
                nav::toggle(&r, &mut s.floating_text);
                ui.end_row();
                for (name, setting) in [
                    ("Screen shake", &mut s.screen_shake),
                    ("Fewer particles", &mut s.reduced_fx),
                    ("1× in powers menu", &mut s.slow_power_menu),
                ] {
                    label(ui, name);
                    let r = ui.checkbox(setting, "");
                    nav::toggle(&r, setting);
                    ui.end_row();
                }
                label(ui, "Click twice to place");
                let r = ui.checkbox(&mut s.confirm_place, "");
                nav::toggle(&r, &mut s.confirm_place);
                r.on_hover_text("The first click marks a cell, the second places the gem. Prevents misclicks (mouse only).");
                ui.end_row();
                label(ui, "Check for updates");
                ui.horizontal(|ui| {
                    let r = ui.checkbox(&mut s.check_updates, "");
                    nav::toggle(&r, &mut s.check_updates);
                    use crate::update::State;
                    let status = match crate::update::state() {
                        State::Checking => "Checking…".to_string(),
                        State::UpToDate => format!("Up to date (v{})", crate::update::current()),
                        State::Offline => "Couldn't reach GitHub".to_string(),
                        State::Available(r) => format!("{} available: see the title screen", r.version),
                        State::Downloading { .. } => "Downloading…".to_string(),
                        State::Ready(v) => format!("{v} installed: restart to use it"),
                        State::Failed(_) => "Update failed".to_string(),
                        State::Idle => String::new(),
                    };
                    if ui.button(RichText::new("Check now").size(13.0)).nav_clicked() {
                        crate::update::start_check();
                        ui.ctx().data_mut(|d| d.remove::<bool>(egui::Id::new("update_dismissed")));
                        *clicked = true;
                    }
                    ui.label(RichText::new(status).size(13.0).color(DIM));
                })
                .response
                .on_hover_text("Looks for a new version on GitHub when the game starts.");
                ui.end_row();
                label(ui, "Tips");
                ui.horizontal(|ui| {
                    let r = ui.checkbox(&mut s.tips, "");
                    nav::toggle(&r, &mut s.tips);
                    if ui.button(RichText::new("Show all tips again").size(13.0)).nav_clicked() {
                        s.seen_tips.clear();
                        s.tips = true;
                        *clicked = true;
                    }
                });
                ui.end_row();
            });
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                if big_button(ui, "Back", 200.0, clicked) {
                    close = true;
                }
                // Handheld: the size the game draws at. Below the screen's own (1280x800 on a
                // Steam Deck), the system scales the picture up and it looks soft.
                if crate::ui::handheld(s) {
                    let px = ctx.content_rect().size() * ctx.pixels_per_point();
                    ui.label(RichText::new(format!("Drawing at {:.0}×{:.0} pixels", px.x, px.y)).size(12.0).color(crate::ui::DIM));
                }
            });
        });
    });
    close
}

const HELP: &[(&str, &str)] = &[
    (
        "Ways to play",
        "Solo: build a maze and clear every wave. Versus: the same against bots. Expedition: four short battles on different maps, where lives, gold and relics carry over. Daily Challenge: one set run a day, the same for everyone. Puzzles: one wave and five set gems. New here? Play, then Start Here.",
    ),
    (
        "The goal",
        "Enemies walk from the Start portal through every numbered checkpoint in order, then to the Exit. Each one that gets through costs a life (bosses cost more). Survive every wave to clear the run.",
    ),
    (
        "Building the maze",
        "Each round you place 5 gems on empty ground. Every gem is also a wall, and enemies always take the shortest open path, so use your gems to make that path as long as possible. You can never fully block the path. While building, glowing dots show the route enemies will take; hover a cell to preview it with a gem there.",
    ),
    (
        "Planning a maze",
        "Plan Maze {J|L3} (also in the pause menu) lets you sketch a maze: mark cells and see how long the path would be. The plan stays on the board as blue outlines to build along, and each map keeps its own. The results screen can keep the maze you just built as the plan for next time.",
    ),
    (
        "Keeping a gem",
        "After placing 5 gems, pick ONE to keep: click it on the board or in the tray at the bottom of the screen, then Keep {K|X}. The other four turn into rocks: still walls, but they don't attack. Rocks can be removed for gold between waves. If the board ever runs out of room, you choose from the gems you managed to place (or skip the round when none fit).",
    ),
    (
        "Combining",
        "If two of the new gems match (same type and quality), Combine {C|X} keeps one of them a quality higher. Four of a kind jumps two qualities. Qualities, worst to best: Rough, Cut, Faceted, Brilliant, Radiant. The diamonds under a gem show its quality: one filled for Rough up to all five for Radiant.",
    ),
    (
        "Special towers",
        "Some gem combinations form recipes for powerful special towers. When you own all the ingredients, they get a pink ring: select one and press Forge {F|X}. On a controller, {p:Y} goes to a pink-ringed gem (it never forges by itself), then {p:X} shows what you can make. Open the Recipe Book {B|Select} to plan ahead. Specials can be upgraded with gold.",
    ),
    (
        "Special enemies",
        "Amethyst and Obsidian Eye reveal Shades within range to all towers. Any tower reveals Shades passing right beside it. Menders heal enemies around them that haven't been hit for a second (poison stops the healing). Guardians carry a recharging shield (the blue bar). Imps sprint in bursts. Broodmothers split into hatchlings. Warded enemies ignore slows, poison and armor shred.",
    ),
    (
        "Ascended specials",
        "The strongest towers are made from another special plus more ingredients, e.g. Frostfire + Ember Crown + Brilliant Ruby makes Inferno. Check the Recipe Book.",
    ),
    (
        "Run length",
        "Draft lets you choose among three gems before each placement. Click a card or use {Tab|LB} {|RB} to pick, then place as usual. Pin a recipe in the Recipe Book to highlight missing gems. Draft keeps separate records. Draft and seeds are under More Options when you set up a run, and a challenge code goes in at Play, Enter a Code. Same Seed repeats your starting setup. Blitz lasts 10 waves with 40 extra gold, a free quality level, half-price quality upgrades and bosses on waves 5 and 10. Classic lasts 20 waves. Longer runs last 30, 40 or 50 waves. Boss Rush gives you eight rounds to build, then seven bosses with two rounds before each. Enemies toughen quickly until wave 20, then more gently, so a long run gives your maze time to grow. Each length keeps its own records. After the last wave you can carry on in endless mode.",
    ),
    (
        "The long game",
        "Waves 21 to 40 bring new enemies. Slimes split in two. Revenants rise once more after their first death. Ninjas vanish when struck and reappear further along. Gremlins are armored flyers, and Phantoms are invisible ones. Elites (marked ELITE, with a glowing crown) are familiar enemies with two traits at once. New bosses: the Mushroom King bursts out Sporelings as it loses HP, the Elder Dragon splits into Drakes, and the Warlord hurries nearby enemies along and raises Revenants as it's hurt. A 50-wave run goes on: from wave 41 the waves mix enemies, fast flyers beside slow armored ground units, with bosses at waves 45 and 50.",
    ),
    (
        "Versus",
        "Play against up to five bots, each Amateur, Proficient, Expert or Mazer. Each gets its own copy of the map and the very same gems as you. Pick how to win: Showdown (clear all waves with the most lives, then fewest powers, then shortest combat time), Last One Standing (endless, stronger enemies and escorts every five waves starting on wave 25, last board left wins) or Race (lowest time wins. Building runs at 1×, fast-forward speeds up all boards, and each lost life adds 5 seconds). Your place shows on the HUD; click a name, press {O|L3} (or the D-pad left / right, except in the handheld layout) to watch a rival's board ({Esc|B} returns to yours). After your run ends, Watch on the results follows a rival to the end.",
    ),
    (
        "Daily challenge and mutators",
        "Mutators, under More Options when you set up a run, change its rules (their records are kept separately). The Daily Challenge picks the map, difficulty and mutators for the day, and everyone gets the same gem rolls.",
    ),
    (
        "Targeting",
        "Select a tower to choose which enemy in range it shoots: First (furthest along, the default), Last, Strongest (most HP left: good against bosses and tough enemies) or Weakest (finishes kills, thins out swarms). {k:T} cycles it; on a controller it is in the {p:X} menu.",
    ),
    (
        "Gold",
        "Kills and cleared waves earn gold. Spend it on Gem Quality (better odds of high-quality gems), upgrading special towers, and removing rocks.",
    ),
    (
        "Flyers and bosses",
        "Flyers ignore the maze and fly straight between checkpoints (shown as a dashed line), so keep some damage near that line. Bosses are slow and very tough, and some have special abilities: check Next Wave in the side panel.",
    ),
    (
        "Gems",
        "Ruby: splash damage (ground only). Sapphire: slows. Emerald: poison. Topaz: chain lightning. Amethyst: long range, ignores armor, strong vs flyers, reveals invisible enemies. Diamond: high damage with critical hits.",
    ),
];

/// Keyboard and mouse controls: (keys, what they do).
const KEYS: &[(&str, &str)] = &[
    ("Click", "Place a gem, or select a tower or rock"),
    ("{k:Tab}  {k:Shift}+{k:Tab}", "Next / previous tower (the new gems while choosing)"),
    ("{k:K}  {k:C}", "Keep / combine the selected new gem"),
    ("{k:F}", "Forge a ready recipe (selects its gem first)"),
    ("{k:T}", "Change the selected tower's targeting"),
    ("{k:U}", "Upgrade gem quality"),
    ("{k:X}  {k:L}", "Remove the selected rock / upgrade the selected special"),
    ("{k:B}  {k:J}", "Recipe book / plan your maze"),
    ("{k:1}{k:2}{k:3}{k:4}  {k:Space}", "Game speed / pause (9 for 16×, 0 for 32×)"),
    ("{k:Esc}", "Deselect, back, menu"),
    ("{k:WASD}  {k:Q}{k:E}", "Pan / rotate the camera (or middle- / right-drag)"),
    ("Scroll", "Zoom"),
    ("{k:Home}  {k:V}", "Reset view / top-down"),
    ("{k:O}", "Racing: watch the rivals' boards in turn"),
    ("{k:M}  {k:N}  {k:F11}", "Music / sound / fullscreen"),
];

/// Controller controls.
const PAD: &[(&str, &str)] = &[
    ("{p:LS}", "Move the cursor"),
    ("{p:A}  {p:B}", "Place or select / back, deselect, dismiss a tip"),
    ("{p:X}", "Everything for the tower or rock under the cursor: keep, combine, forge, upgrade, refine, recut, targeting, remove"),
    ("{p:Y}", "During a wave: emergency powers. Otherwise: go to the next ready recipe or upgrade (only moves the cursor)"),
    ("{p:LB}  {p:RB}", "Previous / next tower (the new gems while choosing)"),
    ("{p:LT}  {p:RT}", "Game speed slower / faster"),
    ("{p:Up}  {p:Down}", "Gem quality / pause"),
    ("{p:L3}", "Plan your maze (when racing, it is in the pause menu)"),
    ("{p:LeftRight}  {p:L3}", "Racing: watch the rivals' boards (handheld layout: only L3)"),
    ("{p:LeftRight}", "Handheld layout: the side panel's Tower / Run page"),
    ("{p:RS}  {p:R3}", "Turn and zoom the camera / switch to the top-down view and back"),
    ("{p:Start}  {p:Select}", "Menu / recipe book"),
];

/// The how-to-play page. Returns true when closed.
pub fn help(ctx: &egui::Context, area: Rect, clicked: &mut bool) -> bool {
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, area, "help_dim");
    let mut close = false;
    egui::Area::new("help".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(640.0);
            ui.label(RichText::new("How to Play").family(heading()).size(30.0).color(GOLD));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height((area.height() - 220.0).max(200.0)).show(ui, |ui| {
                nav::scroll(ui);
                for (title, body) in HELP {
                    ui.add_space(6.0);
                    ui.label(RichText::new(*title).family(heading()).size(18.0).color(lerp32(GOLD, TEXT, 0.3)));
                    glyph::rich(ui, body, 15.0, TEXT);
                }
                for (title, rows) in [("Keyboard and mouse", KEYS), ("Controller", PAD)] {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).family(heading()).size(18.0).color(lerp32(GOLD, TEXT, 0.3)));
                    for (keys, what) in rows {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(V2::new(170.0, 24.0), Sense::hover());
                            glyph::line(ui.painter(), r.left_center(), Align2::LEFT_CENTER, keys, FontId::proportional(15.0), TEXT);
                            ui.label(RichText::new(*what).size(15.0).color(TEXT));
                        });
                    }
                }
            });
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                if big_button(ui, "Back", 200.0, clicked) {
                    close = true;
                }
            });
        });
    });
    close
}

/// A way out of the Trophies page.
pub enum TrophiesOut {
    Close,
    Replays,
    Bestiary,
    Mazes,
}

/// The Trophies page: medals per map, difficulty and length, then the achievements.
/// Returns true when closed.
pub fn trophies(ctx: &egui::Context, area: Rect, save: &facet_core::save::Save, bal: &facet_core::data::Balance, maps: &[facet_core::data::MapDef], clicked: &mut bool) -> Option<TrophiesOut> {
    use facet_core::trophy::{self, Medal};
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, area, "trophies_dim");
    let mut out = None;
    let builtin: Vec<&str> = maps.iter().filter(|m| !m.custom).map(|m| m.name.as_str()).collect();
    egui::Area::new("trophies".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(720.0);
            ui.label(RichText::new("Trophies").family(heading()).size(30.0).color(GOLD));
            egui::ScrollArea::vertical().max_height((area.height() - 220.0).max(200.0)).show(ui, |ui| {
                nav::scroll(ui);
                ui.add_space(6.0);
                let count = |m: Medal| builtin.iter().flat_map(|n| (0..bal.difficulties.len()).flat_map(move |d| bal.waves.lengths.iter().map(move |&l| (n, d, l)))).filter(|&(n, d, l)| trophy::medal(save, bal, n, d, l) == Some(m)).count();
                ui.label(RichText::new(format!("Medals  ·  {} gold, {} silver, {} bronze", count(Medal::Gold), count(Medal::Silver), count(Medal::Bronze))).family(heading()).size(18.0).color(lerp32(GOLD, TEXT, 0.3)));
                small(ui, "Clear a run without mutators. Bronze for clearing every wave. Silver for keeping at least half your lives. Gold for losing none. Each difficulty and run length has its own medal.", DIM);
                ui.add_space(4.0);
                let mut lens = bal.waves.lengths.clone();
                lens.sort_unstable();
                let slot = 24.0;
                let cell_w = slot * lens.len() as f32 + 16.0;
                egui::Grid::new("medals").num_columns(1 + bal.difficulties.len()).spacing(V2::new(18.0, 4.0)).show(ui, |ui| {
                    ui.label("");
                    for (d, diff) in bal.difficulties.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_width(cell_w);
                            ui.label(RichText::new(&diff.name).size(14.5).family(bold()).color(diff_color(d)));
                            let txt: Vec<String> = lens.iter().map(|l| l.to_string()).collect();
                            ui.add(egui::Label::new(RichText::new(format!("{} waves", txt.join(" · "))).size(11.5).color(DIM)).extend());
                        });
                    }
                    ui.end_row();
                    for name in &builtin {
                        let any = trophy::best_medal(save, bal, name);
                        ui.label(RichText::new(*name).size(15.0).color(if any.is_some() { TEXT } else { DIM }));
                        for d in 0..bal.difficulties.len() {
                            let (r, _) = ui.allocate_exact_size(V2::new(cell_w, slot), Sense::hover());
                            for (k, &l) in lens.iter().enumerate() {
                                let c = Pos2::new(r.min.x + slot * (k as f32 + 0.5), r.center().y);
                                let m = trophy::medal(save, bal, name, d, l);
                                crate::ui::medal_icon(ui.painter(), c, 9.0, m);
                                let id = ui.id().with(("medal", *name, d, l));
                                let resp = ui.interact(Rect::from_center_size(c, V2::splat(slot)), id, Sense::hover());
                                resp.on_hover_text(format!("{} · {} · {l} waves: {}", name, bal.difficulties[d].name, m.map_or("no medal yet", |m| m.name())));
                            }
                        }
                        ui.end_row();
                    }
                });

                ui.add_space(12.0);
                let have = trophy::ALL.iter().filter(|a| save.trophies.unlocked.contains_key(a.id)).count();
                ui.label(RichText::new(format!("Achievements  ·  {have} of {}", trophy::ALL.len())).family(heading()).size(18.0).color(lerp32(GOLD, TEXT, 0.3)));
                ui.add_space(4.0);
                for a in trophy::ALL {
                    let when = save.trophies.unlocked.get(a.id);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(V2::new(34.0, 40.0), Sense::hover());
                        crate::ui::trophy_icon(ui.painter(), r.center(), 14.0, when.map(|_| a.tier));
                        ui.vertical(|ui| {
                            ui.set_width(520.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(a.name).family(bold()).size(15.5).color(if when.is_some() { GOLD } else { TEXT }));
                                if a.tier == trophy::Tier::Hard {
                                    ui.label(RichText::new("Rare").size(12.0).color(alpha(crate::ui::tier_color(a.tier), if when.is_some() { 1.0 } else { 0.6 })));
                                }
                            });
                            ui.label(RichText::new(a.desc).size(13.5).color(if when.is_some() { TEXT } else { DIM }));
                        });
                        let right = match (when, trophy::progress(a.id, save, bal, &builtin)) {
                            (Some(d), _) => RichText::new(d.as_str()).size(12.5).color(DIM),
                            (None, Some((h, n))) => RichText::new(format!("{h} / {n}")).size(13.5).color(INFO),
                            (None, None) => RichText::new("").size(12.0),
                        };
                        ui.label(right);
                    });
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                for (label, page) in [("Back", TrophiesOut::Close), ("Replays", TrophiesOut::Replays), ("Bestiary", TrophiesOut::Bestiary), ("Mazes", TrophiesOut::Mazes)] {
                    if big_button(ui, label, 168.0, clicked) {
                        out = Some(page);
                    }
                    ui.add_space(4.0);
                }
            });
        });
    });
    out
}

/// What to make of a tower when there's a choice: each ready recipe, or combining. Returns
/// Some(Some(option)) when one is picked, Some(None) to cancel.
pub fn forge_menu(ctx: &egui::Context, view: Rect, g: &Game, at: usize, opts: &[crate::ui::ForgeOpt], forecast: &crate::forecast::Forecaster, clicked: &mut bool) -> Option<Option<crate::ui::ForgeOpt>> {
    use crate::ui::{ForgeOpt, option_ok};
    use facet_core::game::Target;
    nav::group(ctx, Group::Modal);
    let mut out = None;
    let tower = g.tower(at);
    let rank = tower.map_or(0, |t| t.rank);
    // Where the controller's highlight starts: the likeliest constructive choice, never one
    // that lowers, removes or retargets anything. With none, Cancel.
    let safe = |o: &ForgeOpt| matches!(o, ForgeOpt::Keep | ForgeOpt::Forge(_) | ForgeOpt::Combine(_) | ForgeOpt::Upgrade(_) | ForgeOpt::Refine(_));
    let start = opts.iter().copied().find(|o| safe(o) && option_ok(g, at, *o));
    let focus_key = egui::Id::new("forge_menu_focus");
    let first_frame = ctx.data(|d| d.get_temp::<usize>(focus_key)) != Some(at);
    let mut start_id = None;
    egui::Area::new("forge_menu".into())
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(view.center())
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_width(380.0);
                ui.vertical_centered(|ui| {
                    // Only forging / combining: "What will you make?"; otherwise the tower's name.
                    let making = opts.iter().all(|o| matches!(o, ForgeOpt::Forge(_) | ForgeOpt::Combine(_)));
                    let title = if making {
                        "What will you make?".to_string()
                    } else {
                        tower.map_or("Rock".to_string(), |t| g.tower_name(t))
                    };
                    let col = if making { RECIPE } else { tower.map_or(DIM, |t| lerp32(c32(g.color(t.kind)), Color32::WHITE, 0.3)) };
                    ui.label(RichText::new(title).family(heading()).size(22.0).color(col));
                    small(ui, format!("You have {} gold.", g.gold), DIM);
                    if g.phase == Phase::Build && let Some((f, true)) = forecast.get(g.wave) {
                        small(ui, format!("Next wave with current towers · {}", crate::ui::outcome(f, g.lives)), if f.safe() { GOOD } else { GOLD });
                    }
                });
                ui.add_space(8.0);
                for &o in opts {
                    let ok = option_ok(g, at, o);
                    let (label, col, desc) = match o {
                        ForgeOpt::Target(cur) => {
                            // Targeting: the four settings in a row.
                            ui.add_space(2.0);
                            ui.vertical_centered(|ui| small(ui, "Shoots at", DIM));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for t in Target::ALL {
                                    let on = t == cur;
                                    let b = glyph::button(ui, t.name(), 14.0, V2::new(88.0, 28.0), true, Some(Stroke::new(if on { 1.8 } else { 1.0 }, alpha(GOLD, if on { 0.95 } else { 0.35 }))), None, Some(if on { GOLD } else { TEXT }));
                                    if b.nav_clicked() {
                                        out = Some(Some(ForgeOpt::Target(t)));
                                        *clicked = true;
                                    }
                                }
                            });
                            continue;
                        }
                        ForgeOpt::Gamble => ("Gamble".to_string(), RECIPE, "Half the time it gains a quality. Otherwise it cracks.".to_string()),
                        ForgeOpt::Keep => ("Keep".to_string(), GOLD, "The other new gems turn into rocks, and the wave starts.".to_string()),
                        ForgeOpt::Forge(r) => {
                            let def = &g.bal.specials[r];
                            (format!("Forge {}", def.name), c32(g.color(Kind::Special(r))), format!("Damage {:.0} · Range {:.1}", def.damage, def.range))
                        }
                        ForgeOpt::Combine(steps) => {
                            let tier = g.bal.tier_names.get(rank + steps).cloned().unwrap_or_default();
                            let what = if steps == 2 { "Four of a kind" } else { "Combine" };
                            (format!("{what} → {tier}"), GOLD, "Keep it as one gem, a quality higher.".to_string())
                        }
                        ForgeOpt::Upgrade(cost) => {
                            let m = &g.bal.special_level_mult;
                            let gain = m.get(rank + 1).map_or(1.0, |n| n / m[rank]);
                            let what = if rank + 2 > 3 { "Mastery" } else { "Upgrade to" };
                            (format!("{what} Lv {} ({cost} gold)", rank + 2), GOLD, format!("×{gain:.2} damage"))
                        }
                        ForgeOpt::RemoveRock(cost) => ("Remove rock (".to_string() + &cost.to_string() + " gold)", TEXT, "Reshapes your maze.".to_string()),
                        ForgeOpt::Refine(cost) | ForgeOpt::Recut(cost) => {
                            let up = matches!(o, ForgeOpt::Refine(_));
                            let to = if up { rank + 1 } else { rank.saturating_sub(1) };
                            let tier = g.bal.tier_names.get(to).cloned().unwrap_or_default();
                            let goal = g.recut_paths().into_iter().find(|p| p.1 == at).map(|p| g.bal.specials[p.0].name.clone());
                            let desc = match (up, goal) {
                                (true, _) => format!("×{:.1} damage", g.bal.tier_damage_mult[to] / g.bal.tier_damage_mult[rank]),
                                (false, Some(sp)) => format!("Towards {sp}"),
                                (false, None) => "For a recipe that needs a lower quality".to_string(),
                            };
                            (format!("{} to {tier} ({cost} gold)", if up { "Refine" } else { "Recut" }), if up { GOLD } else { TEXT }, desc)
                        }
                    };
                    let (label, desc) = match forecast.choice(g, at, o) {
                        Some(f) if g.phase == Phase::Build => (label, format!("{desc}  ·  {}", crate::ui::outcome(f, g.lives))),
                        Some(f) => (format!("{label}  ·  {}", crate::ui::outcome(f, g.lives)), desc),
                        None => (label, desc),
                    };
                    let resp = glyph::button(ui, &label, 16.0, V2::new(364.0, 32.0), ok, Some(Stroke::new(1.5, alpha(col, if ok { 0.8 } else { 0.25 }))), None, Some(if ok { lerp32(col, Color32::WHITE, 0.25) } else { DIM }));
                    ui.vertical_centered(|ui| small(ui, if ok { desc } else { "Not enough gold".to_string() }, DIM));
                    if Some(o) == start {
                        start_id = Some(resp.id);
                    }
                    if resp.nav_clicked() && ok {
                        out = Some(Some(o));
                        *clicked = true;
                    }
                }
                ui.add_space(4.0);
                let cancel = glyph::button(ui, "Cancel  {Esc|B}", 15.0, V2::new(364.0, 28.0), true, None, None, None);
                if start.is_none() {
                    start_id = Some(cancel.id);
                }
                if cancel.nav_clicked() {
                    out = Some(None);
                    *clicked = true;
                }
            });
        });
    if first_frame && let Some(id) = start_id {
        nav::focus(ctx, id);
        ctx.data_mut(|d| d.insert_temp(focus_key, at));
    }
    if out.is_some() {
        ctx.data_mut(|d| d.remove::<usize>(focus_key));
    }
    out
}

/// The emergency powers, for the controller (Y during a wave). Returns Some(Some(power)) when
/// one is picked, Some(None) to close.
pub fn powers_menu(ctx: &egui::Context, view: Rect, g: &Game, clicked: &mut bool) -> Option<Option<facet_core::game::Power>> {
    use facet_core::game::Power;
    nav::group(ctx, Group::Modal);
    let mut out = None;
    egui::Area::new("powers_menu".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(view.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(400.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Emergency Powers").family(heading()).size(22.0).color(GOLD));
                small(ui, format!("Each once per wave. You have {} gold.", g.gold), DIM);
            });
            ui.add_space(8.0);
            for p in Power::ALL {
                let blocked = g.power_blocked(p);
                let col = c32(p.color());
                let label = format!("{} ({} gold)", p.name(), g.power_price(p));
                let resp = glyph::button(ui, &label, 16.0, V2::new(384.0, 32.0), blocked.is_none(), Some(Stroke::new(1.5, alpha(col, 0.8))), None, Some(lerp32(col, Color32::WHITE, 0.3)));
                ui.vertical_centered(|ui| small(ui, blocked.map_or(p.desc().to_string(), |why| format!("{why}.")), if blocked.is_some() { DIM } else { TEXT }));
                if resp.nav_clicked() {
                    out = Some(Some(p));
                    *clicked = true;
                }
            }
            ui.add_space(4.0);
            if glyph::button(ui, "Close  {Esc|B}", 15.0, V2::new(384.0, 28.0), true, None, None, None).nav_clicked() {
                out = Some(None);
                *clicked = true;
            }
        });
    });
    out
}

/// The rock-removal confirmation. Returns Some(true) to remove, Some(false) to cancel.
pub fn confirm_rock(ctx: &egui::Context, view: Rect, cost: u32, can: bool, clicked: &mut bool) -> Option<bool> {
    nav::group(ctx, Group::Modal);
    let mut out = None;
    egui::Area::new("confirm_rock".into())
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(view.center().x - 170.0, view.center().y - 60.0))
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Remove this rock?").family(heading()).size(22.0).color(GOLD));
                    small(ui, format!("Costs {cost} gold. This reshapes your maze."), TEXT);
                    if !can {
                        small(ui, "Not enough gold, or a wave is running.", BAD);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if glyph::button(ui, "Remove  {Enter|A}", 15.0, V2::new(140.0, 30.0), can, None, None, None).nav_clicked() {
                            out = Some(true);
                            *clicked = true;
                        }
                        if glyph::button(ui, "Cancel  {Esc|B}", 15.0, V2::new(140.0, 30.0), true, None, None, None).nav_clicked() {
                            out = Some(false);
                            *clicked = true;
                        }
                    });
                });
            });
        });
    out
}

// ---------------------------------------------------------------------------------------------
// First-game tips

struct Tip {
    id: &'static str,
    text: &'static str,
    when: fn(&Game) -> bool,
}

const TIPS: &[Tip] = &[
    Tip {
        id: "draft",
        text: "Click a card or use {k:Tab} to pick a gem. Place it on the board to reveal the next three. Pin a recipe in the book with {k:B}.",
        when: |g| g.draft && g.phase == Phase::Build && g.wave == 0,
    },
    Tip {
        id: "place",
        text: "Click empty ground to place a gem. You place 5 each round, and every gem is also a wall: make the enemies' path as long as you can. The glowing dots show the path they will take.",
        when: |g| !g.draft && g.phase == Phase::Build && g.wave == 0,
    },
    Tip {
        id: "choose",
        text: "Now keep ONE of the new gems: select it, then Keep {K|X}. The others turn into rocks. If two new gems match, Combine {C|X} upgrades one instead.",
        when: |g| g.phase == Phase::Choose,
    },
    Tip {
        id: "wave",
        text: "Enemies walk from Start through each numbered checkpoint to the Exit. Each one that escapes costs a life. Speed the game up with {2|RT}.",
        when: |g| g.phase == Phase::Wave && g.wave == 0,
    },
    Tip {
        id: "recipe",
        text: "A recipe is ready! Pink-ringed gems can be forged into a special tower: select one and press Forge {F|X}. The Recipe Book {B|Select} lists them all.",
        when: |g| matches!(g.phase, Phase::Build | Phase::Choose) && !g.available_recipes().is_empty(),
    },
    Tip {
        id: "quality",
        text: "You have gold to spare. Upgrading Gem Quality {U|Up} improves the odds of rolling higher-quality gems.",
        when: |g| g.phase == Phase::Build && g.wave >= 1 && g.luck_cost().is_some_and(|c| g.gold >= c),
    },
    Tip {
        id: "plan",
        text: "Want a longer path? Plan Maze {J|L3} lets you sketch one and see its length, then build along the outlines.",
        when: |g| g.phase == Phase::Build && g.wave >= 3 && !g.exhibition(),
    },
    Tip {
        id: "flyers",
        text: "Flyers are next. They ignore your maze and fly straight between checkpoints (the dashed line), so keep some damage near it.",
        when: |g| g.phase != Phase::Wave && g.wave_info(g.wave).air,
    },
    Tip {
        id: "invisible",
        text: "Shades are next! An Amethyst or Obsidian Eye reveals enemies on the path in range. Any tower can spot a Shade right beside it.",
        when: |g| g.phase != Phase::Wave && g.bal.waves.kinds[g.kind_for_wave(g.wave)].invisible,
    },
    Tip {
        id: "boss",
        text: "A boss is next! Bosses are very tough and cost several lives if they escape. Check Next Wave in the side panel for its abilities.",
        when: |g| g.phase != Phase::Wave && g.wave_info(g.wave).boss,
    },
    Tip {
        id: "forecast",
        text: "The side panel's Next Wave forecast plays the coming waves against your board as it stands. Red means lives lost, with a hint at what's missing: more damage, anti-air or detection.",
        when: |g| g.phase == Phase::Build && g.wave >= 2 && g.grid.iter().any(|o| matches!(o, Occ::Tower(_))),
    },
    Tip {
        id: "powers",
        text: "Things going wrong? The emergency powers on the bottom bar {5|Y} spend gold during a wave: Starfall, Frost, Revealing Light and Skyhook, each once per wave.",
        when: |g| g.phase == Phase::Wave && g.wave >= 3 && g.gold >= g.power_price(facet_core::game::Power::Frost),
    },
    Tip {
        id: "special_up",
        text: "Special towers grow stronger with gold: select one and Upgrade {L|X}. Levels 4 and 5 are Mastery.",
        when: |g| g.phase == Phase::Build && (0..g.grid.len()).any(|i| matches!(g.tower(i).map(|t| t.kind), Some(Kind::Special(_))) && g.upgrade_cost(i).is_some_and(|c| g.gold >= c)),
    },
    Tip {
        id: "target",
        text: "Select a tower to choose what it shoots at: First, Last, Strongest or Weakest {T|}. Strongest gangs your towers up on bosses.",
        when: |g| g.phase == Phase::Build && g.wave >= 6,
    },
    Tip {
        id: "rocks",
        text: "Rocks can be removed between waves: select one, then Remove {X|X}. Handy for fixing a maze or making room.",
        when: |g| g.phase == Phase::Build && g.wave >= 3 && g.grid.iter().any(|o| matches!(o, Occ::Rock)),
    },
];

/// Shows the first relevant tip the player hasn't dismissed. Returns true if settings changed.
/// `dismiss` (B on a controller) acts like "Got it".
pub fn tips(ui: &mut egui::Ui, g: &Game, s: &mut Settings, dismiss: bool, clicked: &mut bool) -> bool {
    if !s.tips || matches!(g.phase, Phase::GameOver | Phase::Victory) {
        return false;
    }
    let Some(tip) = TIPS.iter().find(|t| !s.seen_tips.iter().any(|x| x == t.id) && (t.when)(g)) else { return false };
    if dismiss {
        s.seen_tips.push(tip.id.to_string());
        return true;
    }
    let mut changed = false;
    let width = (ui.available_width() - 28.0).max(120.0);
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(14, 12, 10, 235))
        .inner_margin(Margin::same(12))
        .stroke(Stroke::new(1.2, alpha(INFO, 0.7)))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.label(RichText::new("Tip").family(heading()).size(17.0).color(INFO));
            let text = match (pad::active(), tip.id) {
                (true, "draft") => "Pick with {p:LB} {p:RB}, then place with {p:A} to reveal the next three gems. Open the book with {p:Select} to pin a recipe.",
                (true, "place") => "Move with the left stick. Press {p:A} on empty ground to place a gem. Use all five to bend the dotted path.",
                (true, "choose") => "Use {p:LB} and {p:RB} to compare gems. Press {p:X} for Keep, Combine or Forge. Other gems become rocks.",
                _ => tip.text,
            };
            glyph::rich(ui, text, 14.5, TEXT);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if glyph::button(ui, "Got it {|B}", 14.0, V2::new(80.0, 26.0), true, None, None, None).nav_clicked() {
                    s.seen_tips.push(tip.id.to_string());
                    changed = true;
                    *clicked = true;
                }
                if ui.button(RichText::new("Hide all tips").size(13.0)).nav_clicked() {
                    s.tips = false;
                    changed = true;
                    *clicked = true;
                }
            });
        });
    ui.add_space(5.0);
    changed
}

// ---------------------------------------------------------------------------------------------
// Board tooltip

/// A small info box next to the cursor for the tower or rock under it.
/// `preview`: the path with a gem on this empty cell (None inside: it would block).
pub fn board_tooltip(ctx: &egui::Context, g: &Game, cell: (i32, i32), pos: Pos2, view: Rect, preview: Option<Option<&[(i32, i32)]>>) {
    let i = g.idx(cell);
    let mut lines: Vec<(String, Color32, bool)> = Vec::new();
    match &g.grid[i] {
        Occ::Rock => {
            lines.push(("Rock".into(), TEXT, true));
            lines.push(("A wall. Select it to remove it for gold between waves.".into(), DIM, false));
        }
        Occ::Tower(t) => {
            let s = g.stats(t);
            lines.push((g.tower_name(t), lerp32(c32(g.color(t.kind)), Color32::WHITE, 0.3), true));
            let bonus = g.aura_bonus(i);
            let dmg = if bonus > 0.0 { format!("Dmg {:.0} (+{:.0}%)", s.damage, bonus * 100.0) } else { format!("Dmg {:.0}", s.damage) };
            lines.push((format!("{dmg}  ·  Range {:.1}  ·  {:.1}s", s.range, s.cooldown), TEXT, false));
            let fx = effects_text(&s);
            if !fx.is_empty() {
                lines.push((fx, INFO, false));
            }
            lines.push((crate::ui::reach_text(g, i, &s), DIM, false));
            if t.fresh {
                lines.push(("New this round".into(), GOLD, false));
            } else if t.kills > 0 {
                lines.push((format!("{} kills", t.kills), DIM, false));
            }
            if let Kind::Special(_) = t.kind {
                lines.push((format!("Special · Level {}", t.rank + 1), RECIPE, false));
            }
        }
        Occ::Empty => {
            let now = g.route.len();
            match preview.map(|r| r.map(|path| path.len())) {
                Some(Some(n)) if n > now => lines.push((format!("Path +{}  ({now} → {n})", n - now), crate::ui::GOOD, true)),
                Some(Some(_)) => lines.push((format!("Path unchanged ({now})"), DIM, true)),
                Some(None) => lines.push(("Can't go here: it would block the path".into(), crate::ui::BAD, true)),
                None => return,
            }
            if let Some(Some(route)) = preview {
                let reach = route.iter().filter(|&&(x, y)| (x - cell.0).pow(2) + (y - cell.1).pow(2) <= 16).count();
                lines.push((format!("{reach} road cells within range 4"), INFO, false));
            }
        }
        _ => return,
    }
    let left = pos.x > view.center().x;
    let above = pos.y > view.center().y;
    let pivot = match (left, above) {
        (true, true) => Align2::RIGHT_BOTTOM,
        (true, false) => Align2::RIGHT_TOP,
        (false, true) => Align2::LEFT_BOTTOM,
        (false, false) => Align2::LEFT_TOP,
    };
    let offset = V2::new(if left { -18.0 } else { 18.0 }, if above { -14.0 } else { 14.0 });
    egui::Area::new("board_tip".into()).order(egui::Order::Tooltip).pivot(pivot).constrain_to(view).fixed_pos(pos + offset).interactable(false).show(ctx, |ui| {
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(10, 9, 8, 230))
            .inner_margin(Margin::symmetric(10, 7))
            .stroke(Stroke::new(1.0, alpha(GOLD, 0.4)))
            .corner_radius(CornerRadius::same(3))
            .show(ui, |ui| {
                ui.set_max_width(280.0);
                let quality = match &g.grid[i] {
                    Occ::Tower(t) if matches!(t.kind, Kind::Gem(_)) => Some(t.rank),
                    _ => None,
                };
                for (k, (text, col, is_bold)) in lines.into_iter().enumerate() {
                    let r = RichText::new(text).size(if is_bold { 15.0 } else { 13.5 }).color(col);
                    ui.label(if is_bold { r.family(bold()) } else { r });
                    if k == 0
                        && let Some(q) = quality
                    {
                        crate::ui::quality_row(ui, g, q);
                    }
                }
            });
    });
}

// ---------------------------------------------------------------------------------------------
// End of run

fn precise_clock(seconds: f64) -> String {
    let cs = (seconds * 100.0).round() as u64;
    format!("{}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// Keep the deciding numbers next to each board.
fn race_table(ui: &mut egui::Ui, standings: &[Standing], timed: bool, watch: &mut Option<String>, clicked: &mut bool) {
    use facet_core::game::{clock_text, TICKS_PER_SECOND};
    let labels = if timed {
        ["#", "Racer", "Skill", "Build", "Waves", "Penalty", "Total", ""]
    } else {
        ["#", "Player", "Skill", "Waves", "Lives", "Powers", "Combat", ""]
    };
    egui::Grid::new("race_results").num_columns(8).spacing(V2::new(8.0, 4.0)).striped(true).show(ui, |ui| {
        for label in labels {
            small(ui, label, DIM);
        }
        ui.end_row();
        for s in standings {
            let col = if s.player { GOLD } else { TEXT };
            let stats = &s.status;
            ui.label(RichText::new(s.place.to_string()).size(14.0).color(DIM));
            ui.label(RichText::new(&s.name).size(14.0).family(bold()).color(s.skill.map_or(col, crate::ui::skill_color)));
            ui.label(RichText::new(s.skill.map_or("–", |skill| skill.name())).size(12.0).color(DIM));
            let combat = stats.combat_ticks as f64 / TICKS_PER_SECOND as f64;
            let columns = if timed {
                [clock_text(stats.build_time), clock_text(combat as f32), format!("+{:.0}s", stats.life_penalty)]
            } else {
                [stats.cleared.to_string(), stats.lives.to_string(), stats.powers.to_string()]
            };
            for value in columns {
                ui.label(RichText::new(value).size(13.0).color(col));
            }
            let total = if !timed && stats.won {
                precise_clock(combat)
            } else if let Some(time) = stats.time {
                precise_clock(time as f64)
            } else if stats.out {
                format!("Out W{}", stats.wave)
            } else {
                format!("Wave {}", stats.wave)
            };
            ui.label(RichText::new(total).family(bold()).size(13.5).color(col));
            if !s.player {
                let b = egui::Button::new(RichText::new("Watch").size(13.0).color(INFO)).min_size(V2::new(54.0, 22.0));
                if ui.add(b).nav_clicked() {
                    *watch = Some(s.name.clone());
                    *clicked = true;
                }
            }
            ui.end_row();
        }
    });
}

/// Awards are descriptive only. Everyone sharing the best value gets credit.
fn awards(ui: &mut egui::Ui, rows: &[Standing]) {
    let best_path = rows.iter().map(|r| r.status.path).max().unwrap_or_default();
    let best_damage = rows.iter().map(|r| r.status.damage).fold(0.0, f64::max);
    let best_forged = rows.iter().map(|r| r.status.forged).max().unwrap_or_default();
    let cleared = |s: &race::Status| s.won && !s.out;
    let cheapest = rows.iter().filter(|r| cleared(&r.status)).map(|r| r.status.spent).min().flatten();
    ui.add_space(8.0);
    ui.label(RichText::new("Match awards").family(heading()).size(18.0).color(GOLD));
    let mut award = |label: &str, test: &dyn Fn(&race::Status) -> bool| {
        let names = rows.iter().filter(|r| test(&r.status)).map(|r| r.name.as_str()).collect::<Vec<_>>();
        if !names.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(label).size(14.0).color(DIM));
                ui.label(RichText::new(names.join(", ")).size(14.0).color(TEXT));
            });
        }
    };
    award(&format!("Master Architect · {best_path} tiles"), &|s| s.path == best_path && best_path > 0);
    award(&format!("Demolition Expert · {best_damage:.0} damage"), &|s| s.damage == best_damage && best_damage > 0.0);
    award(&format!("Master Jeweler · {best_forged} forged"), &|s| s.forged == best_forged && best_forged > 0);
    if let Some(cost) = cheapest {
        award(&format!("Efficiency Expert · {cost} gold"), &|s| cleared(s) && s.spent == Some(cost));
    }
    award("Flawless Defense · no lives lost", &|s| cleared(s) && s.life_penalty == 0.0);
    award("Unassisted · no powers", &|s| cleared(s) && s.powers == 0);
}

/// Each column has its own scale. Print the value inside every bar so a controller
/// user can read the entire run by scrolling, without positioning a pointer.
pub(crate) fn wave_chart(ui: &mut egui::Ui, waves: &[facet_core::game::Split], puzzle: bool) {
    if waves.is_empty() { return; }
    let mut rows = Vec::new();
    let mut peak = [1u64; 3];
    let mut prev = (0, Some(0));
    for (i, s) in waves.iter().enumerate() {
        let known = i != 0 || s.wave == 1 || puzzle;
        let values = [
            Some(s.lives as u64),
            known.then(|| s.damage.saturating_sub(prev.0)),
            s.spent.zip(prev.1).filter(|_| known).map(|(a,b)| a.saturating_sub(b) as u64),
        ];
        prev = (s.damage, s.spent);
        for (k, v) in values.iter().enumerate() { peak[k] = peak[k].max(v.unwrap_or(0)); }
        rows.push((s.wave, values));
    }
    ui.add_space(8.0);
    ui.label(RichText::new("Wave breakdown").family(heading()).size(18.0).color(GOLD));
    let colors = [GOOD, INFO, GOLD];
    let width = (ui.available_width().min(448.0) - 52.0) / 3.0;
    let (head, _) = ui.allocate_exact_size(V2::new(52.0 + 3.0 * width, 20.0), Sense::hover());
    for (k, label) in ["Lives left", "Damage", "Gold spent"].iter().enumerate() {
        ui.painter().text(head.left_center() + V2::new(52.0 + width*k as f32, 0.0), Align2::LEFT_CENTER, label, FontId::new(14.0, bold()), colors[k]);
    }
    for (wave, values) in rows {
        let (r, _) = ui.allocate_exact_size(head.size(), Sense::hover());
        let p = ui.painter();
        p.text(r.left_center(), Align2::LEFT_CENTER, format!("W{wave}"), FontId::proportional(14.0), DIM);
        for (k, value) in values.iter().enumerate() {
            let left = r.min + V2::new(52.0 + width*k as f32, 0.0);
            let track = Rect::from_min_size(left, V2::new(width - 6.0, r.height()));
            p.rect_filled(track, 2, alpha(colors[k], 0.07));
            let fraction = value.unwrap_or(0) as f32 / peak[k] as f32;
            if fraction > 0.0 {
                p.rect_filled(Rect::from_min_size(left, V2::new(track.width()*fraction, track.height())), 2, alpha(colors[k], 0.32));
            }
            let text = value.map_or_else(|| "—".into(), |v| v.to_string());
            p.text(track.left_center() + V2::new(5.0, 0.0), Align2::LEFT_CENTER, text, FontId::new(14.0, bold()), TEXT);
        }
    }
}

/// The victory / defeat summary with the run's best towers. Returns a request from its buttons.
/// `watch` is set to a rival's name when its "Watch" button is pressed.
#[allow(clippy::too_many_arguments)]
pub fn summary(ctx: &egui::Context, view: Rect, g: &Game, standings: &[Standing], share: bool, code: Option<&str>, best: Option<&str>, new_best: bool, race_best: Option<(f32, bool)>, plan: Option<(Option<&[usize]>, bool)>, new_maze: bool, t: f32, watch: &mut Option<String>, report_tab: &mut usize, clicked: &mut bool) -> Option<Request> {
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, view, "summary_dim");
    let mut req = None;
    let won = g.phase == Phase::Victory;
    let competitive = !standings.is_empty();
    let timed = g.contest == Contest::Race && competitive;
    let result = race::outcome(standings, g.contest);
    let settled = !competitive || result != Outcome::Pending;
    let (title, col) = match result {
        _ if g.expedition.is_some() && won => ("Expedition Won".into(), GOLD),
        _ if g.expedition.is_some() => ("Expedition Lost".into(), BAD),
        _ if g.puzzle.is_some() && won => ("Puzzle Solved".into(), GOLD),
        _ if g.puzzle.is_some() => ("Leak Detected".into(), BAD),
        _ if g.playback.as_ref().is_some_and(|p| p.failed) => ("Replay Mismatch".into(), BAD),
        _ if g.playback.is_some() => ("Replay Ended".into(), INFO),
        Outcome::Pending if !competitive && won => ("Victory".into(), GOLD),
        Outcome::Pending if !competitive && g.endless => ("Endless Run Over".into(), INFO),
        Outcome::Pending if !competitive => ("Defeated".into(), BAD),
        Outcome::Pending => ("Awaiting Results".into(), INFO),
        Outcome::Victory => ("Victory".into(), GOLD),
        Outcome::Placed { place, joint: true } => (format!("Joint {}", race::ordinal(place)), INFO),
        Outcome::Placed { place, joint: false } => (format!("{} Place", race::ordinal(place)), INFO),
        Outcome::Defeated => ("Defeated".into(), BAD),
    };
    let mut towers: Vec<(usize, &facet_core::game::Tower)> =
        (0..g.grid.len()).filter_map(|i| g.tower(i).map(|tw| (i, tw))).filter(|(_, tw)| tw.damage_dealt > 0.0).collect();
    towers.sort_by(|a, b| b.1.damage_dealt.total_cmp(&a.1.damage_dealt));
    let total = g.stats.damage as f32;
    let plan_kept = std::cell::Cell::new(false);
    egui::Area::new("summary".into())
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, V2::ZERO)
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_width(456.0);
                if competitive {
                    ui.spacing_mut().item_spacing.y = 2.0;
                }
                ui.vertical_centered(|ui| {
                    let pulse = 0.7 + 0.3 * (t * 4.0).sin();
                    if race_best.is_some_and(|b| b.1) {
                        ui.label(RichText::new("New Best Race Time!").family(heading()).size(22.0).color(alpha(GOLD, pulse)));
                    } else if new_best {
                        ui.label(RichText::new("New Personal Best!").family(heading()).size(22.0).color(alpha(GOLD, pulse)));
                    }
                    ui.label(RichText::new(title).family(heading()).size(if competitive || g.exhibition() || g.expedition.is_some() { 36.0 } else { 48.0 }).color(col));
                    let diff = &g.bal.difficulties[g.diff];
                    let mode = if g.length == facet_core::data::BLITZ { "  ·  Blitz" } else if g.bal.rush(g.length).is_some() { "  ·  Boss Rush" } else { "" };
                    let draft = if g.draft { "  ·  Draft" } else { "" };
                    if let Some(j) = g.journal() {
                        let record = best.map(|b| format!("   ·   {b}")).unwrap_or_default();
                        ui.label(RichText::new(format!("{} points{record}   ·   {} / 20 waves",j.points().total(),g.waves_cleared())).family(bold()).size(17.0).color(GOLD));
                    } else {
                        ui.label(RichText::new(format!("{}  ·  {}{mode}{draft}", g.map.name, diff.name)).size(16.0).color(diff_color(g.diff)));
                    }
                });
                ui.add_space(8.0);
                if competitive {
                    let (place, n) = race::rank(standings);
                    let what = g.contest.name();
                    let head = if !settled {
                        format!("{what} · Rivals are still playing…")
                    } else if g.contest == Contest::LastStanding {
                        format!("{what} · {} of {n}", race::ordinal(place))
                    } else if won {
                        format!("{what} · {} of {n} · Cleared all {} waves", race::ordinal(place), g.wave_count())
                    } else {
                        format!("{what} · {} of {n} · Out on wave {}", race::ordinal(place), g.wave + 1)
                    };
                    ui.label(RichText::new(head).family(heading()).size(17.0).color(col));
                    if g.contest != Contest::LastStanding {
                        race_table(ui, standings, timed, watch, clicked);
                    } else {
                        for s in standings {
                            let how = if s.status.out {
                                // How long the last wave was held: the tiebreak between boards
                                // that fell on the same wave.
                                format!("Out on wave {} (held {:.0}s)", s.status.wave, s.status.survived)
                            } else if s.status.won && s.playing {
                                format!("Endless, wave {}", s.status.wave)
                            } else if s.status.won {
                                format!("Cleared all {} waves", s.status.cleared.min(g.wave_count()))
                            } else {
                                format!("Playing wave {}…", s.status.wave)
                            };
                            let col = if s.player { GOLD } else { TEXT };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}.", s.place)).size(15.0).color(DIM));
                                ui.label(RichText::new(&s.name).size(15.0).family(bold()).color(s.skill.map_or(col, crate::ui::skill_color)));
                                if let Some(sk) = s.skill {
                                    ui.label(RichText::new(sk.name()).size(12.0).color(DIM));
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if !s.player {
                                        let b = egui::Button::new(RichText::new("Watch").size(13.0).color(INFO)).min_size(V2::new(58.0, 22.0));
                                        if ui.add(b).on_hover_text("See this board in full, and follow it to the end").nav_clicked() {
                                            *watch = Some(s.name.clone());
                                            *clicked = true;
                                        }
                                    }
                                    ui.label(RichText::new(format!("{how} · {} lives", s.status.lives)).size(14.0).color(TEXT));
                                });
                            });
                        }
                    }
                    if g.contest == Contest::Showdown && settled {
                        let rule = if won {
                            "Most lives wins, then fewer powers, then faster combat."
                        } else {
                            "Out on the same wave? Time survived breaks ties, then damage."
                        };
                        small(ui, rule, DIM);
                    }
                }
                if let Some(j) = g.journal() {
                    crate::expedition::report_tabs(ui,j,report_tab,clicked);
                }
                let mut stats = |ui: &mut egui::Ui| {
                    if let Some(j) = g.journal() {
                        crate::expedition::report(ui,g,j,*report_tab);
                        if *report_tab != j.battles.len() || *report_tab == 0 { return; }
                    } else {
                        if g.expedition.is_none() && g.puzzle.is_none() {
                            crate::ui::timelapse(ui, g, new_maze, t);
                            ui.add_space(6.0);
                        }
                        if let Some(e) = &g.expedition {
                            small(ui, format!("{} of 20 waves cleared  ·  {} gold  ·  Seed {}", g.waves_cleared(),g.gold,e.seed), GOLD);
                            small(ui, e.path.iter().map(|k| k.name()).collect::<Vec<_>>().join(" → "), INFO);
                            small(ui, e.relics.iter().map(|r| r.name()).collect::<Vec<_>>().join(" · "), RECIPE);
                            small(ui, "Battle statistics below cover the final board.", DIM);
                        }
                        if let Some(p) = g.puzzle {
                            small(ui, format!("{} gold left   ·   {}", g.gold, p.code()), GOLD);
                        }
                        if let Some(best) = best { small(ui, best, GOOD); }
                        if let Some(line) = crate::arcade::comparison(g) { small(ui, line, INFO); }
                        if share && let Some(seed) = g.run_seed {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("Seed {seed}")).size(14.0).color(INFO));
                                if let Some(code) = code {
                                    let now = ui.input(|i| i.time);
                                    let copied = ui.ctx().data(|d| d.get_temp::<f64>(egui::Id::new("copied_challenge"))).is_some_and(|time| now - time < 2.0);
                                    if ui.button(if copied { "Copied" } else { "Copy challenge" }).nav_clicked() {
                                        ui.ctx().copy_text(code.to_string());
                                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("copied_challenge"), now));
                                    }
                                    let id = egui::Id::new("copied_replay");
                                    let copied = ui.ctx().data(|d| d.get_temp::<f64>(id)).is_some_and(|time| now - time < 2.0);
                                    if g.tape.is_some() && ui.button(if copied { "Copied" } else { "Copy replay" }).nav_clicked()
                                        && let Some(replay) = crate::arcade::recording(g, code)
                                    {
                                        ui.ctx().copy_text(crate::arcade::encode(&replay));
                                        ui.ctx().data_mut(|d| d.insert_temp(id, now));
                                    }
                                }
                            });
                            if let Some(code) = code {
                                ui.label(RichText::new(code).size(13.0).color(DIM));
                            }
                        }
                        // (Below the seed, so a controller doesn't start on it.)
                        if let Some((old, before)) = plan.filter(|_| g.expedition.is_none() && g.puzzle.is_none()) {
                            let same = old.is_some_and(|p| *p == crate::plan::maze(g));
                            let label = match (same, before) {
                                (true, true) => "Kept as your plan. Bring the old one back?",
                                (true, false) => "This is your plan for this map",
                                _ if old.is_some() => "Replace my plan with this maze",
                                _ => "Keep this maze as my plan",
                            };
                            let on = !same || before;
                            ui.add_enabled_ui(on, |ui| {
                                let b = egui::Button::new(RichText::new(label).size(14.5).color(if on { INFO } else { DIM }));
                                if ui.add_sized([440.0, 30.0], b).on_hover_text("Next time you play this map, its outline shows where to build.").nav_clicked() {
                                    plan_kept.set(true);
                                    *clicked = true;
                                }
                            });
                            ui.add_space(4.0);
                        }
                        let reached = if let Some(p) = g.puzzle {
                            format!("Wave {} · {}", p.wave, if won { "No leaks" } else { "Enemy escaped" })
                        } else if g.playback.as_ref().is_some_and(|p| p.failed) {
                            "Recording and simulation disagree".into()
                        } else if won { format!("Cleared all {} waves", g.wave_count()) } else { format!("Reached wave {}", g.wave + 1) };
                        egui::Grid::new("summary_stats").num_columns(2).spacing(V2::new(24.0, 4.0)).show(ui, |ui| {
                            let row = |ui: &mut egui::Ui, k: &str, v: String| {
                                ui.label(RichText::new(k).size(15.0).color(DIM));
                                ui.label(RichText::new(v).family(bold()).size(15.0));
                                ui.end_row();
                            };
                            row(ui, "Result", reached);
                            row(ui, "Lives left", g.lives.max(0).to_string());
                            if let Some(spent) = g.stats.gold_spent {
                                row(ui, "Gold spent", spent.to_string());
                            }
                            row(ui, "Emergency powers", g.stats.powers.to_string());
                            row(ui, "Enemies defeated", g.total_kills.to_string());
                            row(ui, "Tower damage", format!("{total:.0} (+{:.0} overkill)", g.stats.overkill));
                            row(ui, "Towers standing", g.grid.iter().filter(|o| matches!(o, Occ::Tower(_))).count().to_string());
                            if timed {
                                let st = &g.stats;
                                let clock = facet_core::game::clock_text;
                                row(ui, "Time building", clock(st.build_time as f32));
                                row(ui, "Time in waves", clock((st.clock - st.build_time) as f32));
                                if let Some(t) = st.race_time() {
                                    let pen = st.lives_lost as f32 * facet_core::game::LIFE_PENALTY;
                                    row(ui, "Race time", if pen > 0.0 { format!("{} (+{pen:.0}s for lives)", clock(t)) } else { clock(t) });
                                    if let Some((best, new)) = race_best {
                                        row(ui, "Best race time", if new { format!("{} (new!)", clock(best)) } else { clock(best) });
                                    }
                                }
                            }
                        });
                        if !won && let Some(e) = g.escapes.iter().max_by_key(|e| e.lives) {
                            small(ui, crate::ui::escape_text(g, e), BAD);
                        }
                        if competitive && settled {
                            awards(ui, standings);
                        }
                        wave_chart(ui, &g.history, g.puzzle.is_some());
                    }
                    if !towers.is_empty() {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Tower performance").family(heading()).size(18.0).color(GOLD));
                        small(ui, "DPS averages each tower’s damage over all combat time.", DIM);
                        let seconds = (g.stats.clock - g.stats.build_time).max(1.0 / 60.0);
                        for (rank, (_, tw)) in towers.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}.", rank + 1)).size(15.0).color(DIM));
                                tower_icon(ui, g, tw, 22.0);
                                ui.label(RichText::new(g.tower_name(tw)).size(15.0).color(lerp32(c32(g.color(tw.kind)), Color32::WHITE, 0.3)));
                            });
                            ui.horizontal(|ui| {
                                ui.add_space(52.0);
                                let share = if total > 0.0 { tw.damage_dealt / total * 100.0 } else { 0.0 };
                                ui.label(RichText::new(format!("{:.1} DPS  ·  {} kills  ·  {:.0} dmg ({share:.0}%)", tw.damage_dealt as f64 / seconds, tw.kills, tw.damage_dealt)).size(14.0).color(TEXT));
                            });
                        }
                    }
                };
                ui.add_space(8.0);
                ui.separator();
                let room = (view.height() - (ui.cursor().min.y - ui.min_rect().top()) - 122.0).max(64.0);
                egui::ScrollArea::vertical().id_salt(("results_scroll", *report_tab)).max_height(room).show(ui, |ui| {
                    nav::scroll(ui);
                    stats(ui);
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let replay = settled && share && g.run_seed.is_some();
                    let endless_ok = won && settled && !g.exhibition() && g.expedition.is_none();
                    let n = 2.0 + if endless_ok { 1.0 } else { 0.0 } + if replay { 1.0 } else { 0.0 };
                    let w = (456.0 - (n - 1.0) * 8.0) / n;
                    let mut btn = |ui: &mut egui::Ui, label: &str| {
                        let b = egui::Button::new(RichText::new(label).family(heading()).size(if replay { 14.0 } else { 16.0 })).min_size(V2::new(w, 36.0));
                        let r = ui.add(b).nav_clicked();
                        if r {
                            *clicked = true;
                        }
                        r
                    };
                    let (endless, title) = if pad::active() { ("Endless", "Title") } else { ("Endless  [E]", "Title  [R]") };
                    if endless_ok && btn(ui, endless) {
                        req = Some(Request::Endless);
                    }
                    if replay && btn(ui, "Same Seed") {
                        req = Some(Request::Replay);
                    }
                    if btn(ui, if g.expedition.is_some() { "New Expedition" } else if g.puzzle.is_some() { "Retry" } else if g.playback.is_some() { "Watch again" } else if replay { "New Seed" } else { "Play Again" }) {
                        req = Some(Request::Restart);
                    }
                    if btn(ui, if g.exhibition() { "Back" } else { title }) {
                        req = Some(Request::Quit);
                    }
                });
            });
        });
    let _ = (GOOD, FontId::default());
    if plan_kept.get() { Some(Request::KeepMaze) } else { req }
}

// ---------------------------------------------------------------------------------------------
// Saved run prompt (title screen, at startup)

pub enum ResumeChoice {
    Continue,
    NewRun,
    Later,
}

/// "Continue your run?" Returns the player's choice once they make one.
pub fn resume_prompt(ctx: &egui::Context, area: Rect, s: &crate::run::Summary, clicked: &mut bool) -> Option<ResumeChoice> {
    nav::group(ctx, Group::Modal);
    dim_behind(ctx, area, "resume_dim");
    let mut out = None;
    egui::Area::new("resume".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(340.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Continue your run?").family(heading()).size(28.0).color(GOLD));
                ui.add_space(6.0);
                ui.label(RichText::new(&s.title).size(17.0).color(TEXT));
                ui.label(RichText::new(&s.detail).size(15.0).color(DIM));
                ui.add_space(12.0);
                let w = 280.0;
                if big_button(ui, "Continue", w, clicked) {
                    out = Some(ResumeChoice::Continue);
                }
                if big_button(ui, "Start a New Run", w, clicked) {
                    out = Some(ResumeChoice::NewRun);
                }
                ui.add_space(4.0);
                small(ui, "Starting a new run ends this one (it counts as unfinished).", DIM);
                if big_button(ui, "Not Now", w, clicked) {
                    out = Some(ResumeChoice::Later);
                }
            });
        });
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        out = Some(ResumeChoice::Later);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Update banner (title screen)

/// A small box in the title screen's corner when a new release exists, then its download
/// progress and the "restart" prompt. Hidden while up to date, offline, or after "Not now".
pub fn update_banner(ctx: &egui::Context, screen: Rect, clicked: &mut bool) {
    use crate::update::{self, State};
    let state = update::state();
    let dismissed_id = egui::Id::new("update_dismissed");
    let notes_id = egui::Id::new("update_notes");
    let dismissed = ctx.data(|d| d.get_temp::<bool>(dismissed_id).unwrap_or(false));
    let show = match &state {
        State::Available(_) | State::Failed(_) => !dismissed,
        State::Downloading { .. } | State::Ready(_) => true,
        _ => false,
    };
    if !show {
        return;
    }
    // Test hook: FACET3D_UPDATE=1 installs straight away.
    if let State::Available(r) = &state
        && r.installable()
        && std::env::var_os("FACET3D_UPDATE").is_some()
    {
        update::start_install(r.clone());
    }
    let mut notes = ctx.data(|d| d.get_temp::<bool>(notes_id).unwrap_or(false));
    let mut dismiss = false;
    egui::Area::new("update_banner".into())
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_TOP, V2::new(-14.0, 14.0))
        .constrain_to(screen)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(14, 12, 10, 235))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.2, alpha(GOLD, 0.7)))
                .corner_radius(CornerRadius::same(4))
                .show(ui, |ui| {
                    // Short screens: keep it small so it stays clear of the map cards.
                    let compact = screen.height() < 760.0;
                    ui.set_width(if compact { 270.0 } else { 300.0 });
                    match &state {
                        State::Available(r) => {
                            ui.label(RichText::new(format!("Facet {} is available", r.version)).family(heading()).size(17.0).color(GOLD));
                            if !compact {
                                ui.label(RichText::new(format!("You have v{}.", update::current())).size(13.0).color(DIM));
                            }
                            if notes && !r.notes.is_empty() {
                                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                    nav::scroll(ui);
                                    ui.label(RichText::new(&r.notes).size(13.0).color(TEXT));
                                });
                            }
                            if !r.installable() && !compact {
                                ui.label(RichText::new("Download it from the Releases page on GitHub.").size(13.5).color(TEXT));
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if r.installable() {
                                    if ui.button(RichText::new("Update").size(14.0).color(GOLD)).nav_clicked() {
                                        update::start_install(r.clone());
                                        *clicked = true;
                                    }
                                } else if !r.page.is_empty() && ui.button(RichText::new("Open page").size(14.0)).nav_clicked() {
                                    ctx.open_url(egui::OpenUrl::new_tab(&r.page));
                                    *clicked = true;
                                }
                                if !r.notes.is_empty() {
                                    let label = if notes { "Hide notes" } else { "What's new" };
                                    if ui.button(RichText::new(label).size(14.0)).nav_clicked() {
                                        notes = !notes;
                                        *clicked = true;
                                    }
                                }
                                if ui.button(RichText::new("Not now").size(14.0)).nav_clicked() {
                                    dismiss = true;
                                    *clicked = true;
                                }
                            });
                        }
                        State::Downloading { version, got, total } => {
                            ui.label(RichText::new(format!("Downloading Facet {version}…")).family(heading()).size(17.0).color(GOLD));
                            let frac = if *total > 0 { *got as f32 / *total as f32 } else { 0.0 };
                            ui.add(egui::ProgressBar::new(frac).text(format!("{:.0} / {:.0} MB", *got as f32 / 1048576.0, *total as f32 / 1048576.0)));
                            if !compact {
                                ui.label(RichText::new("You can keep playing while it downloads.").size(13.0).color(DIM));
                            }
                            ctx.request_repaint();
                        }
                        State::Ready(version) => {
                            ui.label(RichText::new(format!("Facet {version} is installed")).family(heading()).size(17.0).color(GOOD));
                            ui.label(RichText::new("Restart to play it now, or it starts next time.").size(13.5).color(TEXT));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button(RichText::new("Restart now").size(14.0).color(GOLD)).nav_clicked() {
                                    update::restart();
                                }
                            });
                        }
                        State::Failed(e) => {
                            ui.label(RichText::new("Update failed").family(heading()).size(17.0).color(BAD));
                            ui.label(RichText::new(e).size(13.5).color(TEXT));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button(RichText::new("Try again").size(14.0)).nav_clicked() {
                                    update::start_check();
                                    *clicked = true;
                                }
                                if ui.button(RichText::new("Close").size(14.0)).nav_clicked() {
                                    dismiss = true;
                                    *clicked = true;
                                }
                            });
                        }
                        _ => {}
                    }
                });
        });
    ctx.data_mut(|d| {
        d.insert_temp(notes_id, notes);
        if dismiss {
            d.insert_temp(dismissed_id, true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::Dir::*;
    use crate::nav::NavInput;

    /// Every page over a run, on a Deck at its sizes: from the first highlight the stick
    /// reaches every button, and the page fits on the screen.
    #[test]
    fn a_controller_reaches_everything_in_a_run() {
        let mut sim = crate::arcade::tests::fixture();
        let map = sim.maps[0].clone();
        let mut done = crate::plan::bot_board(&sim.bal, &map, 40);
        done.tape = Some(Default::default());
        assert!(matches!(done.phase, Phase::Victory | Phase::GameOver));
        for m in sim.maps.clone().iter().take(6) {
            sim.save.note_maze(&crate::plan::bot_board(&sim.bal, m, 2), "2026-12-27");
        }
        let mut wave = crate::plan::bot_board(&sim.bal, &map, 3);
        while wave.phase != Phase::Wave {
            facet_core::bot::act(&mut wave);
        }
        let tower = (0..wave.grid.len()).find(|&i| wave.tower(i).is_some()).unwrap();
        // (In a run the side panel takes its part of the width.)
        let whole = Rect::from_min_size(Pos2::ZERO, V2::new(1280.0 / 1.3, 800.0 / 1.3));
        let board = Rect::from_min_size(Pos2::ZERO, V2::new(1280.0 / 1.45 - 253.0, 800.0 / 1.45));
        let old = [1usize, 2];
        for (name, screen) in [("pause", board), ("settings", whole), ("help", whole), ("trophies", whole), ("bestiary", whole), ("mazes", whole), ("results", board), ("tower", board), ("powers", board), ("rock", board)] {
            let ctx = egui::Context::default();
            crate::ui::install_fonts(&ctx);
            let mut beast = None;
            let mut t = 0.0;
            let mut frame = |input: NavInput| {
                t += 0.05;
                let mut bounds = Rect::NOTHING;
                let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                    let ctx = ui.ctx().clone();
                    let no = &mut false;
                    nav::begin(&ctx, input, true);
                    match name {
                        "pause" => { pause(&ctx, screen, &mut Some(Page::Pause), true, false, true, no); }
                        "settings" => { settings(&ctx, screen, &mut sim.save.settings.clone(), &mut true, &mut true, no); }
                        "help" => { help(&ctx, screen, no); }
                        "trophies" => { trophies(&ctx, screen, &sim.save, &sim.bal, &sim.maps, no); }
                        "bestiary" => { crate::bestiary::page(&ctx, screen, &sim.bal, &sim.save, &mut beast, no); }
                        "mazes" => { crate::plan::mazes(&ctx, screen, &sim.bal, &sim.maps, &mut sim.save, false, t, no); }
                        "results" => { summary(&ctx, screen, &done, &[], true, Some("F1-1-0-0-20-0-0-0-0"), None, false, None, Some((Some(&old[..]), false)), true, t, &mut None, &mut 0, no); }
                        "tower" => {
                            let opts = crate::ui::all_options(&wave, tower);
                            forge_menu(&ctx, screen, &wave, tower, &opts, &Default::default(), no);
                        }
                        "powers" => { powers_menu(&ctx, screen, &wave, no); }
                        _ => { confirm_rock(&ctx, screen, 15, true, no); }
                    }
                    bounds = ctx.memory(|m| {
                        ["pause", "settings", "help", "trophies", "bestiary", "mazes", "summary", "forge_menu", "powers_menu", "confirm_rock"].iter()
                            .filter_map(|n| m.area_rect(egui::Id::new(*n))).fold(Rect::NOTHING, |a, r| a.union(r))
                    });
                });
                bounds
            };
            let mut bounds = Rect::NOTHING;
            for _ in 0..5 {
                bounds = frame(Default::default());
            }
            assert!(screen.expand(1.0).contains_rect(bounds), "{name}: {bounds:?} doesn't fit into {screen:?}");
            let mut seen = vec![nav::current(&ctx).expect(name)];
            let mut k = 0;
            while k < seen.len() {
                for dir in [Up, Down, Left, Right] {
                    nav::focus(&ctx, seen[k]);
                    frame(Default::default());
                    frame(NavInput { dir: Some(dir), ..Default::default() });
                    let at = nav::current(&ctx).unwrap();
                    if !seen.contains(&at) {
                        seen.push(at);
                    }
                }
                k += 1;
            }
            for (id, r) in nav::places(&ctx) {
                assert!(seen.contains(&id), "{name}: can't reach the button at {r:?}");
            }
        }
    }
}
