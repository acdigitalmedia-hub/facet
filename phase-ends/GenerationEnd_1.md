# GenerationEnd — Generation 1: Bots and playtest follow-ups: deeper Expert maze search, race records
Closed: 2026-12-09 | Phases: 4 (4 closed)

## Phases
- 1.1 | Expert search: give Expert a deeper maze search, benched before and after at 20/40/50 waves | milestone: Expert wins at least as many bench games as its captured baseline at 20, 40 and 50 waves (Normal, 8 maps x 6 seeds) and more at 40 or 50, the gain confirmed on a second, larger seed set (8 maps x 12 seeds); its slowest decision stays inside the budget the phase sets from the baseline; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill expert --len 50 --diff 0 --maps all --seeds 6` | closed | phase-ends/PhaseEnd_Phase1.1.md
- 1.2 | Bot ladder: re-bench all skills and set Proficient clearly between Amateur and Expert | milestone: at Normal, 8 maps x 6 seeds, the bench shows Amateur < Proficient < Expert at 20 and 40 waves with the gaps the developer settles at plan approval, Expert unchanged from 1.1's result, and every change committed with its before/after numbers. Command: `cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6` | closed | phase-ends/PhaseEnd_Phase1.2.md
- 1.3 | Race records: count wins against each rival skill and show them on the New Run page | milestone: after winning a Race and a Last One Standing run against a lineup with Amateur and Expert in it, the New Run record line for that setup shows one more win against each of them, a save.json from v0.1.15 still loads with its records intact, and `cargo test --release -p facet-core -- --nocapture` is green with a new store/load round-trip test | closed | phase-ends/PhaseEnd_Phase1.3.md
- 1.4 | Playtest round: ship one release and playtest the bots, records, New Run page and long runs | milestone: the developer has played the release carrying 1.1-1.3 and signed off on each playtest item or filed the fixes, and the small fixes are committed. Command: `cargo run --release` | closed | phase-ends/PhaseEnd_Phase1.4.md

## Decisions that still bind
- T2 — decision times for the budget come from single-skill runs (`--skill expert` alone); pooled multi-skill runs mix skills in the `bot decisions` line.
-

## Deferred
- from T9: close may delete `.run/1.1/` whole. (unconsumed)
- from T5: nothing (unconsumed)
- from T4: nothing. (unconsumed)
- from T8: nothing. (unconsumed)

## Plain-English Recap
{{AUTHORED:recap}}
