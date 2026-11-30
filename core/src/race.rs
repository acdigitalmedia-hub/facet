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

use std::thread::JoinHandle;

use crate::bot::{self, Skill};
use crate::color::Color;
use crate::game::{Game, Kind, Occ, Phase};
use crate::path::Cell;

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
}

/// One cell of a [`Board`].
#[derive(Clone, Copy, Debug)]
pub enum Spot {
    Empty,
    Wall,
    Rock,
    /// A tower: its color, quality (gems) or level (specials), and whether it's a special.
    Tower(Color, usize, bool),
}

/// A picture of a rival's board for the "peek" view.
#[derive(Clone, Debug, Default)]
pub struct Board {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<Spot>,
    pub route: Vec<Cell>,
    pub waypoints: Vec<Cell>,
    /// Enemies: position (cells), flying, HP fraction.
    pub creeps: Vec<(f32, f32, bool, f32)>,
}

impl Board {
    fn of(g: &Game) -> Board {
        Board {
            w: g.w(),
            h: g.h(),
            cells: g
                .grid
                .iter()
                .map(|o| match o {
                    Occ::Empty => Spot::Empty,
                    Occ::Wall => Spot::Wall,
                    Occ::Rock => Spot::Rock,
                    Occ::Tower(t) => Spot::Tower(g.color(t.kind), t.rank, matches!(t.kind, Kind::Special(_))),
                })
                .collect(),
            route: g.route.clone(),
            waypoints: g.map.waypoints.clone(),
            creeps: g.creeps.iter().filter(|c| c.hp > 0.0).map(|c| (c.pos.x, c.pos.y, c.air, (c.hp / c.max_hp.max(1.0)).clamp(0.0, 1.0))).collect(),
        }
    }
}

enum State {
    Ready(Box<Game>),
    /// Placing its gems on a background thread.
    Thinking(JoinHandle<Box<Game>>),
    /// Only while handing over between the two.
    Empty,
}

pub struct Rival {
    pub name: String,
    pub skill: Skill,
    /// Varies the bot's small random choices between rivals of the same skill.
    pub seed: u64,
    state: State,
    status: Status,
    board: Board,
}

/// Saved form of a rival (for saved runs). Rivals that were thinking are saved as they were
/// before the round's placements; they place again identically on loading.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RivalSave {
    pub name: String,
    pub skill: String,
    pub seed: u64,
    pub game: Game,
}

impl Rival {
    pub fn new(name: impl Into<String>, skill: Skill, seed: u64, game: Game) -> Rival {
        let mut r = Rival { name: name.into(), skill, seed, state: State::Ready(Box::new(game)), status: Status::default(), board: Board::default() };
        r.refresh();
        r
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// The rival's game, unless it's mid-thought (a few milliseconds at a time).
    pub fn game(&self) -> Option<&Game> {
        match &self.state {
            State::Ready(g) => Some(g),
            _ => None,
        }
    }

    /// Waits for any background thinking and returns the game.
    pub fn game_now(&mut self) -> &mut Game {
        if let State::Thinking(_) = self.state
            && let State::Thinking(h) = std::mem::replace(&mut self.state, State::Empty)
        {
            self.state = State::Ready(h.join().expect("rival thread panicked"));
        }
        match &mut self.state {
            State::Ready(g) => g,
            _ => unreachable!("rival state lost"),
        }
    }

    /// The rival's board as of now (or as of its last move, while it's thinking).
    pub fn board(&mut self) -> &Board {
        if let State::Ready(g) = &self.state {
            self.board = Board::of(g);
        }
        &self.board
    }

    pub fn finished(&self) -> bool {
        self.status.out || (self.status.won && self.game().is_some_and(|g| !g.endless))
    }

    fn refresh(&mut self) {
        if let State::Ready(g) = &self.state {
            let won = g.phase == Phase::Victory || g.endless;
            self.status = Status {
                cleared: g.wave,
                wave: g.wave + 1,
                lives: g.lives.max(0),
                kills: g.total_kills,
                fighting: g.phase == Phase::Wave,
                out: g.phase == Phase::GameOver,
                won,
            };
        }
    }

    /// One simulation tick. `player_wave` is the player's current (0-based) wave and
    /// `player_fighting` whether it is underway; `free` lifts the lockstep (the player's run
    /// is over). `endless` mirrors the player continuing past the last wave.
    pub fn tick(&mut self, player_wave: u32, player_fighting: bool, free: bool, endless: bool) {
        if let State::Thinking(h) = &self.state {
            if !h.is_finished() {
                return;
            }
            self.game_now();
        }
        let State::Ready(g) = &mut self.state else { return };
        g.events.clear();
        g.fx.clear();
        match g.phase {
            Phase::Wave => g.step(),
            Phase::Build => {
                if g.no_room && g.placed.is_empty() {
                    if may_start(g.wave, player_wave, player_fighting, free) {
                        g.skip_round();
                    }
                } else {
                    // Build ahead on a background thread; it stops before choosing.
                    let State::Ready(mut g) = std::mem::replace(&mut self.state, State::Empty) else { unreachable!() };
                    let (skill, seed) = (self.skill, self.seed);
                    self.state = State::Thinking(std::thread::spawn(move || {
                        while g.phase == Phase::Build && !(g.no_room && g.placed.is_empty()) {
                            if !bot::act_as(&mut g, skill, seed) {
                                break;
                            }
                        }
                        g
                    }));
                    return;
                }
            }
            Phase::Choose => {
                if may_start(g.wave, player_wave, player_fighting, free) {
                    bot::act_as(g, self.skill, self.seed);
                }
            }
            Phase::Victory => {
                if endless {
                    g.continue_endless();
                }
            }
            Phase::GameOver => {}
        }
        self.refresh();
    }

    pub fn save(&mut self) -> RivalSave {
        let (name, skill, seed) = (self.name.clone(), self.skill.name().to_string(), self.seed);
        let g = self.game_now();
        let text = serde_json::to_string(&*g).expect("game serializes");
        RivalSave { name, skill, seed, game: serde_json::from_str(&text).expect("game deserializes") }
    }

    /// Restores a saved rival; `rebind` gives it the current balance (see [`Game::rebind`]).
    pub fn load(s: RivalSave, bal: crate::data::Balance) -> Result<Rival, String> {
        let mut game = s.game;
        game.rebind(bal)?;
        let skill = Skill::parse(&s.skill).ok_or("unknown rival skill")?;
        Ok(Rival::new(s.name, skill, s.seed, game))
    }
}

/// May a rival on `wave` start it now?
fn may_start(wave: u32, player_wave: u32, player_fighting: bool, free: bool) -> bool {
    free || wave < player_wave || (wave == player_wave && player_fighting)
}

/// The opponents offered on the New Run page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Off,
    One(Skill),
    /// One of each skill.
    All,
}

impl Field {
    pub const ALL: [Field; 5] = [Field::Off, Field::One(Skill::Amateur), Field::One(Skill::Proficient), Field::One(Skill::Expert), Field::All];

    pub fn name(self) -> &'static str {
        match self {
            Field::Off => "Off",
            Field::One(Skill::Amateur) => "vs Amateur",
            Field::One(Skill::Proficient) => "vs Proficient",
            Field::One(Skill::Expert) => "vs Expert",
            Field::All => "vs All Three",
        }
    }

    pub fn skills(self) -> Vec<Skill> {
        match self {
            Field::Off => Vec::new(),
            Field::One(s) => vec![s],
            Field::All => Skill::ALL.to_vec(),
        }
    }
}

/// Makes the rivals for a race: each gets its own copy of the player's starting game (same
/// map, difficulty, length, mutators and gem seed).
pub fn field(start: &Game, skills: &[Skill], seed: u64) -> Vec<Rival> {
    let text = serde_json::to_string(start).expect("game serializes");
    skills
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let mut g: Game = serde_json::from_str(&text).expect("game deserializes");
            g.bal = start.bal.clone();
            Rival::new(s.name(), s, seed.wrapping_add(k as u64 * 0x9E37_79B9), g)
        })
        .collect()
}

/// One line of the standings.
#[derive(Clone, Debug)]
pub struct Standing {
    pub name: String,
    pub player: bool,
    pub status: Status,
    /// Still playing (the standings aren't final).
    pub playing: bool,
}

/// Everyone ranked. Players still in the race come first, by lives, then waves cleared (a
/// long maze makes a wave take longer, so a rival can briefly trail by a wave without doing
/// worse). Players who ran out of lives follow, by how far they got.
pub fn standings(player_name: &str, player: &Game, rivals: &[Rival]) -> Vec<Standing> {
    let p = Status {
        cleared: player.wave,
        wave: player.wave + 1,
        lives: player.lives.max(0),
        kills: player.total_kills,
        fighting: player.phase == Phase::Wave,
        out: player.phase == Phase::GameOver,
        won: player.phase == Phase::Victory || player.endless,
    };
    let mut v: Vec<Standing> = vec![Standing { name: player_name.into(), player: true, status: p, playing: !p.out && !p.won }];
    for r in rivals {
        v.push(Standing { name: r.name.clone(), player: false, status: r.status(), playing: !r.finished() });
    }
    v.sort_by(|a, b| {
        a.status
            .out
            .cmp(&b.status.out)
            .then_with(|| if a.status.out { b.status.cleared.cmp(&a.status.cleared) } else { b.status.lives.cmp(&a.status.lives).then(b.status.cleared.cmp(&a.status.cleared)) })
            .then(b.player.cmp(&a.player))
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Balance, MapDef};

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
}
