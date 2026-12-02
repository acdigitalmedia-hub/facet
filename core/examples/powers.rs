//! How bots use emergency powers over 40-wave runs: `cargo run --release -p facet-core --example powers -- [skill]`.
use facet_core::bot::{self, Skill};
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Event, Game, Phase, Power};
fn main() {
    let skill = std::env::args().nth(1).and_then(|s| Skill::parse(&s)).unwrap_or(Skill::Mazer);
    let (bal, _) = Balance::load();
    let (maps, _) = MapDef::load_all();
    for map in maps.iter().filter(|m| !m.custom) {
        let diff = std::env::var("DIFF").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let len = std::env::var("LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
        let mut g = Game::with_options(bal.clone(), map.clone(), diff, len, vec![], Some(3));
        let mut used: Vec<(u32, Power, u32)> = Vec::new();
        let mut blocked_gold = 0;
        loop {
            for e in &g.events {
                if let Event::Power { power, .. } = e {
                    used.push((g.wave + 1, *power, g.gold));
                }
            }
            g.events.clear();
            if matches!(g.phase, Phase::GameOver | Phase::Victory) { break; }
            if g.phase == Phase::Wave && Power::ALL.iter().any(|&p| g.power_blocked(p) == Some("Not enough gold")) { blocked_gold += 1; }
            if !bot::act_as(&mut g, skill, 3) { g.step(); }
        }
        let list: Vec<String> = used.iter().map(|(w, p, gold)| format!("w{w} {} (left {gold})", p.name())).collect();
        println!("{:16} {:?} w{} lives {:2} | {} uses, ticks short of gold {}: {}", map.name, g.phase, g.wave, g.lives, used.len(), blocked_gold, list.join(", "));
    }
}
