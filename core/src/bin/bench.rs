//! Balance bench: plays many bot games in parallel and prints how each skill level does.
//!
//! cargo run --release --bin bench -- [--skill all|amateur|proficient|expert] [--len 20|30|40|50]
//!     [--diff 0] [--maps all|0,2,5] [--seeds 8] [--seed-from 1] [--endless] [--muts Haste,Horde]
//!
//! Runs are fully determined by (map, difficulty, length, seed, skill), so a change to the
//! balance or the bot can be compared before and after. Reads data/balance.json and
//! data/maps.json from the current folder when present (the built-in ones otherwise).

use std::sync::Mutex;

use facet_core::bot::{self, Skill};
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Game, Mutator, Phase};

static THINK_MAX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static THINK_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static THINK_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct Run {
    skill: Skill,
    map: usize,
    /// Waves cleared.
    cleared: u32,
    won: bool,
    lives: i32,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn play(bal: &Balance, map: &MapDef, diff: usize, len: u32, muts: &[Mutator], skill: Skill, seed: u64, endless: bool) -> (u32, bool, i32) {
    let mut g = Game::with_options(bal.clone(), map.clone(), diff, len, muts.to_vec(), Some(seed));
    let mut won = false;
    let mut idle = 0u32;
    loop {
        g.events.clear();
        match g.phase {
            Phase::GameOver => break,
            Phase::Victory => {
                won = true;
                if !endless {
                    break;
                }
                g.continue_endless();
            }
            _ => {}
        }
        let t0 = std::time::Instant::now();
        let acted = bot::act_as(&mut g, skill, seed);
        if acted {
            let us = t0.elapsed().as_micros() as u64;
            THINK_MAX.fetch_max(us, std::sync::atomic::Ordering::Relaxed);
            THINK_SUM.fetch_add(us, std::sync::atomic::Ordering::Relaxed);
            THINK_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if acted {
            idle = 0;
        } else {
            if g.phase == Phase::Build {
                idle += 1;
                assert!(idle < 10, "bot stuck in build phase");
            }
            g.step();
        }
    }
    (g.wave, won, g.lives)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (bal, e1) = Balance::load();
    let (maps, e2) = MapDef::load_all();
    if let Some(e) = e1.or(e2) {
        eprintln!("warning: {e}");
    }
    let skills: Vec<Skill> = match arg(&args, "--skill").as_deref() {
        None | Some("all") => Skill::ALL.to_vec(),
        Some(s) => s.split(',').map(|k| Skill::parse(k).unwrap_or_else(|| panic!("unknown skill {k}"))).collect(),
    };
    let len: u32 = arg(&args, "--len").and_then(|v| v.parse().ok()).unwrap_or(bal.wave_count());
    let diff: usize = arg(&args, "--diff").and_then(|v| v.parse().ok()).unwrap_or(0);
    let seeds: u64 = arg(&args, "--seeds").and_then(|v| v.parse().ok()).unwrap_or(8);
    let seed_from: u64 = arg(&args, "--seed-from").and_then(|v| v.parse().ok()).unwrap_or(1);
    let endless = args.iter().any(|a| a == "--endless");
    let builtin: Vec<usize> = (0..maps.len()).filter(|&i| !maps[i].custom).collect();
    let map_ids: Vec<usize> = match arg(&args, "--maps").as_deref() {
        None | Some("all") => builtin,
        Some(s) => s.split(',').map(|k| k.parse().expect("map index")).collect(),
    };
    let muts: Vec<Mutator> = arg(&args, "--muts")
        .map(|s| s.split(',').map(|n| *Mutator::ALL.iter().find(|m| m.name().replace(' ', "").eq_ignore_ascii_case(&n.replace(' ', ""))).expect("mutator")).collect())
        .unwrap_or_default();

    let mut jobs = Vec::new();
    for &s in &skills {
        for &m in &map_ids {
            for seed in seed_from..seed_from + seeds {
                jobs.push((s, m, seed));
            }
        }
    }
    let total = jobs.len();
    let queue = Mutex::new(jobs);
    let results = Mutex::new(Vec::<Run>::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    eprintln!(
        "{total} games: {} · {len} waves{} · {} maps × {seeds} seeds · {threads} threads",
        bal.difficulties[diff.min(bal.difficulties.len() - 1)].name,
        if endless { " + endless" } else { "" },
        map_ids.len()
    );
    let t0 = std::time::Instant::now();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let Some((skill, map, seed)) = queue.lock().unwrap().pop() else { break };
                    let (cleared, won, lives) = play(&bal, &maps[map], diff, len, &muts, skill, seed, endless);
                    let mut r = results.lock().unwrap();
                    r.push(Run { skill, map, cleared, won, lives });
                    eprintln!("PROGRESS: games {}/{total}", r.len());
                }
            });
        }
    });
    eprintln!("{total} games in {:.0}s", t0.elapsed().as_secs_f32());

    let results = results.into_inner().unwrap();
    let name_w = map_ids.iter().map(|&m| maps[m].name.len()).max().unwrap_or(8).max(8);
    print!("{:name_w$}", "map");
    for s in &skills {
        print!("  | {:^26}", s.name());
    }
    println!();
    print!("{:name_w$}", "");
    for _ in &skills {
        print!("  | {:>5} {:>8} {:>11}", "wins", "median", "lives (won)");
    }
    println!();
    let line = |runs: Vec<&Run>| {
        let n = runs.len().max(1);
        let wins = runs.iter().filter(|r| r.won).count();
        let mut waves: Vec<u32> = runs.iter().map(|r| r.cleared).collect();
        waves.sort();
        let median = waves.get(waves.len() / 2).copied().unwrap_or(0);
        let won: Vec<i32> = runs.iter().filter(|r| r.won).map(|r| r.lives).collect();
        let lives = if won.is_empty() { "-".to_string() } else { format!("{:.1}", won.iter().sum::<i32>() as f32 / won.len() as f32) };
        format!("  | {:>2}/{:<2} {:>8} {:>11}", wins, n, median, lives)
    };
    for &m in &map_ids {
        print!("{:name_w$}", maps[m].name);
        for &s in &skills {
            print!("{}", line(results.iter().filter(|r| r.skill == s && r.map == m).collect()));
        }
        println!();
    }
    print!("{:name_w$}", "all");
    for &s in &skills {
        print!("{}", line(results.iter().filter(|r| r.skill == s).collect()));
    }
    println!();
    println!("(median = waves cleared; {len} = won)");

    // Where runs end: the wave that beat each lost run, per skill.
    let kind_names: Vec<String> = {
        let g = Game::with_options(bal.clone(), maps[map_ids[0]].clone(), diff, len, muts.clone(), Some(1));
        (0..len + 20).map(|w| g.wave_info(w).name).collect()
    };
    println!("\nlosses by wave:");
    for &s in &skills {
        let mut by: std::collections::BTreeMap<u32, u32> = Default::default();
        for r in results.iter().filter(|r| r.skill == s && !r.won) {
            *by.entry(r.cleared + 1).or_default() += 1;
        }
        let line: Vec<String> = by.iter().map(|(w, n)| format!("{w} {} ×{n}", kind_names.get(*w as usize - 1).map_or("?", |k| k.as_str()))).collect();
        println!("  {:<10} {}", s.name(), if line.is_empty() { "none".to_string() } else { line.join(", ") });
    }
    let n = THINK_N.load(std::sync::atomic::Ordering::Relaxed).max(1);
    println!(
        "bot decisions: {n}, average {:.1} ms, slowest {:.1} ms",
        THINK_SUM.load(std::sync::atomic::Ordering::Relaxed) as f64 / n as f64 / 1000.0,
        THINK_MAX.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0
    );
}
