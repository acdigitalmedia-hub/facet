//! Loads a game saved by an older version and plays it out: `cargo run --release -p facet-core --example loadold -- game.json`.
use facet_core::bot::{self, Skill};
use facet_core::data::Balance;
use facet_core::game::{Game, Phase, Power};
fn main() {
    let path = std::env::args().nth(1).expect("path");
    let mut g: Game = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).expect("old save deserializes");
    let (bal, _) = Balance::load();
    g.rebind(bal).expect("rebind");
    println!("loaded wave {} phase {:?} gold {} creeps {} clock {:.0} powers_used {:?}", g.wave + 1, g.phase, g.gold, g.creeps.len(), g.stats.clock, g.powers_used);
    // The new things work on an old save.
    g.gold += 500;
    println!("power blocked? {:?}  refine somewhere? {}", g.power_blocked(Power::Frost), (0..g.grid.len()).any(|i| g.refine_cost(i).is_some()));
    let used = g.use_power(Power::Frost);
    assert_eq!(g.power_blocked(Power::Frost), Some("Already used this wave"), "once per wave, even on an old save");
    let mut steps = 0u64;
    while !matches!(g.phase, Phase::GameOver | Phase::Victory) {
        if !bot::act_as(&mut g, Skill::Expert, 0) { g.step(); }
        g.events.clear();
        steps += 1;
    }
    println!("frost used {used}; played on to {:?} at wave {} ({} steps), lives {}", g.phase, g.wave, steps, g.lives);
}
