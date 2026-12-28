//! Clumsy random play over every map, length and mutator: anything a player can press at any
//! moment, with saving and resuming on the way and the recording played back at the end.
//! `GAMES=5000 cargo test --release -p facet-core mischief` looks further than the usual few.
use super::*;

/// What the games got to see, to know that they don't miss the point.
static SEEN: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];
const WHAT: [&str; 6] = ["waves cleared", "specials forged", "gambles", "rocks removed", "runs resumed", "replays matched"];

fn saw(k: usize, n: u64) {
    SEEN[k].fetch_add(n, std::sync::atomic::Ordering::Relaxed);
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) % n.max(1) as u64) as usize
    }
}

fn check(g: &Game, what: &str) {
    let open = g.route_with(None);
    assert!(open.is_some(), "{what}: the path is closed");
    if g.phase != Phase::Wave {
        assert_eq!(open.unwrap().len(), g.route.len(), "{what}: the shown path is out of date");
    }
    for &i in &g.placed {
        assert!(g.tower(i).is_some_and(|t| t.fresh), "{what}: a gem of this round is gone");
    }
    let fresh = g.grid.iter().filter(|o| matches!(o, Occ::Tower(t) if t.fresh)).count();
    assert_eq!(fresh, g.placed.len(), "{what}: stray new gems");
    assert!(g.selected.is_none_or(|i| i < g.grid.len()));
    for t in g.grid.iter().filter_map(|o| if let Occ::Tower(t) = o { Some(t) } else { None }) {
        let s = g.stats(t);
        assert!(s.damage.is_finite() && s.range.is_finite() && s.cooldown > 0.0, "{what}: {} has odd numbers", g.tower_name(t));
        assert!(!g.tower_name(t).is_empty());
    }
    for c in &g.creeps {
        assert!(c.pos.is_finite() && c.hp.is_finite(), "{what}: an enemy is nowhere");
    }
    assert!(g.gold < 1_000_000 && g.lives <= 100, "{what}: {} gold, {} lives", g.gold, g.lives);
}

fn play(seed: u64, bal: &Balance, maps: &[MapDef]) {
    let mut d = Dice(seed);
    let lengths: Vec<u32> = bal.waves.lengths.iter().copied().chain([crate::data::RUSH]).collect();
    let length = lengths[d.roll(lengths.len())];
    let map = maps[d.roll(maps.len())].clone();
    let diff = d.roll(bal.difficulties.len());
    let mutators: Vec<Mutator> = Mutator::ALL.into_iter().filter(|_| d.roll(4) == 0).collect();
    let draft = d.roll(3) == 0;
    let contest = Contest::ALL[d.roll(Contest::ALL.len())];
    let what = format!("game {seed}: {}, {length} waves, {diff}, {mutators:?}, draft {draft}, {contest:?}", map.name);
    let new = || {
        let mut g = Game::with_options(bal.clone(), map.clone(), diff, length, mutators.clone(), Some(seed));
        g.draft = draft;
        g.set_contest(contest);
        g
    };
    let mut g = new();
    g.tape = Some(Tape::default());
    let rich = d.roll(2) == 0;
    if rich {
        // Enough gold to press every button that costs something (such a run isn't replayed).
        g.gold += 5000;
    }
    let (w, h) = (g.map.w as usize, g.map.h as usize);
    let last = 3 + d.roll(12) as u32;
    for turn in 0..6000 {
        if matches!(g.phase, Phase::Victory | Phase::GameOver) || g.wave >= last {
            break;
        }
        let any = d.roll(w * h);
        let towers: Vec<usize> = (0..g.grid.len()).filter(|&i| !matches!(g.grid[i], Occ::Empty | Occ::Wall)).collect();
        let at = if towers.is_empty() || d.roll(8) == 0 { any } else { towers[d.roll(towers.len())] };
        match d.roll(if g.phase == Phase::Wave { 9 } else { 16 }) {
            0 => g.refine(at),
            1 => g.recut(at),
            2 => g.upgrade(at),
            3 => g.remove_rock(at),
            4 => g.set_target(at, Target::ALL[d.roll(Target::ALL.len())]),
            5 => { g.use_power(Power::ALL[d.roll(Power::ALL.len())]); }
            6 => { g.selected = Some(at); if d.roll(3) == 0 { g.buy_luck() } }
            7 => { g.cycle_selection(if d.roll(2) == 0 { 1 } else { -1 }); }
            8 => match g.available_recipes().first().cloned() {
                Some((r, ings)) if d.roll(2) == 0 => g.forge(r, ings[d.roll(ings.len())]),
                _ => g.forge(d.roll(bal.recipes.len()), at),
            },
            9 => g.gamble(at),
            10 => { g.selected = g.placed.get(d.roll(5)).copied(); let c = d.roll(2) == 0; g.keep(c); }
            11 => { crate::bot::act(&mut g); }
            12 => g.skip_round(),
            _ => { g.draft_pick = if draft { d.roll(3) } else { 0 }; g.place(g.cell_of(any)); }
        }
        if g.phase == Phase::Wave {
            // Run most of the time, so that waves end.
            for _ in 0..d.roll(1200) {
                if g.phase != Phase::Wave { break; }
                g.step();
            }
        } else if d.roll(6) == 0 {
            g.step();
        }
        check(&g, &what);
        if d.roll(60) == 0 {
            g.events.clear();
            let text = serde_json::to_string(&g).unwrap();
            g = serde_json::from_str(&text).unwrap();
            g.rebind(bal.clone()).unwrap_or_else(|e| panic!("{what}: {e}"));
            saw(4, 1);
            check(&g, &format!("{what} (resumed on turn {turn})"));
        }
        if d.roll(80) == 0 && g.phase != Phase::Wave {
            let before = serde_json::to_string(&g).unwrap();
            g.forecast(g.wave, 2, g.placed.first().copied().filter(|_| g.phase == Phase::Choose));
            assert_eq!(before, serde_json::to_string(&g).unwrap(), "{what}: looking ahead changed the game");
        }
        g.events.clear();
    }
    let count = |f: fn(&Decision) -> bool| g.tape.iter().flat_map(|t| &t.0).filter(|(_, d)| f(d)).count() as u64;
    saw(0, g.waves_cleared() as u64);
    saw(1, count(|d| matches!(d, Decision::Forge(..))));
    saw(2, count(|d| matches!(d, Decision::Gamble(_))));
    saw(3, count(|d| matches!(d, Decision::Remove(_))));
    assert_eq!(g.timelapse().iter().filter(|s| s.route.is_empty()).count(), 0, "{what}: a closed maze in the time-lapse");
    // The bot takes over and finishes; then the recording has to give the same game.
    if rich || length > 20 {
        return;
    }
    for _ in 0..2_000_000 {
        if matches!(g.phase, Phase::Victory | Phase::GameOver) || g.wave > length + 6 { break; }
        if !crate::bot::act(&mut g) { g.step(); }
        g.events.clear();
    }
    if !matches!(g.phase, Phase::Victory | Phase::GameOver) {
        return;
    }
    let Some(tape) = g.tape.take() else { return };
    let mut again = new();
    let replay = Replay { challenge: String::new(), tape, splits: g.history.clone() };
    again.watch_replay(replay).unwrap_or_else(|e| panic!("{what}: {e}"));
    while !matches!(again.phase, Phase::Victory | Phase::GameOver) {
        again.step();
        again.events.clear();
    }
    assert!(!again.playback.as_ref().unwrap().failed, "{what}: the replay went another way at wave {}", again.wave + 1);
    assert_eq!((again.phase, again.lives, &again.history), (g.phase, g.lives, &g.history), "{what}");
    saw(5, 1);
}

#[test]
fn mischief() {
    let bal = Balance::load().0;
    let maps = MapDef::load_all().0;
    let games: u64 = std::env::var("GAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    let next = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(16) {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= games { break; }
                play(n, &bal, &maps);
            });
        }
    });
    for (k, what) in WHAT.iter().enumerate() {
        let n = SEEN[k].load(std::sync::atomic::Ordering::Relaxed);
        println!("{what}: {n}");
        assert!(n > 0, "never saw any {what}");
    }
}
