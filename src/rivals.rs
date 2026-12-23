//! Racing, on screen: what the rivals are up to while you play. Your place in the field
//! (flashing when it changes), notices when a rival forges a special, runs out of lives or
//! finishes, and a strip after each wave with what everyone lost on it. Also runs Last One
//! Standing: on into endless past the last wave, and the call when only you are left.

use std::collections::HashMap;

use bevy_egui::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2 as V2};
use facet_core::bot::Skill;
use facet_core::game::{Contest, Event, LIFE_PENALTY, Phase, clock_text};
use facet_core::race::{self, News};

use crate::audio::Audio;
use crate::ui::{BAD, DIM, GOLD, GOOD, TEXT, alpha, bold, heading, skill_color};
use crate::Sim;

/// How long a notice stays up (seconds).
pub const NOTE_SECS: f32 = 6.0;
/// How long the wave results strip stays up.
const STRIP_SECS: f32 = 8.0;
/// At most this many notices at once (the oldest go first).
const MAX_NOTES: usize = 4;

pub struct Note {
    pub text: String,
    pub who: Option<Skill>,
    pub color: Color32,
    pub at: f32,
    forge: Option<(String, usize)>,
}

/// Race state for the interface; reset with each run.
#[derive(Default)]
pub struct RaceUi {
    /// Your place (1-based; 0 = not known yet), when it last changed and which way.
    pub rank: usize,
    pub rank_at: f32,
    pub rank_dir: i32,
    pub notes: Vec<Note>,
    /// Lives lost by each board ("You" or a rival's name) on each wave (0-based).
    pub lost: HashMap<(String, u32), i32>,
    /// The wave whose results are showing, and since when.
    pub strip: Option<(u32, f32)>,
    /// When each board last lost lives (its scoreboard row flashes).
    pub flash: HashMap<String, f32>,
    /// Your wave (0-based) and lives when it started.
    start: Option<(u32, i32)>,
    /// Last One Standing: the moment you became the last one has been announced.
    pub last_called: bool,
}

impl RaceUi {
    fn note(&mut self, text: String, who: Option<Skill>, color: Color32, t: f32) {
        self.notes.push(Note { text, who, color, at: t, forge: None });
        if self.notes.len() > MAX_NOTES {
            self.notes.remove(0);
        }
    }
}

/// Reads the rivals' news and the player's wave results; keeps Last One Standing going.
/// Called every frame while playing.
pub fn update(sim: &mut Sim, race_ui: &mut RaceUi, audio: &mut Audio) {
    if sim.rivals.is_empty() {
        return;
    }
    let t = sim.time;
    let g = &sim.game;
    // A wave already underway (a resumed run) counts from now.
    if race_ui.start.is_none() && g.phase == Phase::Wave {
        race_ui.start = Some((g.wave, g.lives));
    }
    // The player's own wave results.
    for e in &g.events {
        match e {
            Event::WaveStart { .. } => race_ui.start = Some((g.wave, g.lives)),
            Event::WaveClear | Event::Victory | Event::Defeat => {
                if let Some((w, lives)) = race_ui.start.take() {
                    race_ui.lost.insert(("You".into(), w), lives - g.lives.max(0));
                    if lives > g.lives {
                        race_ui.flash.insert("You".into(), t);
                    }
                    if !matches!(e, Event::Defeat) {
                        race_ui.strip = Some((w, t));
                    }
                }
            }
            _ => {}
        }
    }
    let length = g.length;
    let race = g.contest == Contest::Race;
    for r in &mut sim.rivals {
        let (name, skill) = (r.name.clone(), r.skill);
        let col = skill_color(skill);
        for n in r.take_news() {
            match n {
                News::Forged(special) => {
                    let mut count = 1;
                    if let Some(i) = race_ui.notes.iter().position(|n| t - n.at < NOTE_SECS && n.forge.as_ref().is_some_and(|(owner, _)| *owner == name)) {
                        count += race_ui.notes.remove(i).forge.unwrap().1;
                    }
                    let text = if count == 1 { format!("{name} forged {special}") } else { format!("{name} forged {count} specials") };
                    race_ui.note(text, Some(skill), col, t);
                    race_ui.notes.last_mut().unwrap().forge = Some((name.clone(), count));
                }
                News::WaveDone { wave, lost } => {
                    race_ui.lost.insert((name.clone(), wave), lost);
                    if lost > 0 {
                        race_ui.flash.insert(name.clone(), t);
                    }
                }
                News::Out { wave } => {
                    race_ui.note(format!("{name} is out on wave {wave}!"), Some(skill), BAD, t);
                    audio.rival_out();
                }
                News::Finished => {
                    let text = match r.status().time {
                        Some(time) if race => format!("{name} finished in {}!", clock_text(time)),
                        _ => format!("{name} cleared all {length} waves"),
                    };
                    race_ui.note(text, Some(skill), GOOD, t);
                }
            }
        }
    }

    // Your place in the field.
    let rows = race::standings("You", &sim.game, &sim.rivals);
    let (rank, _) = race::rank(&rows);
    if race_ui.rank != 0 && rank != race_ui.rank && !sim.game.events.iter().any(|e| matches!(e, Event::Defeat)) {
        race_ui.rank_dir = if rank < race_ui.rank { 1 } else { -1 };
        race_ui.rank_at = t;
        audio.rank(race_ui.rank_dir > 0);
    }
    race_ui.rank = rank;

    // Last One Standing: clearing the run's waves doesn't end it while a rival is still in.
    let g = &mut sim.game;
    if g.contest == Contest::LastStanding {
        let rivals_in = sim.rivals.iter().any(|r| !r.status().out);
        if g.phase == Phase::Victory && !g.endless && rivals_in {
            g.continue_endless();
            g.flash("On into endless: the last one standing wins!");
        }
        if !race_ui.last_called && !rivals_in && g.phase != Phase::GameOver {
            race_ui.last_called = true;
            race_ui.note("You're the last one standing!".into(), None, GOLD, t);
            audio.fanfare();
        }
    }
}

/// Your place, for the HUD: "2nd of 4", flashing for a moment after it changes.
pub fn rank_line(ui: &mut egui::Ui, race_ui: &RaceUi, sim: &Sim, t: f32) {
    if sim.rivals.is_empty() || race_ui.rank == 0 {
        return;
    }
    let n = sim.rivals.len() + 1;
    let age = t - race_ui.rank_at;
    let flash = if race_ui.rank_at > 0.0 && age < 2.5 { (1.0 - age / 2.5) * (0.5 + 0.5 * (age * 9.0).cos()) } else { 0.0 };
    let base = if race_ui.rank == 1 { GOLD } else { TEXT };
    let hit = if race_ui.rank_dir > 0 { GOOD } else { BAD };
    let col = crate::ui::lerp32(base, hit, flash.clamp(0.0, 1.0));
    let mut text = format!("{} of {n}", race::ordinal(race_ui.rank));
    if flash > 0.0 {
        text.push_str(if race_ui.rank_dir > 0 { "  ▲" } else { "  ▼" });
    }
    let what = sim.game.contest.name();
    ui.label(egui::RichText::new(text).family(bold()).size(18.0).color(col)).on_hover_text(format!("Your place in the race ({what})."));
}

pub fn race_clock(ui: &mut egui::Ui, sim: &Sim) {
    if sim.game.contest == Contest::Race && !sim.rivals.is_empty() {
        // The race clock: your time so far (or your finish, with the lives penalty).
        let st = &sim.game.stats;
        let (shown, tip) = match st.race_time() {
            Some(t) => (format!("Time {}", clock_text(t)), format!("Your race time: {} plus {}s per life lost.", clock_text(st.finish.map_or(t, |f| f as f32)), LIFE_PENALTY)),
            None => (format!("Clock {}", clock_text(st.clock as f32)), format!("Building runs at 1×. Fast-forward advances all boards together. Each life lost adds {LIFE_PENALTY}s.")),
        };
        let col = if sim.game.hold { DIM } else { TEXT };
        ui.label(egui::RichText::new(shown).family(bold()).size(14.0).color(col)).on_hover_text(tip);
    }
}

/// Rival notices, top right under the speed buttons.
pub fn notes(ctx: &egui::Context, race_ui: &mut RaceUi, view: Rect, t: f32) {
    race_ui.notes.retain(|n| t - n.at < NOTE_SECS);
    if race_ui.notes.is_empty() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rival_notes")));
    let mut y = view.min.y + 64.0;
    for n in race_ui.notes.iter().rev() {
        let age = t - n.at;
        let a = (age / 0.25).min(1.0).min((NOTE_SECS - age) / 0.6).clamp(0.0, 1.0);
        let slide = (1.0 - (age / 0.25).min(1.0)) * 30.0;
        let g = painter.layout_no_wrap(n.text.clone(), FontId::proportional(15.0), alpha(TEXT, a));
        let tag = n.who.map(|s| painter.layout_no_wrap(s.name().to_string(), FontId::proportional(11.5), alpha(skill_color(s), a)));
        let w = g.size().x.max(tag.as_ref().map_or(0.0, |t| t.size().x)) + 30.0;
        let h = g.size().y + tag.as_ref().map_or(0.0, |t| t.size().y) + 12.0;
        let r = Rect::from_min_size(Pos2::new(view.max.x - 12.0 - w + slide, y), V2::new(w, h));
        painter.rect_filled(r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(12, 11, 10, (220.0 * a) as u8));
        painter.rect_filled(Rect::from_min_size(r.min, V2::new(4.0, h)), CornerRadius::same(2), alpha(n.color, a));
        painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, alpha(n.color, 0.45 * a)), egui::StrokeKind::Inside);
        let mut ty = r.min.y + 6.0;
        if let Some(tag) = tag {
            let th = tag.size().y;
            painter.galley(Pos2::new(r.min.x + 16.0, ty), tag, TEXT);
            ty += th;
        }
        painter.galley(Pos2::new(r.min.x + 16.0, ty), g, TEXT);
        y += h + 6.0;
    }
    ctx.request_repaint();
}

/// After each wave: what every board lost on it, top centre.
pub fn wave_strip(ctx: &egui::Context, race_ui: &mut RaceUi, sim: &Sim, view: Rect, t: f32) {
    let Some((wave, at)) = race_ui.strip else { return };
    let age = t - at;
    if age > STRIP_SECS || sim.rivals.is_empty() {
        race_ui.strip = None;
        return;
    }
    let a = (age / 0.3).min(1.0).min((STRIP_SECS - age) / 0.6).clamp(0.0, 1.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("wave_strip")));
    let rows = race::standings("You", &sim.game, &sim.rivals);
    let head = painter.layout_no_wrap(format!("Wave {}", wave + 1), FontId::new(17.0, heading()), alpha(GOLD, a));
    // One cell per board: name over its result.
    let cells: Vec<_> = rows
        .iter()
        .map(|s| {
            let key = if s.player { "You".to_string() } else { s.name.clone() };
            let (res, col) = match race_ui.lost.get(&(key.clone(), wave)) {
                Some(0) => ("Clean".to_string(), GOOD),
                Some(n) => (format!("−{n}"), BAD),
                None if s.status.out && s.status.wave <= wave + 1 => ("Out".to_string(), DIM),
                None => ("…".to_string(), DIM),
            };
            let name_col = if s.player { GOLD } else { s.skill.map_or(TEXT, skill_color) };
            let n = painter.layout_no_wrap(key, FontId::proportional(13.0), alpha(name_col, a));
            let r = painter.layout_no_wrap(res, FontId::new(16.0, bold()), alpha(col, a));
            (n, r)
        })
        .collect();
    let cell_w: Vec<f32> = cells.iter().map(|(n, r)| n.size().x.max(r.size().x) + 22.0).collect();
    let w = head.size().x + 28.0 + cell_w.iter().sum::<f32>();
    let h = 46.0;
    let r = Rect::from_center_size(Pos2::new(view.center().x, view.min.y + 172.0), V2::new(w, h));
    painter.rect_filled(r, CornerRadius::same(6), Color32::from_rgba_unmultiplied(12, 11, 10, (225.0 * a) as u8));
    painter.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, alpha(GOLD, 0.4 * a)), egui::StrokeKind::Inside);
    let hs = head.size();
    painter.galley(Pos2::new(r.min.x + 14.0, r.center().y - hs.y / 2.0), head, TEXT);
    let mut x = r.min.x + 14.0 + hs.x + 14.0;
    for ((n, res), cw) in cells.into_iter().zip(cell_w) {
        painter.line_segment([Pos2::new(x, r.min.y + 8.0), Pos2::new(x, r.max.y - 8.0)], Stroke::new(1.0, alpha(DIM, 0.3 * a)));
        let cx = x + cw / 2.0;
        let (ns, rs) = (n.size(), res.size());
        painter.galley(Pos2::new(cx - ns.x / 2.0, r.min.y + 5.0), n, TEXT);
        painter.galley(Pos2::new(cx - rs.x / 2.0, r.max.y - rs.y - 5.0), res, TEXT);
        x += cw;
    }
    ctx.request_repaint();
}
