//! Gold over a run: income, spending and the bank per wave, for a bot.
//! `cargo run --release -p facet-core --example gold -- [map] [skill] [waves]`
use facet_core::bot::{self, Skill};
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Game, Phase};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (bal, _) = Balance::load();
    let (maps, _) = MapDef::load_all();
    let skill = a.get(2).and_then(|s| Skill::parse(s)).unwrap_or(Skill::Mazer);
    let len: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(40);
    let ms: Vec<usize> = match a.get(1).and_then(|v| v.parse().ok()) { Some(m) => vec![m], None => (0..maps.len()).filter(|&m| !maps[m].custom).collect() };
    let mut bank = vec![(0u64, 0u64, 0u64, 0u32); len as usize];
    for m in ms {
        let mut g = Game::with_options(bal.clone(), maps[m].clone(), 0, len, vec![], Some(3));
        let mut spent = 0u64;
        let mut earned = 0u64;
        let mut last_gold = g.gold;
        let mut wave = 0;
        loop {
            g.events.clear();
            if matches!(g.phase, Phase::GameOver | Phase::Victory) { break; }
            let before = g.gold;
            if !bot::act_as(&mut g, skill, 3) { g.step(); }
            if g.gold < before { spent += (before - g.gold) as u64; }
            if g.gold > before { earned += (g.gold - before) as u64; }
            if g.wave != wave && (g.wave as usize) <= bank.len() {
                let k = g.wave as usize - 1;
                bank[k].0 += g.gold as u64; bank[k].1 += earned; bank[k].2 += spent; bank[k].3 += 1;
                wave = g.wave; earned = 0; spent = 0;
            }
            last_gold = g.gold;
        }
        let _ = last_gold;
    }
    println!("wave  runs  bank(avg)  earned/wave  spent/wave");
    for (k, (b, e, s, n)) in bank.iter().enumerate() {
        if *n > 0 && (k % 4 == 3 || k < 4) {
            println!("{:4}  {:4}  {:9}  {:11}  {:10}", k + 1, n, b / *n as u64, e / *n as u64, s / *n as u64);
        }
    }
}
