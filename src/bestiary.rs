//! The Bestiary: every enemy with its picture, its tricks and what works against it, and the
//! card that introduces an enemy the first time it's about to come.

use bevy_egui::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2 as V2};
use facet_core::data::{Balance, WaveKind};
use facet_core::game::Phase;
use facet_core::save::Save;

use crate::Sim;
use crate::nav::{self, Group, NavExt};
use crate::ui::{BAD, DIM, GOLD, GOOD, INFO, TEXT, UiState, alpha, bold, heading, lerp32, small};

/// The side of the pictures in `assets/bestiary/`.
const PIC: usize = 224;
/// How long the card stays, and how long it takes to come and go.
const CARD_SECS: f32 = 12.0;
const CARD_EASE: f32 = 0.35;

/// An enemy's picture, once it's there.
fn picture(ctx: &egui::Context, k: &WaveKind) -> Option<egui::TextureHandle> {
    let file = std::path::Path::new(&crate::asset_dir()).join(format!("bestiary/{}.png", crate::portraits::file(k)));
    crate::ui::pictured_at(ctx, ("enemy", crate::portraits::file(k)), PIC, move |size| {
        use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
        let bytes = std::fs::read(&file).ok()?;
        let image = Image::from_buffer(&bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, Default::default()).ok()?;
        image.data.filter(|d| d.len() == size * size * 4)
    })
}

/// The enemy on a round of its own colour; only its outline if it's still unknown.
pub(crate) fn portrait(p: &egui::Painter, c: Pos2, r: f32, k: &WaveKind, met: bool) {
    let own = Color32::from_rgb(k.color[0], k.color[1], k.color[2]);
    let back = if met { lerp32(own, Color32::from_rgb(20, 18, 16), 0.72) } else { Color32::from_rgb(30, 27, 24) };
    p.circle_filled(c, r, back);
    let rim = if !met { alpha(DIM, 0.3) } else if k.boss { BAD } else if k.elite { GOLD } else { lerp32(own, Color32::BLACK, 0.25) };
    p.circle_stroke(c, r, Stroke::new((r * 0.045).max(1.5), rim));
    if let Some(tex) = picture(p.ctx(), k) {
        let at = Rect::from_center_size(c, V2::splat(r * 1.6));
        p.image(tex.id(), at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), if met { Color32::WHITE } else { Color32::from_rgb(8, 7, 6) });
    }
    if !met {
        p.text(c, Align2::CENTER_CENTER, "?", FontId::new(r * 0.8, heading()), alpha(DIM, 0.9));
    }
}

/// What sets it apart, in a word or two each.
fn traits(k: &WaveKind) -> Vec<(&'static str, Color32)> {
    let mut v = Vec::new();
    let mut add = |on: bool, t, c| if on { v.push((t, c)) };
    add(k.boss, "Boss", BAD);
    add(k.elite, "Elite", GOLD);
    add(k.air, "Flies", INFO);
    add(k.invisible, "Invisible", INFO);
    add(k.immune, "Immune to slow, poison and shred", INFO);
    add(k.unslowable && !k.immune, "Can't be slowed", INFO);
    add(k.shield > 0.0, "Shield", INFO);
    add(k.heal > 0.0, "Heals others", INFO);
    add(k.regen > 0.0, "Regenerates", INFO);
    add(k.sprint > 0.0, "Sprints", INFO);
    add(k.blink > 0.0, "Vanishes", INFO);
    add(k.revive > 0.0, "Rises again", INFO);
    add(k.split_into.is_some(), "Splits", INFO);
    add(k.summon.is_some(), "Summons", INFO);
    add(k.rally > 0.0, "Rallies others", INFO);
    v
}

fn chips(ui: &mut egui::Ui, k: &WaveKind) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = V2::new(5.0, 5.0);
        for (t, col) in traits(k) {
            egui::Frame::new().fill(alpha(col, 0.13)).stroke(Stroke::new(1.0, alpha(col, 0.55))).corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                ui.label(RichText::new(t).size(12.5).color(col));
            });
        }
    });
}

/// One to five for how an enemy compares with the others.
fn rating(v: f32, steps: [f32; 4]) -> usize {
    1 + steps.iter().filter(|&&s| v > s).count()
}

/// A line of five diamonds.
fn pips(ui: &mut egui::Ui, name: &str, n: usize, col: Color32) {
    let (r, _) = ui.allocate_exact_size(V2::new(200.0, 18.0), Sense::hover());
    let p = ui.painter();
    p.text(r.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(14.0), DIM);
    for i in 0..5 {
        let c = Pos2::new(r.min.x + 78.0 + i as f32 * 17.0, r.center().y);
        let pts = vec![c + V2::new(0.0, -6.5), c + V2::new(5.5, 0.0), c + V2::new(0.0, 6.5), c + V2::new(-5.5, 0.0)];
        if i < n {
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        } else {
            p.add(Shape::closed_line(pts, Stroke::new(1.0, alpha(DIM, 0.5))));
        }
    }
}

/// Where an enemy is first met: the wave and run length, or what it comes out of.
fn whereabouts(bal: &Balance, kind: usize) -> String {
    let mut lengths = bal.waves.lengths.clone();
    lengths.sort_unstable_by_key(|&l| (l < bal.wave_count(), l));
    for l in lengths {
        if let Some(w) = (0..l).find(|&w| {
            bal.mix_for_wave(w, l).map_or(bal.kind_for_wave(w, l) == kind, |m| m.iter().any(|p| p.0 == kind))
        }) {
            return if l == bal.wave_count() { format!("First comes on wave {}", w + 1) } else { format!("First comes on wave {} of a {l}-wave run", w + 1) };
        }
    }
    let parent = bal.waves.kinds.iter().find(|k| k.split_kind == Some(kind) || k.summon_kind == Some(kind));
    match parent {
        Some(p) => format!("Comes with the {}", p.name),
        None => "Only comes in endless play".into(),
    }
}

/// The page. Returns true when closed.
pub fn page(ctx: &egui::Context, area: Rect, bal: &Balance, save: &Save, chosen: &mut Option<usize>, clicked: &mut bool) -> bool {
    nav::group(ctx, Group::Modal);
    crate::menus::dim_behind(ctx, area, "bestiary_dim");
    let kinds = &bal.waves.kinds;
    let met = |k: &WaveKind| save.trophies.met.contains(&k.name);
    let slain = |k: &WaveKind| save.trophies.slain.get(&k.name).copied().unwrap_or(0);
    let (side, cell) = (290.0, 82.0);
    let per_row = (((area.width() - 60.0).min(1060.0) - side - 80.0) / cell).floor().max(3.0) as usize;
    let grid_w = per_row as f32 * cell + 14.0;
    let h = (area.height() - 190.0).clamp(240.0, 620.0);
    let mut close = false;
    egui::Area::new("bestiary".into()).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(area.center()).show(ctx, |ui| {
        crate::menus::frame().show(ui, |ui| {
            ui.set_width(grid_w + side + 24.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Bestiary").family(heading()).size(30.0).color(GOLD));
                ui.add_space(14.0);
                ui.label(RichText::new(format!("{} of {} enemies met", kinds.iter().filter(|k| met(k)).count(), kinds.len())).size(14.5).color(DIM));
            });
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(V2::new(grid_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).auto_shrink([false, false]).show(ui, |ui| {
                        nav::scroll(ui);
                        ui.spacing_mut().item_spacing = V2::ZERO;
                        let groups: [(&str, fn(&WaveKind) -> bool); 3] = [("The Horde", |k| !k.boss && !k.elite), ("Elites", |k| k.elite), ("Bosses", |k| k.boss)];
                        for (title, of) in groups {
                            ui.label(RichText::new(title).family(heading()).size(17.0).color(lerp32(GOLD, TEXT, 0.3)));
                            ui.add_space(4.0);
                            let all: Vec<usize> = (0..kinds.len()).filter(|&i| of(&kinds[i])).collect();
                            for row in all.chunks(per_row) {
                                ui.horizontal(|ui| {
                                    for &i in row {
                                        let k = &kinds[i];
                                        let (r, resp) = ui.allocate_exact_size(V2::new(cell, 90.0), Sense::click());
                                        if resp.nav_clicked() {
                                            *chosen = Some(i);
                                            *clicked = true;
                                        } else if nav::focused(&resp) {
                                            *chosen = Some(i);
                                        }
                                        let p = ui.painter();
                                        if *chosen == Some(i) || resp.hovered() {
                                            p.rect_filled(r.shrink(1.0), CornerRadius::same(5), alpha(GOLD, if *chosen == Some(i) { 0.16 } else { 0.07 }));
                                        }
                                        portrait(p, Pos2::new(r.center().x, r.min.y + 38.0), 32.0, k, met(k));
                                        let name = if met(k) { k.name.as_str() } else { "Unknown" };
                                        // (The longest names have to fit under their picture.)
                                        let mut size = 12.0;
                                        let mut text = p.layout_no_wrap(name.into(), FontId::proportional(size), if met(k) { TEXT } else { alpha(DIM, 0.7) });
                                        if text.size().x > cell - 4.0 {
                                            size *= (cell - 4.0) / text.size().x;
                                            text = p.layout_no_wrap(name.into(), FontId::proportional(size), if met(k) { TEXT } else { DIM });
                                        }
                                        p.galley(Pos2::new(r.center().x - text.size().x / 2.0, r.min.y + 73.0), text, TEXT);
                                    }
                                });
                            }
                            ui.add_space(8.0);
                        }
                    });
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_width(side);
                    let i = chosen.filter(|&i| i < kinds.len()).or_else(|| kinds.iter().position(met)).unwrap_or(0);
                    let k = &kinds[i];
                    let known = met(k);
                    let (r, _) = ui.allocate_exact_size(V2::new(side, 176.0), Sense::hover());
                    portrait(ui.painter(), r.center(), 84.0, k, known);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(if known { k.name.as_str() } else { "Unknown" }).family(heading()).size(24.0).color(if known { GOLD } else { DIM }));
                        small(ui, whereabouts(bal, i), DIM);
                    });
                    ui.add_space(6.0);
                    if !known {
                        ui.vertical_centered(|ui| ui.label(RichText::new("You haven't met this one yet.").size(15.0).color(TEXT)));
                        return;
                    }
                    chips(ui, k);
                    ui.add_space(4.0);
                    if !k.desc.is_empty() {
                        ui.label(RichText::new(&k.desc).size(14.5).color(TEXT));
                        ui.add_space(2.0);
                    }
                    ui.label(RichText::new(&k.tip).size(14.5).color(lerp32(GOOD, TEXT, 0.35)));
                    ui.add_space(6.0);
                    let hp = if k.boss { rating(k.hp_mult, [5.0, 6.0, 7.5, 9.0]) } else { rating(k.hp_mult, [0.4, 0.7, 1.0, 1.25]) };
                    pips(ui, if k.boss { "Health*" } else { "Health" }, hp, BAD);
                    pips(ui, "Speed", rating(k.speed_mult, [0.7, 0.9, 1.05, 1.25]), GOLD);
                    pips(ui, "Armor", if k.armor <= 0.0 { 0 } else { rating(k.armor, [1.0, 2.0, 4.0, 6.0]) }, INFO);
                    if k.boss {
                        small(ui, "* Next to other bosses", DIM);
                    }
                    ui.add_space(4.0);
                    let n = slain(k);
                    ui.label(RichText::new(if n == 0 { "None defeated yet".to_string() } else { format!("{n} defeated") }).family(bold()).size(14.5).color(if n == 0 { DIM } else { TEXT }));
                });
            });
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                close = crate::menus::big_button(ui, "Back", 200.0, clicked);
            });
        });
    });
    close
}

/// The enemy the card is about, the wave it's coming on, and since when it shows.
#[derive(Clone, Copy)]
pub struct Card {
    kind: usize,
    wave: u32,
    since: f32,
}

/// Before a wave with an enemy never faced before: who's coming, and what works against it.
/// Stays for a while under the box at the top left, and lets clicks through.
pub fn card(ctx: &egui::Context, sim: &Sim, st: &mut UiState, view: Rect, t: f32) {
    let g = &sim.game;
    if !matches!(g.phase, Phase::Build | Phase::Choose) || g.exhibition() {
        st.card = None;
        return;
    }
    if st.card.is_none_or(|c| c.wave != g.wave) {
        let kinds = &g.bal.waves.kinds;
        let new = g.kinds_of_wave(g.wave).into_iter().filter(|&k| !sim.save.trophies.met.contains(&kinds[k].name)).max_by_key(|&k| kinds[k].boss);
        let Some(kind) = new else {
            st.card = None;
            return;
        };
        st.card = Some(Card { kind, wave: g.wave, since: t });
    }
    let Some(c) = st.card else { return };
    let age = t - c.since;
    if age > CARD_SECS {
        return;
    }
    let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
    let a = ease(age / CARD_EASE).min(ease((CARD_SECS - age) / CARD_EASE));
    let k = &g.bal.waves.kinds[c.kind];
    let top = view.min.y + st.hud_h + 20.0;
    let w = 300.0f32.min(view.width() * 0.45);
    let id = egui::Id::new("enemy_card");
    let was = ctx.data(|d| d.get_temp::<Rect>(id));
    // Out of the way of whatever is under it.
    let over = was.is_some_and(|r| ctx.pointer_hover_pos().is_some_and(|p| r.contains(p)));
    let a = a * if over { 0.25 } else { 1.0 };
    let col = if k.boss { BAD } else { GOLD };
    let resp = egui::Area::new(id).order(egui::Order::Middle).interactable(false).fixed_pos(Pos2::new(view.min.x + 12.0 - (1.0 - a.max(if over { 1.0 } else { 0.0 })) * 40.0, top)).show(ctx, |ui| {
        ui.set_opacity(a);
        egui::Frame::new().fill(Color32::from_rgba_unmultiplied(12, 11, 10, 228)).inner_margin(Margin::same(10)).stroke(Stroke::new(1.2, alpha(col, 0.6))).corner_radius(CornerRadius::same(5)).show(ui, |ui| {
            ui.set_width(w);
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(V2::splat(76.0), Sense::hover());
                portrait(ui.painter(), r.center(), 37.0, k, true);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new(if k.boss { "New boss next wave" } else { "New enemy next wave" }).size(12.5).color(col));
                    ui.label(RichText::new(&k.name).family(heading()).size(20.0).color(TEXT));
                    let what: Vec<&str> = traits(k).into_iter().map(|t| t.0).filter(|t| *t != "Boss").collect();
                    if !what.is_empty() {
                        ui.label(RichText::new(what.join(" · ")).size(13.0).color(INFO));
                    }
                });
            });
            ui.add_space(3.0);
            ui.label(RichText::new(&k.tip).size(13.5).color(lerp32(TEXT, DIM, 0.15)));
        });
    });
    ctx.data_mut(|d| d.insert_temp(id, resp.response.rect));
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every enemy has a picture of the right size, and somewhere it comes from.
    #[test]
    fn every_enemy_has_a_picture_and_a_place() {
        let (bal, _) = Balance::load();
        for (i, k) in bal.waves.kinds.iter().enumerate() {
            let bytes = std::fs::read(format!("assets/bestiary/{}.png", crate::portraits::file(k))).unwrap_or_else(|_| panic!("no picture of {} (scripts/portraits.py makes them)", k.name));
            let side = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!((side(16), side(20)), (PIC, PIC), "{}", k.name);
            assert!(!whereabouts(&bal, i).contains("endless"), "{}: {}", k.name, whereabouts(&bal, i));
        }
        let at = |n: &str| whereabouts(&bal, bal.waves.kinds.iter().position(|k| k.name == n).unwrap());
        assert_eq!(at("Shades"), "First comes on wave 11");
        assert_eq!(at("Slimes"), "First comes on wave 21 of a 30-wave run");
        assert_eq!(at("Drakes"), "Comes with the Elder Dragon");
    }
}
