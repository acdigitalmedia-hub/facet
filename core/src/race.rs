//! Race mode: computer rivals play the same map, rules and gem rolls on their own boards,
//! wave for wave with the player.
//!
//! Each rival is a full [`Game`] driven by a [`bot`] skill. A rival may build ahead (its
//! placements run on a background thread, so the expert's thinking never stalls a frame),
//! but it only keeps a gem, which starts its wave, once the player has started that wave
//! too. While waves run, rivals step in lockstep with the player's simulation. A rival whose
//! maze is longer, or who is losing, can fall behind; nobody gets ahead of the player.
//!
//! When the player's run ends, the rest of the field is played out at full speed so the
//! final standings are known.
//!
//! The field is any lineup of 1–[`MAX_RIVALS`] skills. How it's ranked depends on the
//! [`Contest`]: a Showdown plays the run's waves, Last One Standing plays on into endless
//! until one board is left. Rivals report what happens on their boards as [`News`].
//!
//! A [`Contest::Race`] has no lockstep: everyone runs on one shared clock (one tick per
//! player step) and the first to clear every wave wins. Rivals still think in milliseconds,
//! so they're paced instead: each round they take [`pace`] game seconds to place their gems
//! and choose, before their wave can start.

use std::thread::JoinHandle;

use crate::bot::{self, Skill};
use crate::game::{Contest, Game, Kind, Occ, Phase, STEP};

/// What a rival's board looks like for the scoreboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    /// Waves cleared.
    pub cleared: u32,
    /// The wave being fought (or prepared), 1-based.
    pub wave: u32,
    pub lives: i32,
    pub kills: u32,
    pub fighting: bool,
    /// Out of lives.
    pub out: bool,
    /// Cleared every wave of the run.
    pub won: bool,
    /// Seconds into the current wave; for a board that's out, how long it held its last wave.
    pub survived: f32,
    /// Damage dealt this run.
    pub damage: f64,
    /// Specials forged this run.
    pub forged: u32,
    pub powers: u32,
    pub path: usize,
    pub spent: Option<u32>,
    /// Fixed simulation ticks, independent of thinking time and playback speed.
    pub combat_ticks: u64,
    /// Game clock (seconds), and the race time once every wave is cleared (lives lost add
    /// [`crate::game::LIFE_PENALTY`] each).
    pub clock: f32,
    pub build_time: f32,
    pub life_penalty: f32,
    pub time: Option<f32>,
}

impl Status {
    pub fn of(g: &Game) -> Status {
        Status {
            cleared: g.wave,
            wave: g.wave + 1,
            lives: g.lives.max(0),
            kills: g.total_kills,
            fighting: g.phase == Phase::Wave,
            out: g.phase == Phase::GameOver,
            // Endless from the start (Last One Standing) isn't "won" until the main waves are cleared.
            won: g.phase == Phase::Victory || (g.endless && g.wave >= g.length),
            survived: g.stats.wave_time,
            damage: g.stats.damage,
            forged: g.stats.forged,
            powers: g.stats.powers,
            path: g.route.len(),
            spent: g.stats.gold_spent,
            combat_ticks: ((g.stats.clock - g.stats.build_time) / STEP as f64).round() as u64,
            clock: g.stats.clock as f32,
            build_time: g.stats.build_time as f32,
            life_penalty: g.stats.lives_lost as f32 * crate::game::LIFE_PENALTY,
            time: g.stats.race_time(),
        }
    }
}

/// Something worth telling the player about a rival's board.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Forged a special tower (its name).
    Forged(String),
    /// Finished a wave (0-based), losing this many lives on it.
    WaveDone { wave: u32, lost: i32 },
    /// Ran out of lives on this wave (1-based).
    Out { wave: u32 },
    /// Cleared every wave of the run.
    Finished,
}

/// The most rivals in one race.
pub const MAX_RIVALS: usize = 5;

/// Skills offered as rivals, in the order the New Run page cycles through them.
pub const RIVAL_SKILLS: [Skill; 4] = [Skill::Amateur, Skill::Proficient, Skill::Expert, Skill::Mazer];

/// Rival names (gems), dealt out per race.
const NAMES: [&str; 12] = ["Opal", "Garnet", "Jasper", "Onyx", "Beryl", "Quartz", "Agate", "Jade", "Peridot", "Zircon", "Coral", "Iolite"];

/// Race: game seconds a skill takes to place one gem, and to choose its keeper. Rounds vary
/// by up to a quarter either way.
pub fn pace(s: Skill) -> (f32, f32) {
    match s {
        // Set against the user's first timed race: 4:52 building over 20 rounds (≈ 14.6 s a
        // round). The Expert builds a little quicker, the Mazer about as quick, the others slower.
        Skill::Amateur => (5.0, 5.0),
        Skill::Proficient => (3.5, 3.5),
        Skill::Expert => (2.0, 2.5),
        Skill::Mazer => (2.5, 2.5),
    }
}

/// What a skill means, in a few words.
pub fn skill_blurb(s: Skill) -> &'static str {
    match s {
        Skill::Amateur => "learning the ropes",
        Skill::Proficient => "solid and steady",
        Skill::Expert => "plans for every wave",
        Skill::Mazer => "maze first, biggest damage",
    }
}

pub struct Rival {
    pub name: String,
    pub skill: Skill,
    /// Varies the bot's small random choices between rivals of the same skill.
    pub seed: u64,
    /// Shown on screen: its simulation events and effects are kept for the renderer, which
    /// takes them, instead of being dropped each tick.
    pub watched: bool,
    /// While the worker owns the live board, this holds the last complete board for saves.
    game: Box<Game>,
    thinking: Option<JoinHandle<Box<Game>>>,
    status: Status,
    /// Lives when the current wave started.
    wave_lives: i32,
    /// Specials on the board when last counted (to name a new forge).
    specials: Vec<String>,
    news: Vec<News>,
    /// Race: build time when this round began, and clock time owed while thinking.
    round_from: Option<f64>,
    pending_ticks: u32,
}

/// Saved form of a rival (for saved runs). Rivals that were thinking are saved as they were
/// before the round's placements; they place again identically on loading.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RivalSave {
    pub name: String,
    pub skill: String,
    pub seed: u64,
    pub game: Game,
    /// Timed races must credit build time already spent before saving.
    #[serde(default)]
    pub round_from: Option<f64>,
    /// Ticks still due on the pre-placement snapshot, possibly extending into combat.
    #[serde(default)]
    pub pending_ticks: u32,
}

impl Rival {
    pub fn new(name: impl Into<String>, skill: Skill, seed: u64, game: Game) -> Rival {
        let mut r = Rival {
            name: name.into(),
            skill,
            seed,
            watched: false,
            game: Box::new(game),
            thinking: None,
            status: Status::default(),
            wave_lives: 0,
            specials: Vec::new(),
            news: Vec::new(),
            round_from: None,
            pending_ticks: 0,
        };
        r.refresh();
        r.news.clear();
        if let Some((lives, sp)) = r.game().map(|g| (g.lives, specials(g))) {
            r.wave_lives = lives;
            r.specials = sp;
        }
        r
    }

    /// What happened on this board since the last call.
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// The rival's game, unless it's mid-thought (a few milliseconds at a time).
    pub fn game(&self) -> Option<&Game> {
        self.thinking.is_none().then_some(&self.game)
    }

    /// Waits for any background thinking and returns the game.
    pub fn game_now(&mut self) -> &mut Game {
        if let Some(job) = self.thinking.take() {
            self.game = job.join().expect("rival thread panicked");
        }
        &mut self.game
    }

    /// Mutable access to the rival's game, unless it's mid-thought (for drawing its board).
    pub fn game_mut(&mut self) -> Option<&mut Game> {
        self.thinking.is_none().then_some(&mut self.game)
    }

    pub fn finished(&self) -> bool {
        // In Last One Standing only running out ends a board.
        self.status.out || (self.status.won && self.game().is_some_and(|g| !g.endless && g.contest != Contest::LastStanding))
    }

    fn refresh(&mut self) {
        let g = &self.game;
        let (old, new) = (self.status, Status::of(g));
        if new.fighting && !old.fighting {
            self.wave_lives = g.lives;
        }
        if old.fighting && !new.fighting {
            self.news.push(News::WaveDone { wave: old.cleared, lost: self.wave_lives - g.lives.max(0) });
        }
        if new.forged > old.forged {
            let now = specials(g);
            let mut before = std::mem::take(&mut self.specials);
            for n in &now {
                if let Some(k) = before.iter().position(|b| b == n) {
                    before.swap_remove(k);
                } else {
                    self.news.push(News::Forged(n.clone()));
                }
            }
            self.specials = now;
        }
        if new.out && !old.out {
            self.news.push(News::Out { wave: new.wave });
        }
        if new.won && !old.won && g.wave == g.length {
            self.news.push(News::Finished);
        }
        self.status = new;
    }

    /// One simulation tick. `player_wave` is the player's current (0-based) wave and
    /// `player_fighting` whether it is underway; `free` lifts the lockstep (the player's run
    /// is over). `endless` mirrors the player continuing past the last wave.
    pub fn tick(&mut self, player_wave: u32, player_fighting: bool, free: bool, endless: bool) {
        // A background job can span many ticks at fast-forward. Replay those exact ticks
        // once the board is ready. Polls during the free play-out aren't race ticks.
        let race = self.game.contest == Contest::Race;
        if let Some(job) = &self.thinking {
            if !job.is_finished() {
                if race && !free {
                    self.pending_ticks = self.pending_ticks.saturating_add(1);
                }
                return;
            }
            self.game_now();
        }
        self.pending_ticks = self.pending_ticks.saturating_add(1);
        // Bound catch-up work after a delayed worker or an interrupted save.
        for _ in 0..self.pending_ticks.min(128) {
            self.pending_ticks -= 1;
            self.tick_ready(player_wave, player_fighting, free, endless);
            if self.thinking.is_some() {
                break;
            }
        }
    }

    fn tick_ready(&mut self, player_wave: u32, player_fighting: bool, free: bool, endless: bool) {
        let g = &mut self.game;
        let race = g.contest == Contest::Race;
        if race && matches!(g.phase, Phase::Build | Phase::Choose) {
            // A wave advances its own clock in step(). Start timing before the first placement.
            self.round_from.get_or_insert(g.stats.build_time);
            g.tick_clock(STEP);
        }
        // A race waits for nobody; otherwise rivals keep in step with the player.
        let go = |g: &Game| race || may_start(g.wave, player_wave, player_fighting, free);
        // Nobody draws an unwatched board, so its events and effects would only pile up. (A
        // watched one's are taken each frame; the cap only matters if frames stop coming.)
        if !self.watched || g.events.len() > 4096 {
            g.events.clear();
        }
        if !self.watched {
            g.fx.clear();
        }
        match g.phase {
            Phase::Wave => {
                bot::act_as(g, self.skill, self.seed);
                g.step();
            }
            Phase::Build => {
                if g.no_room && g.placed.is_empty() {
                    if go(g) {
                        g.skip_round();
                        self.round_from = None;
                    }
                } else {
                    self.start_placement();
                    return;
                }
            }
            Phase::Choose => {
                // In a race, a round takes as long as a player of this skill would need.
                let waited = g.stats.build_time - *self.round_from.get_or_insert(g.stats.build_time);
                if go(g) && (!race || waited >= round_pace(self.skill, self.seed, g) as f64) {
                    bot::act_as(g, self.skill, self.seed);
                    self.round_from = None;
                }
            }
            Phase::Victory => {
                if endless && !race {
                    g.continue_endless();
                }
            }
            Phase::GameOver => {}
        }
        self.refresh();
    }

    fn start_placement(&mut self) {
        let g = &mut self.game;
        // Keep a save point so a wave-end autosave never has to join this job.
        // Send the live board (including watched effects) to the worker.
        let before = Box::new(g.sim_copy());
        let mut g = std::mem::replace(g, before);
        let (skill, seed) = (self.skill, self.seed);
        self.thinking = Some(std::thread::spawn(move || {
            while g.phase == Phase::Build && !(g.no_room && g.placed.is_empty()) {
                if !bot::act_as(&mut g, skill, seed) {
                    break;
                }
            }
            g
        }));
    }

    pub fn save(&self) -> RivalSave {
        RivalSave {
            name: self.name.clone(),
            skill: self.skill.name().to_string(),
            seed: self.seed,
            game: self.game.sim_copy(),
            round_from: self.round_from,
            pending_ticks: self.pending_ticks,
        }
    }

    /// Restores a saved rival; `rebind` gives it the current balance (see [`Game::rebind`]).
    pub fn load(s: RivalSave, bal: crate::data::Balance) -> Result<Rival, String> {
        let mut game = s.game;
        // Rebinding bumps the render revision, but the Amateur also seeds decisions
        // with it. A restored rival gets a new view anyway, so keep its exact revision.
        let rev = game.rev;
        game.rebind(bal)?;
        game.rev = rev;
        let skill = Skill::parse(&s.skill).ok_or("unknown rival skill")?;
        let mut rival = Rival::new(s.name, skill, s.seed, game);
        rival.round_from = s.round_from;
        if rival.game.contest == Contest::Race {
            rival.pending_ticks = s.pending_ticks;
            if rival.game.phase == Phase::Build && s.round_from.is_some() {
                // Restart the interrupted job without charging another placement tick.
                rival.start_placement();
            }
        }
        Ok(rival)
    }
}

/// Race: how long this round's building takes the rival (its gems placed, then the choice),
/// varied per round.
fn round_pace(skill: Skill, seed: u64, g: &Game) -> f32 {
    let (place, keep) = pace(skill);
    let mut x = seed ^ (g.wave as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    let vary = 0.75 + (x % 1000) as f32 / 1000.0 * 0.5;
    // Give rivals a decision budget for each three-way choice as well as placement.
    let pick = if g.draft { keep * 0.5 } else { 0.0 };
    (g.placed.len() as f32 * (place + pick) + keep) * vary
}

/// The names of the specials on a board.
fn specials(g: &Game) -> Vec<String> {
    g.grid
        .iter()
        .filter_map(|o| match o {
            Occ::Tower(t) => match t.kind {
                Kind::Special(r) => Some(g.bal.specials[r].name.clone()),
                Kind::Gem(_) => None,
            },
            _ => None,
        })
        .collect()
}

/// May a rival on `wave` start it now?
fn may_start(wave: u32, player_wave: u32, player_fighting: bool, free: bool) -> bool {
    free || wave < player_wave || (wave == player_wave && player_fighting)
}

/// Reads a lineup saved as skill names (unknown names are dropped).
pub fn parse_lineup(names: &[String]) -> Vec<Skill> {
    names.iter().filter_map(|n| Skill::parse(n)).filter(|s| RIVAL_SKILLS.contains(s)).take(MAX_RIVALS).collect()
}

/// A lineup in a few words ("vs Expert", "vs 3 rivals").
pub fn lineup_name(skills: &[Skill]) -> String {
    match skills {
        [] => "Off".into(),
        [s] => format!("vs {}", s.name()),
        _ => format!("vs {} rivals", skills.len()),
    }
}

/// Makes the rivals for a race: each gets its own copy of the player's starting game (same
/// map, difficulty, length, mutators and gem seed).
pub fn field(start: &Game, skills: &[Skill], seed: u64) -> Vec<Rival> {
    let text = serde_json::to_string(start).expect("game serializes");
    // Deal out names: a seeded shuffle, so each race has a different cast.
    let mut names = NAMES.to_vec();
    let mut x = seed | 1;
    for i in (1..names.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        names.swap(i, (x % (i as u64 + 1)) as usize);
    }
    skills
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let mut g: Game = serde_json::from_str(&text).expect("game deserializes");
            g.bal = start.bal.clone();
            Rival::new(names[k], s, seed.wrapping_add(k as u64 * 0x9E37_79B9), g)
        })
        .collect()
}

/// One line of the standings.
#[derive(Clone, Debug)]
pub struct Standing {
    /// Shared places use competition ranking (1, 1, 3).
    pub place: usize,
    pub name: String,
    /// The rival's skill (None for the player).
    pub skill: Option<Skill>,
    pub player: bool,
    pub status: Status,
    /// Still playing (the standings aren't final).
    pub playing: bool,
}

/// Live standings. Only compare combat times once both boards have cleared the run.
pub fn standings(player_name: &str, player: &Game, rivals: &[Rival]) -> Vec<Standing> {
    let p = Status::of(player);
    // In Last One Standing nobody is done until they're out.
    let last = player.contest == Contest::LastStanding;
    let mut v: Vec<Standing> = vec![Standing { place: 0, name: player_name.into(), skill: None, player: true, status: p, playing: !p.out && (last || !p.won) }];
    for r in rivals {
        v.push(Standing { place: 0, name: r.name.clone(), skill: Some(r.skill), player: false, status: r.status(), playing: !r.finished() });
    }
    v.sort_by(|a, b| order(&a.status, &b.status, player.contest));
    for i in 0..v.len() {
        v[i].place = if i > 0 && order(&v[i - 1].status, &v[i].status, player.contest).is_eq() {
            v[i - 1].place
        } else {
            i + 1
        };
    }
    v
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Outcome {
    Pending,
    Victory,
    Placed { place: usize, joint: bool },
    Defeated,
}

/// A clear earns personal credit. Only a sole first place wins a contest.
pub fn outcome(rows: &[Standing], contest: Contest) -> Outcome {
    let Some(me) = rows.iter().find(|s| s.player) else { return Outcome::Pending };
    if rows.iter().any(|s| s.playing && !(s.player && contest == Contest::LastStanding)) {
        return Outcome::Pending;
    }
    let joint = rows.iter().any(|s| !s.player && s.place == me.place);
    if me.place == 1 && !joint && (me.status.won && !me.status.out || contest == Contest::LastStanding) {
        Outcome::Victory
    } else if me.status.out {
        Outcome::Defeated
    } else {
        Outcome::Placed { place: me.place, joint }
    }
}

/// A settled contest: `Some((player came first, the rivals' skills))` once the player is done
/// (or Last One Standing) and every rival has finished; None while it's still going.
pub fn settle(player: &Game, rivals: &[Rival]) -> Option<(bool, Vec<Skill>)> {
    // An optional endless continuation can be saved and resumed. Its original match
    // already settled before the player chose Endless.
    if player.endless && player.contest != Contest::LastStanding {
        return None;
    }
    let done = matches!(player.phase, Phase::GameOver | Phase::Victory) || player.contest == Contest::LastStanding;
    if rivals.is_empty() || !done || !rivals.iter().all(|r| r.finished()) {
        return None;
    }
    let won = outcome(&standings("You", player, rivals), player.contest) == Outcome::Victory;
    Some((won, rivals.iter().map(|r| r.skill).collect()))
}

fn order(x: &Status, y: &Status, contest: Contest) -> std::cmp::Ordering {
    if x.out || y.out {
        return x.out.cmp(&y.out)
            .then(y.cleared.cmp(&x.cleared))
            .then(y.survived.total_cmp(&x.survived))
            .then(y.damage.total_cmp(&x.damage));
    }
    if contest == Contest::Race {
        match (x.time, y.time) {
            (Some(p), Some(q)) => return p.total_cmp(&q),
            (Some(_), None) => return std::cmp::Ordering::Less,
            (None, Some(_)) => return std::cmp::Ordering::Greater,
            (None, None) => {}
        }
    }
    if contest == Contest::Showdown {
        let score = y.cleared.cmp(&x.cleared).then(y.lives.cmp(&x.lives)).then(x.powers.cmp(&y.powers));
        return if x.won && y.won { score.then(x.combat_ticks.cmp(&y.combat_ticks)) } else { score };
    }
    y.lives.cmp(&x.lives).then(y.cleared.cmp(&x.cleared))
}

/// The player's place (1-based) and the field size.
pub fn rank(rows: &[Standing]) -> (usize, usize) {
    (rows.iter().find(|s| s.player).map_or(0, |s| s.place), rows.len())
}

/// "1st", "2nd", ...
pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Balance, MapDef};

    /// Saving between waves must leave all four placement jobs alone. Replaying from
    /// the saved board must reproduce their choices, including the next gem rolls.
    #[test]
    fn save_during_build_replays_without_joining() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let player = Game::with_options(bal.clone(), map, 0, 20, Vec::new(), Some(99));
        let mut rivals = field(&player, &RIVAL_SKILLS, 99);
        for r in &mut rivals {
            r.tick(0, false, false, false);
        }
        let saves: Vec<_> = rivals.iter().map(Rival::save).collect();
        for (r, save) in rivals.iter_mut().zip(saves) {
            assert!(r.game().is_none(), "saving consumed the placement job");
            assert_eq!(save.game.phase, Phase::Build);
            assert!(save.game.placed.is_empty());
            let bytes = serde_json::to_vec(&save).unwrap();
            let mut resumed = Rival::load(serde_json::from_slice(&bytes).unwrap(), bal.clone()).unwrap();
            resumed.tick(0, false, false, false);
            for board in [&mut *r, &mut resumed] {
                assert_eq!(board.game_now().phase, Phase::Choose);
                board.tick(0, true, false, false);
                assert!(board.status().fighting);
            }
            let original = serde_json::to_vec(r.game_now()).unwrap();
            let replay = serde_json::to_vec(resumed.game_now()).unwrap();
            assert!(original == replay, "{:?} played differently after resume", r.skill);
        }
    }

    #[test]
    fn saved_race_credits_thinking_time_and_old_saves_can_choose() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut player = Game::with_options(bal.clone(), map, 0, 20, Vec::new(), Some(99));
        player.contest = Contest::Race;
        let mut r = field(&player, &[Skill::Amateur], 99).remove(0);
        r.tick(0, false, false, false);
        r.pending_ticks = 120;
        let save = r.save();
        assert_eq!(save.pending_ticks, 120);
        assert_eq!(r.pending_ticks, 120);
        let mut resumed = Rival::load(save, bal.clone()).unwrap();
        assert_eq!(resumed.round_from, r.round_from);
        resumed.game_now();
        resumed.tick(0, false, false, false);
        assert_eq!(resumed.game_now().stats.build_time, 122.0 * STEP as f64);

        // Older saves have no start time and may already be waiting to choose.
        assert_eq!(r.game_now().phase, Phase::Choose);
        r.pending_ticks = 0;
        let mut legacy = serde_json::to_value(r.save()).unwrap();
        legacy.as_object_mut().unwrap().remove("pending_ticks");
        legacy.as_object_mut().unwrap().remove("round_from");
        let mut old = Rival::load(serde_json::from_value(legacy).unwrap(), bal).unwrap();
        for _ in 0..60 * 45 {
            old.tick(0, false, false, false);
            if old.status().fighting {
                return;
            }
        }
        panic!("saved rival never started its wave");
    }

    /// Rivals hold at the start of each wave until the player starts it, and their gems
    /// match the player's (same seed).
    #[test]
    fn rivals_wait_for_the_player() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut player = Game::with_options(bal.clone(), map, 0, 20, Vec::new(), Some(99));
        let mut rivals = field(&player, &[Skill::Expert, Skill::Amateur], 5);
        for _ in 0..2000 {
            for r in &mut rivals {
                r.tick(player.wave, player.phase == Phase::Wave, false, false);
            }
        }
        for r in &mut rivals {
            let name = r.name.clone();
            let g = r.game_now();
            assert_eq!(g.phase, Phase::Choose, "{name} should be waiting to keep");
            assert_eq!(g.wave, 0);
        }
        // Same first gem as the player gets in the same spot order.
        let first = rivals[0].game_now().placed[0];
        let rival_gem = rivals[0].game_now().tower(first).map(|t| (t.kind, t.rank));
        let c = player.cell_of(first);
        player.place(c);
        assert_eq!(player.tower(first).map(|t| (t.kind, t.rank)), rival_gem);
        // The player finishes placing and keeps: rivals may now start.
        while player.phase == Phase::Build {
            bot::act_as(&mut player, Skill::Proficient, 0);
        }
        bot::act_as(&mut player, Skill::Proficient, 0);
        assert_eq!(player.phase, Phase::Wave);
        for r in &mut rivals {
            r.tick(player.wave, true, false, false);
            assert!(r.status().fighting, "{} should be fighting wave 1", r.name);
        }
    }

    #[test]
    fn showdown_scores_clears_places_and_individual_opponents() {
        let mut player = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(9));
        let mut rivals = field(&player, &[Skill::Expert, Skill::Expert, Skill::Mazer], 5);
        player.phase = Phase::Victory;
        player.wave = 20;
        player.lives = 18;
        player.stats.clock = 260.0;
        player.stats.build_time = 200.0;
        let mut save = crate::save::Save::default();
        let rows = standings("You", &player, &rivals);
        assert_eq!(outcome(&rows, player.contest), Outcome::Pending);
        save.record_contest("k", player.contest, &rows);
        assert!(save.record("k").contests.is_empty());
        let base = Status::of(&player);
        rivals[0].status = Status { lives: 19, powers: 2, ..base };
        rivals[1].status = Status { combat_ticks: 1, powers: 1, ..base };
        rivals[2].status = Status { combat_ticks: base.combat_ticks + 1, ..base };
        let rows = standings("You", &player, &rivals);
        assert_eq!(outcome(&rows, player.contest), Outcome::Placed { place: 2, joint: false });
        assert_eq!(rows[2].skill, Some(Skill::Mazer));
        assert!(!settle(&player, &rivals).unwrap().0);
        save.record_win("k", player.lives, 20);
        save.record_contest("k", player.contest, &rows);
        let rec: crate::save::Record = serde_json::from_str(&serde_json::to_string(&save.record("k")).unwrap()).unwrap();
        let scores = &rec.contests["Showdown"];
        assert_eq!((rec.wins, scores.played, scores.wins, scores.podiums), (1, 1, 0, 1));
        assert_eq!((scores.opponents["Expert"].races, scores.opponents["Expert"].wins), (2, 1));
        assert_eq!(scores.opponents["Mazer"].wins, 1);
        rivals[0].status = Status { clock: 60.0, build_time: 0.0, ..base };
        let rows = standings("You", &player, &rivals);
        assert_eq!(outcome(&rows, player.contest), Outcome::Placed { place: 1, joint: true });
        assert_eq!(rows.iter().map(|r| r.place).collect::<Vec<_>>(), [1, 1, 3, 4]);
        assert!(!settle(&player, &rivals).unwrap().0);
        player.stats.clock -= STEP as f64;
        assert!(settle(&player, &rivals).unwrap().0);
        player.continue_endless();
        player.phase = Phase::GameOver;
        assert!(settle(&player, &rivals).is_none());
    }

    #[test]
    fn equal_race_times_share_first_and_no_finish_is_no_win() {
        let mut player = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 10, vec![], Some(9));
        player.contest = Contest::Race;
        let mut rivals = field(&player, &[Skill::Expert], 5);
        player.phase = Phase::Victory;
        player.stats.finish = Some(60.0);
        rivals[0].status = Status { lives: 10, ..Status::of(&player) };
        assert!(!settle(&player, &rivals).unwrap().0);
        player.phase = Phase::GameOver;
        player.wave = 8;
        rivals[0].status = Status { out: true, cleared: 7, ..Default::default() };
        assert_eq!(outcome(&standings("You", &player, &rivals), Contest::Race), Outcome::Defeated);
        assert!(!settle(&player, &rivals).unwrap().0);
    }

    /// Settled Race and Last One Standing results feed their own records.
    #[test]
    fn settle_reports_and_records() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        for contest in [Contest::Race, Contest::LastStanding] {
            let mut player = Game::with_options(bal.clone(), map.clone(), 0, 20, Vec::new(), Some(99));
            player.contest = contest;
            let mut rivals = field(&player, &[Skill::Amateur, Skill::Expert], 5);
            // Unfinished rivals: not settled, even with the player done.
            player.phase = Phase::GameOver;
            assert!(settle(&player, &rivals).is_none());
            assert!(settle(&player, &[]).is_none());
            // Hand-built state (the rivals' boards aren't played): both rivals are out, having cleared 5 waves.
            for r in &mut rivals {
                r.status = Status { cleared: 5, wave: 6, out: true, ..Status::default() };
            }
            let key = "k";
            let mut save = crate::save::Save::default();
            // Lost: the player fell on wave 0, the rivals got further.
            let (won, skills) = settle(&player, &rivals).expect("settled");
            assert!(!won);
            assert_eq!(skills, vec![Skill::Amateur, Skill::Expert]);
            save.record_contest(key, contest, &standings("You", &player, &rivals));
            for s in [Skill::Amateur, Skill::Expert] {
                let c = save.record(key).contests[contest.name()].opponents[s.name()];
                assert_eq!((c.races, c.wins), (1, 0), "{contest:?} loss");
            }
            // Won: the player cleared every wave; the rivals are out.
            if contest == Contest::Race {
                player.phase = Phase::Victory;
            } else {
                player.lives = 5;
                player.wave = 20;
                player.phase = Phase::Build;
            }
            let (won, _) = settle(&player, &rivals).expect("settled");
            assert!(won, "{contest:?} win");
            save.record_contest(key, contest, &standings("You", &player, &rivals));
            let rec = save.record(key);
            let scores = &rec.contests[contest.name()];
            assert_eq!((scores.played, scores.wins, scores.podiums), (2, 1, 1));
            for s in [Skill::Amateur, Skill::Expert] {
                let c = save.record(key).contests[contest.name()].opponents[s.name()];
                assert_eq!((c.races, c.wins), (2, 1), "{contest:?} win");
            }
        }
    }

    /// Played out freely, a field finishes and the standings rank it.
    #[test]
    fn free_play_finishes() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let player = Game::with_options(bal, map, 2, 20, Vec::new(), Some(3));
        let mut rivals = field(&player, &[Skill::Amateur], 1);
        let mut ticks = 0;
        while !rivals[0].finished() {
            rivals[0].tick(0, false, true, false);
            rivals[0].game_now();
            ticks += 1;
            assert!(ticks < 5_000_000, "rival never finished");
        }
        let st = standings("You", &player, &rivals);
        assert_eq!(st.len(), 2);
        // On Nightmare the amateur runs out of lives; anyone still in the race ranks above.
        assert!(st[1].status.out && !st[1].player, "{st:?}");
        assert!(st[0].player);
    }

    /// Played out in Last One Standing, rivals go on past the last wave (endless) until
    /// they're out, and report their waves, forges and the end on the way.
    #[test]
    fn last_standing_plays_into_endless_with_news() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut player = Game::with_options(bal, map, 0, 20, Vec::new(), Some(7));
        player.contest = Contest::LastStanding;
        let mut rivals = field(&player, &[Skill::Proficient], 2);
        assert_eq!(rivals[0].game_now().contest, Contest::LastStanding);
        let mut news = Vec::new();
        let mut ticks = 0;
        while !rivals[0].finished() {
            rivals[0].tick(0, false, true, true);
            rivals[0].game_now();
            news.extend(rivals[0].take_news());
            ticks += 1;
            assert!(ticks < 20_000_000, "rival never finished");
        }
        let st = rivals[0].status();
        assert!(st.out, "only running out ends it");
        assert!(st.cleared > 20, "should have gone on into endless, out on {}", st.wave);
        let waves = news.iter().filter(|n| matches!(n, News::WaveDone { .. })).count() as u32;
        assert_eq!(waves, st.cleared + 1, "one report per wave played, the last one lost");
        assert!(news.iter().any(|n| matches!(n, News::Forged(_))), "a proficient rival forges something: {news:?}");
        assert!(news.contains(&News::Finished));
        assert_eq!(news.last(), Some(&News::Out { wave: st.wave }));
    }

    /// Two boards out on the same wave: the one that held it longer ranks higher, then the
    /// one that dealt more damage.
    #[test]
    fn tiebreak_on_the_same_wave() {
        let out = |survived: f32, damage: f64| Status { cleared: 30, wave: 31, out: true, survived, damage, ..Default::default() };
        let mk = |name: &str, status| Standing { place: 0, name: name.into(), skill: Some(Skill::Expert), player: false, status, playing: false };
        let mut v = vec![mk("a", out(10.0, 900.0)), mk("b", out(25.0, 100.0)), mk("c", out(10.0, 950.0))];
        v.push(mk("d", Status { cleared: 28, wave: 29, lives: 3, ..Default::default() }));
        v.sort_by(|a, b| order(&a.status, &b.status, Contest::LastStanding));
        let order: Vec<&str> = v.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(order, ["d", "b", "c", "a"], "still playing first, then by time held, then damage");
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(12), "12th");
        assert_eq!(ordinal(23), "23rd");
    }

    /// In a Race nobody waits for the player: a rival builds at its skill's pace on the
    /// shared clock and finishes on its own, with a race time. A slower skill takes longer
    /// to build.
    #[test]
    fn race_rivals_go_at_their_own_pace() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut player = Game::with_options(bal, map, 0, 20, Vec::new(), Some(11));
        player.contest = Contest::Race;
        let mut rivals = field(&player, &[Skill::Expert, Skill::Amateur], 4);
        // The player never moves (wave 0, building): rivals still race ahead.
        let mut ticks = 0u64;
        while rivals.iter().any(|r| !r.finished()) {
            for r in &mut rivals {
                r.tick(0, false, false, false);
                // Think on the spot (in play that takes a frame or two, well inside the pace).
                r.game_now();
            }
            ticks += 1;
            assert!(ticks < 5_000_000, "race never finished");
        }
        for r in &mut rivals {
            r.game_now();
        }
        let (e, a) = (rivals[0].status(), rivals[1].status());
        let (eg, ag) = (rivals[0].game_now().stats, rivals[1].game_now().stats);
        // Finished, or out: either way it has a time only if it finished.
        assert_eq!(e.time.is_some(), !e.out, "{e:?}");
        // Every tick advanced each rival's clock exactly once, until it finished.
        assert!(eg.clock <= ticks as f64 * STEP as f64 + 0.01, "{} vs {} ticks", eg.clock, ticks);
        // The expert's rounds: about (5 × 2 + 2.5) s each, give or take a quarter.
        let per_round = eg.build_time as f32 / e.wave.min(20) as f32;
        assert!((9.0..16.0).contains(&per_round), "expert builds {per_round:.1}s a round");
        if a.time.is_some() || ag.build_time > 0.0 {
            let rounds = (ag.build_time > 0.0).then(|| ag.build_time as f32 / a.cleared.max(1) as f32).unwrap_or(0.0);
            assert!(rounds > per_round, "the amateur builds slower ({rounds:.1}s vs {per_round:.1}s)");
        }
        let st = standings("You", &player, &rivals);
        if e.time.is_some() {
            assert!(!st[0].player, "a finisher ranks above a player who never started: {st:?}");
        }
        assert_eq!(e.time, eg.race_time());
    }

    #[test]
    fn delayed_placement_replays_the_same_build_and_wave_ticks() {
        let mut player = Game::with_options(Balance::load().0, MapDef::load_all().0.remove(0), 0, 20, vec![], Some(11));
        player.contest = Contest::Race;
        let make = || field(&player, &[Skill::Expert], 4).remove(0);
        let (mut timely, mut delayed) = (make(), make());
        timely.tick(0, false, false, false);
        delayed.tick(0, false, false, false);
        let pace = round_pace(timely.skill, timely.seed, timely.game_now());
        let ticks = (pace / STEP).ceil() as u32 + 60;
        let catch_up = 12;
        for _ in 1..ticks {
            timely.tick(0, false, false, false);
        }
        // Simulate a slow placement job returning a second after the wave was due.
        delayed.pending_ticks = ticks - 1 - catch_up;
        while !delayed.thinking.as_ref().unwrap().is_finished() {
            std::thread::yield_now();
        }
        for _ in 0..catch_up { delayed.tick(0, false, false, false); }
        assert!(delayed.status().fighting);
        assert_eq!(delayed.game.stats.clock, ticks as f64 * STEP as f64);
        assert_eq!(delayed.game.stats.build_time, timely.game.stats.build_time);
        assert_eq!(delayed.game.stats.wave_time, timely.game.stats.wave_time);
    }

    /// Played out freely after the player's done, ticks come as fast as the loop spins; a
    /// rival that's thinking mustn't bank them as time (that made 14-hour race times). Its
    /// clock ends up the same as one that was waited on at every tick.
    #[test]
    fn free_play_out_keeps_true_race_times() {
        let (bal, _) = Balance::load();
        let map = MapDef::load_all().0.swap_remove(0);
        let mut player = Game::with_options(bal, map, 0, 20, Vec::new(), Some(21));
        player.contest = Contest::Race;
        let run = |spin: bool| {
            let mut r = field(&player, &[Skill::Proficient], 8).remove(0);
            let t0 = std::time::Instant::now();
            while !r.finished() {
                r.tick(0, false, true, false);
                if !spin {
                    r.game_now();
                }
                assert!(t0.elapsed().as_secs() < 120, "never finished");
            }
            r.game_now().stats.clock
        };
        let (waited, spun) = (run(false), run(true));
        assert!((waited - spun).abs() < 0.5, "waited {waited:.1}s, spun {spun:.1}s");
    }
}
