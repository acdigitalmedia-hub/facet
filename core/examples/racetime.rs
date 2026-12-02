//! Race times per bot skill on every built-in map: `cargo run --release -p facet-core --example racetime -- [waves]`.
use facet_core::bot::Skill;
use facet_core::data::{Balance, MapDef};
use facet_core::game::{Contest, Game, clock_text};
use facet_core::race::{RIVAL_SKILLS, field};
fn main() {
    let len: u32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(20);
    let (bal, _) = Balance::load();
    let (maps, _) = MapDef::load_all();
    let mut sums = vec![(0.0f32, 0u32, 0.0f64); RIVAL_SKILLS.len()];
    for map in maps.iter().filter(|m| !m.custom) {
        let mut g = Game::with_options(bal.clone(), map.clone(), 0, len, Vec::new(), Some(5));
        g.contest = Contest::Race;
        let mut rivals = field(&g, &RIVAL_SKILLS, 9);
        while rivals.iter().any(|r| !r.finished()) {
            for r in &mut rivals {
                r.tick(0, false, false, false);
                r.game_now();
            }
        }
        let mut line = format!("{:16}", map.name);
        for (k, r) in rivals.iter_mut().enumerate() {
            let s = r.status();
            let b = r.game_now().stats.build_time;
            match s.time {
                Some(t) => {
                    line += &format!("  {:10} {:>6} (build {:>5}, -{:2})", r.skill.name(), clock_text(t), clock_text(b as f32), r.game_now().stats.lives_lost);
                    sums[k].0 += t;
                    sums[k].1 += 1;
                    sums[k].2 += b;
                }
                None => line += &format!("  {:10} {:>6} {:>22}", r.skill.name(), "DNF", format!("(out on {})", s.wave)),
            }
        }
        println!("{line}");
    }
    for (k, s) in RIVAL_SKILLS.iter().enumerate() {
        let (t, n, b) = sums[k];
        if n > 0 {
            println!("{:10} finished {n}/8, average {} (building {})", s.name(), clock_text(t / n as f32), clock_text((b / n as f64) as f32));
        }
    }
    let _ = Skill::Expert;
}
