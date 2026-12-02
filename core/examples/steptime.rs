//! Times `Game::step` per wave in a bot-played run: `cargo run --release --example steptime -- [map] [skill]`.
use facet_core::bot::{self, Skill};
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Game, Phase};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (bal, _) = Balance::load();
    let (maps, _) = MapDef::load_all();
    let m = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(0usize);
    let skill = a.get(2).and_then(|s| Skill::parse(s)).unwrap_or(Skill::Expert);
    let mut g = Game::with_options(bal.clone(), maps[m].clone(), 0, 40, vec![], Some(3));
    let (mut sum, mut max, mut n, mut wave) = (0f64, 0f64, 0u32, 0u32);
    let mut creeps = 0usize; let mut proj = 0usize;
    loop {
        g.events.clear();
        if matches!(g.phase, Phase::GameOver | Phase::Victory) { break; }
        if bot::act_as(&mut g, skill, 3) { continue; }
        if g.phase == Phase::Wave {
            let t = std::time::Instant::now();
            g.step();
            let us = t.elapsed().as_secs_f64() * 1e6;
            sum += us; max = max.max(us); n += 1;
            creeps = creeps.max(g.creeps.len()); proj = proj.max(g.projectiles.len());
        } else { g.step(); }
        if g.wave != wave {
            if n > 0 {
                let towers = g.grid.iter().filter(|o| matches!(o, facet_core::game::Occ::Tower(_))).count();
                println!("wave {:2} {:<16} avg {:7.1}us  max {:8.1}us  steps {:6}  creeps {:3} proj {:4} towers {}", wave + 1, g.wave_info(wave).name, sum / n as f64, max, n, creeps, proj, towers);
            }
            wave = g.wave; sum = 0.0; max = 0.0; n = 0; creeps = 0; proj = 0;
        }
    }
    println!("end at wave {} ({:?})", g.wave, g.phase);
}
