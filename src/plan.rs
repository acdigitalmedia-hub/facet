//! The maze planner: a sketch of a maze on the board, with the path it would make. Each map has
//! one plan. It's kept in the save and shown as outlines to build along.

use std::collections::BTreeSet;

use bevy::prelude::*;
use bevy_egui::egui::{self, Align2, Color32, Pos2, Rect, Stroke};
use facet_core::data::{Balance, MapDef};
use facet_core::game::album::{Maze, Scene};
use facet_core::game::{Game, Occ, Phase};
use facet_core::path::Cell;
use facet_core::save::Save;

use crate::ui::{alpha, heading, GOLD};
use crate::{glyph, pad, Sim};

const BLUE: Color32 = Color32::from_rgb(120, 200, 255);

#[derive(Default)]
pub struct Planner {
    pub open: bool,
    /// The map the cells belong to (name and size).
    map: Option<(String, i32, i32)>,
    cells: BTreeSet<usize>,
    /// What "Clear" removed, until something new is marked.
    undo: Option<BTreeSet<usize>>,
    /// The way through the board with the plan built, and the board and plan it was made for.
    route: Option<Vec<Cell>>,
    made: Option<(u64, u64)>,
    rev: u64,
    /// Dragging: marking (true) or erasing, and the last cell.
    brush: Option<(bool, Cell)>,
    dirty: bool,
    /// The plan that a finished maze took the place of.
    pub before: Option<Vec<usize>>,
}

/// Whether there's a board of your own to plan on.
pub fn allowed(sim: &Sim) -> bool {
    sim.screen == crate::Screen::Playing && sim.watch.is_none() && fits(&sim.game) && !matches!(sim.game.phase, Phase::GameOver | Phase::Victory)
}

/// Puzzles are one round, and a replay builds itself: no plan there.
fn fits(g: &Game) -> bool {
    !g.exhibition() && !g.in_camp()
}

/// Cells a gem could stand on, on this map.
fn buildable(g: &Game, i: usize) -> bool {
    i < g.grid.len() && !matches!(g.grid[i], Occ::Wall) && !g.is_waypoint(g.cell_of(i))
}

/// The maze as it stands, for keeping as the map's plan.
pub fn maze(g: &Game) -> Vec<usize> {
    (0..g.grid.len()).filter(|&i| matches!(g.grid[i], Occ::Rock | Occ::Tower(_))).collect()
}

/// Debug: the board of a bot that has cleared `waves` waves.
pub fn bot_board(bal: &Balance, map: &MapDef, waves: u32) -> Game {
    use facet_core::bot;
    let mut g = Game::new(bal.clone(), map.clone(), 0);
    for _ in 0..400_000 {
        if g.wave >= waves || matches!(g.phase, Phase::GameOver | Phase::Victory) {
            break;
        }
        if !bot::act_as(&mut g, bot::Skill::Mazer, 0) {
            g.step();
        }
        g.events.clear();
    }
    g
}

/// The cells on the way from one to another, without the first.
pub fn between(from: Cell, to: Cell) -> impl Iterator<Item = Cell> {
    let n = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    (1..=n).map(move |k| {
        let step = |a: i32, b: i32| a + ((b - a) as f32 * k as f32 / n as f32).round() as i32;
        (step(from.0, to.0), step(from.1, to.1))
    })
}

impl Planner {
    /// Follows the game: loads the map's plan, finds the planned path, saves changes on closing.
    pub fn update(&mut self, sim: &mut Sim) {
        if sim.screen != crate::Screen::Playing {
            return;
        }
        let map = &sim.game.map;
        if self.map.as_ref().is_none_or(|(n, w, h)| *n != map.name || (*w, *h) != (map.w, map.h)) {
            self.map = Some((map.name.clone(), map.w, map.h));
            self.load(sim);
        }
        if self.open && !allowed(sim) {
            self.open = false;
        }
        if !self.open {
            self.brush = None;
            if std::mem::take(&mut self.dirty) {
                self.store(sim);
            }
            return;
        }
        let key = (sim.game.rev, self.rev);
        if self.made != Some(key) {
            self.made = Some(key);
            self.route = sim.game.plan_route(&|i| self.cells.contains(&i));
        }
    }

    pub fn load(&mut self, sim: &Sim) {
        let g = &sim.game;
        self.cells = sim.save.plans.get(&g.map.name).into_iter().flatten().copied().filter(|&i| buildable(g, i)).collect();
        self.undo = None;
        self.rev += 1;
    }

    /// Keeps the maze on the board as the map's plan; once more brings the old plan back.
    pub fn keep(&mut self, sim: &mut Sim) {
        let new = maze(&sim.game);
        let old = sim.save.plans.get(&sim.game.map.name).cloned();
        let next = if old.as_ref() == Some(&new) { self.before.take() } else { self.before = old; Some(new) };
        self.cells = next.into_iter().flatten().collect();
        self.undo = None;
        self.rev += 1;
        self.store(sim);
    }

    fn store(&self, sim: &mut Sim) {
        let name = sim.game.map.name.clone();
        if self.cells.is_empty() {
            sim.save.plans.remove(&name);
        } else {
            sim.save.plans.insert(name, self.cells.iter().copied().collect());
        }
        if !sim.debug && sim.test_map.is_none() {
            sim.save.store();
        }
    }

    pub fn has(&self, i: usize) -> bool {
        self.cells.contains(&i)
    }

    /// A plan of a good size, built to the last cell (for the achievement).
    pub fn complete(&self, g: &Game) -> bool {
        fits(g) && self.cells.len() >= 40 && self.cells.iter().all(|&i| matches!(g.grid[i], Occ::Rock | Occ::Tower(_)))
    }

    /// Planned cells that nothing stands on yet.
    pub fn open_cells<'a>(&'a self, g: &'a Game) -> impl Iterator<Item = usize> + 'a {
        let show = fits(g);
        self.cells.iter().copied().filter(move |&i| show && i < g.grid.len() && matches!(g.grid[i], Occ::Empty))
    }

    /// The planned path, while planning.
    pub fn route(&self) -> Option<(&[Cell], u64)> {
        self.open.then_some(())?;
        self.route.as_deref().map(|r| (r, self.rev))
    }

    /// Marks or erases a cell. Marking is refused where it would close the path.
    fn set(&mut self, g: &mut Game, c: Cell, on: bool) {
        if !g.in_bounds(c) {
            return;
        }
        let i = g.idx(c);
        if on {
            if self.has(i) || !buildable(g, i) || !matches!(g.grid[i], Occ::Empty) {
                return;
            }
            // Only a cell on the path can close it.
            if self.route.as_ref().is_none_or(|r| r.contains(&c)) {
                let Some(r) = g.plan_route(&|k| k == i || self.cells.contains(&k)) else {
                    g.flash("That would block the path");
                    return;
                };
                self.route = Some(r);
            }
            self.cells.insert(i);
            self.undo = None;
        } else if !self.cells.remove(&i) {
            return;
        } else {
            self.route = g.plan_route(&|k| self.cells.contains(&k));
        }
        self.rev += 1;
        self.made = Some((g.rev, self.rev));
        self.dirty = true;
    }

    /// Starts a stroke: on a marked cell it erases, elsewhere it marks.
    pub fn press(&mut self, g: &mut Game, c: Cell, erase: bool) {
        if !g.in_bounds(c) {
            return;
        }
        let on = !erase && !self.has(g.idx(c));
        self.brush = Some((on, c));
        self.set(g, c, on);
    }

    /// Goes on with the stroke, without gaps when the pointer is quick.
    pub fn drag(&mut self, g: &mut Game, c: Cell) {
        let Some((on, from)) = self.brush else { return };
        for c in between(from, c) {
            self.set(g, c, on);
        }
        self.brush = Some((on, c));
    }

    pub fn release(&mut self) {
        self.brush = None;
    }

    /// Clears the plan, or brings back what was cleared.
    pub fn clear_or_undo(&mut self) {
        match self.undo.take() {
            Some(old) if self.cells.is_empty() => self.cells = old,
            _ if !self.cells.is_empty() => self.undo = Some(std::mem::take(&mut self.cells)),
            _ => return,
        }
        self.rev += 1;
        self.dirty = true;
    }

    /// The bar at the bottom while planning. Returns its top.
    pub fn bar(&mut self, ctx: &egui::Context, g: &Game, view: Rect, bare: usize, clicked: &mut bool) -> f32 {
        let padded = pad::active();
        let shown = egui::Area::new("plan_bar".into()).pivot(Align2::CENTER_BOTTOM).fixed_pos(Pos2::new(view.center().x, view.max.y - 12.0)).show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(10, 13, 18, 235))
                .inner_margin(egui::Margin::symmetric(16, 10))
                .stroke(Stroke::new(1.2, alpha(BLUE, 0.6)))
                .corner_radius(egui::CornerRadius::same(5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(330.0);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(egui::RichText::new("Plan Your Maze").family(heading()).size(19.0).color(BLUE));
                            let bare = bare.max(1) as f32;
                            let times = |n: usize| format!("{n} ({:.1}×)", n as f32 / bare);
                            let (line, col) = match &self.route {
                                Some(r) => (format!("Path {}  ·  now {}", times(r.len()), times(g.route.len())), GOLD),
                                None => ("What you've built closes this plan's path. Erase a few cells.".into(), crate::ui::BAD),
                            };
                            crate::ui::small(ui, line, col);
                            let left = self.open_cells(g).count();
                            let line = if self.cells.is_empty() { "Nothing marked yet.".to_string() } else { format!("{} marked, {left} still to build", self.cells.len()) };
                            crate::ui::small(ui, line, crate::ui::TEXT);
                            let how = if padded { "Hold {p:A} and move to mark or erase." } else { "Click or drag to mark or erase. Right-click erases." };
                            glyph::rich(ui, how, 13.5, crate::ui::DIM);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(140.0);
                            let undo = self.cells.is_empty() && self.undo.is_some();
                            let label = if undo { "Undo Clear" } else { "Clear" };
                            let label = if padded { format!("{label}  {{p:X}}") } else { label.to_string() };
                            if crate::ui::button_tip(ui, &label, undo || !self.cells.is_empty(), crate::ui::DIM, clicked, "") {
                                self.clear_or_undo();
                            }
                            if crate::ui::button_tip(ui, "Done  {J|B}", true, BLUE, clicked, "The plan stays on the board as outlines, for this map, until you change it.") {
                                self.open = false;
                            }
                        });
                    });
                });
        });
        shown.response.rect.min.y
    }

    /// Outlines of the planned cells.
    pub fn draw(&self, g: &Game, gizmos: &mut Gizmos, ground: &dyn Fn(f32, f32) -> f32, t: f32) {
        if !self.open && !matches!(g.phase, Phase::Build | Phase::Choose) {
            return;
        }
        let glow = if self.open { 0.85 + 0.15 * (t * 3.0).sin() } else { 0.5 };
        // Light blue doesn't show on snow or sand: ink there, and stronger.
        let pale = matches!(g.map.theme.as_str(), "snow" | "desert");
        let (col, glow) = if pale { (LinearRgba::rgb(0.0, 0.04, 0.45), (glow + 0.3).min(1.0)) } else { (LinearRgba::rgb(0.25, 0.75, 1.6), glow) };
        let col = col.with_alpha(glow);
        for i in self.open_cells(g) {
            let c = g.cell_of(i);
            let (x, z) = (c.0 as f32, c.1 as f32);
            let y = ground(x + 0.5, z + 0.5) + 0.1;
            let square = |a: f32, b: f32| [Vec3::new(x + a, y, z + a), Vec3::new(x + b, y, z + a), Vec3::new(x + b, y, z + b), Vec3::new(x + a, y, z + b)];
            let p = square(0.14, 0.86);
            for p in [p, square(0.19, 0.81)].iter().take(1 + pale as usize) {
                for k in 0..4 {
                    gizmos.line(p[k], p[(k + 1) % 4], col);
                }
            }
            if self.open {
                gizmos.line(p[0], p[2], col.with_alpha(glow * 0.6));
                gizmos.line(p[1], p[3], col.with_alpha(glow * 0.6));
            }
        }
    }
}

/// The page with the longest maze on every map. Returns true when closed.
#[allow(clippy::too_many_arguments)]
pub fn mazes(ctx: &egui::Context, area: Rect, bal: &Balance, maps: &[MapDef], save: &mut Save, store: bool, t: f32, clicked: &mut bool) -> bool {
    use crate::nav::{self, Group, NavExt};
    use crate::ui::{small, DIM, INFO, TEXT};
    use egui::{RichText, Vec2 as V2};
    nav::group(ctx, Group::Modal);
    crate::menus::dim_behind(ctx, area, "mazes_dim");
    let card = V2::new(216.0, 266.0);
    let per_row = (((area.width() - 90.0) / (card.x + 10.0)).floor() as usize).clamp(2, 5);
    let h = (area.height() - 200.0).clamp(240.0, 2.0 * card.y + 14.0);
    let mut close = false;
    let mut pick = None;
    egui::Area::new("mazes".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        crate::menus::frame().show(ui, |ui| {
            ui.set_width(per_row as f32 * (card.x + 10.0) + 10.0);
            ui.label(RichText::new("Longest Mazes").family(heading()).size(30.0).color(GOLD));
            small(ui, "The longest path you've built on each map, once it has held for a wave.", TEXT);
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).show(ui, |ui| {
                nav::scroll(ui);
                ui.spacing_mut().item_spacing = V2::splat(10.0);
                for row in maps.chunks(per_row) {
                    ui.horizontal(|ui| {
                        for m in row {
                            ui.allocate_ui_with_layout(card, egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.set_min_size(card);
                                let best = save.mazes.get(&m.name);
                                let (r, _) = ui.allocate_exact_size(V2::new(card.x, 160.0), egui::Sense::hover());
                                let scene = best.and_then(|b| drawn(ui.ctx(), b, m, bal));
                                let wide = m.w as f32 * (r.width() / m.w as f32).min(r.height() / m.h as f32);
                                let at = Rect::from_center_size(r.center(), V2::new(wide, r.height()));
                                match &scene {
                                    Some(s) => { crate::ui::maze_picture(ui.painter(), bal, m, s, None, at, t); }
                                    None => crate::ui::minimap(ui.painter(), m, &[], at, t, true),
                                }
                                ui.label(RichText::new(&m.name).family(heading()).size(16.0).color(if scene.is_some() { GOLD } else { DIM }));
                                let Some((b, _)) = best.zip(scene) else {
                                    small(ui, "No maze yet", DIM);
                                    return;
                                };
                                small(ui, format!("Path {:.1}×  ·  {} cells", b.times(), b.path), TEXT);
                                small(ui, format!("{} · {} waves · {}", b.diff, b.waves, b.date), DIM);
                                let same = save.plans.get(&m.name).is_some_and(|p| *p == b.plan());
                                // Once more brings back what it took the place of.
                                let id = egui::Id::new(("plan_before", &m.name));
                                let before = ui.data(|d| d.get_temp::<Option<Vec<usize>>>(id)).filter(|_| same);
                                let on = !same || before.is_some();
                                let label = match (&before, same) { (Some(_), _) => "Your plan now. Undo?", (_, true) => "Your plan here", _ => "Use as plan" };
                                let button = egui::Button::new(RichText::new(label).size(13.5).color(if on { INFO } else { DIM }));
                                ui.add_space(4.0);
                                if ui.add_enabled_ui(on, |ui| ui.add_sized([card.x - 4.0, 26.0], button)).inner.nav_clicked() {
                                    let next = before.unwrap_or_else(|| {
                                        ui.data_mut(|d| d.insert_temp(id, save.plans.get(&m.name).cloned()));
                                        Some(b.plan())
                                    });
                                    pick = Some((m.name.clone(), next));
                                }
                            });
                        }
                    });
                }
            });
            ui.add_space(10.0);
            ui.vertical_centered(|ui| close = crate::menus::big_button(ui, "Back", 200.0, clicked));
        });
    });
    if let Some((map, cells)) = pick {
        match cells {
            Some(c) => { save.plans.insert(map, c); }
            None => { save.plans.remove(&map); }
        }
        *clicked = true;
        if store {
            save.store();
        }
    }
    close
}

/// A kept maze, worked out once and remembered.
fn drawn(ctx: &egui::Context, b: &Maze, m: &MapDef, bal: &Balance) -> Option<std::sync::Arc<Scene>> {
    let id = egui::Id::new(("maze", &m.name));
    if let Some((of, s)) = ctx.data(|d| d.get_temp::<(Maze, Option<std::sync::Arc<Scene>>)>(id)) && of == *b {
        return s;
    }
    let s = b.scene(m, bal).map(std::sync::Arc::new);
    ctx.data_mut(|d| d.insert_temp(id, (b.clone(), s.clone())));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_mark_and_erase_and_never_close_the_path() {
        let mut g = Game::with_options(Balance::load().0, MapDef::load_all().0[0].clone(), 0, 20, vec![], Some(1));
        let mut p = Planner { open: true, ..default() };
        let (w, h) = (g.map.w, g.map.h);
        // A wall straight across the board, wherever the path runs: one gap has to stay.
        for y in [h / 2, h / 2 + 2] {
            p.press(&mut g, (0, y), false);
            p.drag(&mut g, (w - 1, y));
            p.release();
        }
        assert!(p.cells.len() > w as usize);
        assert!(p.cells.iter().all(|&i| buildable(&g, i)));
        let route = g.plan_route(&|i| p.has(i)).expect("still open");
        assert_eq!(p.route.as_ref(), Some(&route));
        assert!(route.len() > g.route.len());
        // Starting on a marked cell erases.
        let all = p.cells.clone();
        let first = g.cell_of(*all.iter().next().unwrap());
        p.press(&mut g, first, false);
        assert!(!p.has(g.idx(first)));
        p.clear_or_undo();
        assert!(p.cells.is_empty());
        p.clear_or_undo();
        assert_eq!(p.cells.len(), all.len() - 1);
        // What gets built is no longer an outline.
        let i = *p.cells.iter().find(|&&i| g.can_place(g.cell_of(i)).is_ok()).unwrap();
        g.place(g.cell_of(i));
        assert!(p.has(i) && p.open_cells(&g).all(|k| k != i));
    }
}
