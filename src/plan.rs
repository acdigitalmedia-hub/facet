//! The maze planner: a sketch of a maze on the board, with the path it would make. Each map has
//! one plan. It's kept in the save and shown as outlines to build along.

use std::collections::BTreeSet;

use bevy::prelude::*;
use bevy_egui::egui::{self, Align2, Color32, Pos2, Rect, Stroke};
use facet_core::game::{Game, Occ, Phase};
use facet_core::path::Cell;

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
        let n = (c.0 - from.0).abs().max((c.1 - from.1).abs());
        for k in 1..=n {
            let step = |a: i32, b: i32| a + ((b - a) as f32 * k as f32 / n as f32).round() as i32;
            self.set(g, (step(from.0, c.0), step(from.1, c.1)), on);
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
        let col = LinearRgba::rgb(0.25, 0.75, 1.6).with_alpha(glow);
        for i in self.open_cells(g) {
            let c = g.cell_of(i);
            let (x, z) = (c.0 as f32, c.1 as f32);
            let y = ground(x + 0.5, z + 0.5) + 0.1;
            let (a, b) = (0.14, 0.86);
            let p = [Vec3::new(x + a, y, z + a), Vec3::new(x + b, y, z + a), Vec3::new(x + b, y, z + b), Vec3::new(x + a, y, z + b)];
            for k in 0..4 {
                gizmos.line(p[k], p[(k + 1) % 4], col);
            }
            if self.open {
                gizmos.line(p[0], p[2], col.with_alpha(glow * 0.6));
                gizmos.line(p[1], p[3], col.with_alpha(glow * 0.6));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet_core::data::{Balance, MapDef};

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
