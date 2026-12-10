# Generation 1 — Bots and playtest follow-ups: deeper Expert maze search, race records

Goal: a stronger Expert built on a deeper maze search, a bot ladder that stays clearly ordered, race win records per opponent, and one playtest round over everything that has shipped since v0.1.15 but not been played yet.
Done-criteria: the union of the four phase milestones: Expert beats its bench baseline at long runs without losing ground at 20 waves; Amateur < Proficient < Expert holds at 20 and 40 waves with the agreed gaps; a won race adds a win against each rival skill in the lineup, shown on the New Run record line, and old saves still load; the developer has played the release that carries all of it and signed off or filed fixes.

## Phases

<!-- Line grammar (parsed by launch.py, genend_index.py, plan_edit.py gen-close):
     - <G>.<n> <name> | milestone: … | scope: … | depends: — | status: open|closed | phase-end: phase-ends/PhaseEnd_Phase<N>.md
     Order = build order. `depends:` names phase ids or `—`. Only plan_edit.py gen-close|gen-open flips `status:`. -->

- 1.1 Expert search: give Expert a deeper maze search, benched before and after at 20/40/50 waves | milestone: Expert wins at least as many bench games as its captured baseline at 20, 40 and 50 waves (Normal, 8 maps x 6 seeds) and more at 40 or 50, the gain confirmed on a second, larger seed set (8 maps x 12 seeds); its slowest decision stays inside the budget the phase sets from the baseline; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill expert --len 50 --diff 0 --maps all --seeds 6` | scope: first, bench readiness: `bench.rs` prints `PROGRESS: games n/m` lines (long-run recipe), the card's bench line is corrected (`--seeds 6` = 48 games per skill; `all` omits Mazer), and a baseline for all four skills at 20/40/50 is captured from a clean release build at HEAD into a tracked file (`docs/bench/`). Then the search itself, in `core/src/bot.rs` only: today `expert_spot` (bot.rs:445) scores each candidate by route gain plus a coverage term and gives the top 8 a one-gem lookahead (bot.rs:468-482); levers to try, one at a time, each benched and kept only if it helps: wider top-N, a two-step lookahead over the round's 5 placements (which rocks to keep as maze, which spot gets the keeper), coverage measured on distinct cells near the keeper, cheaper route evaluation to pay for depth. The deeper search applies to `Skill::Expert` only; Mazer keeps the current search. Decision time measured with bench's `bot decisions` line before and after | depends: — | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.1.md | research: R0-002, R0-001
- 1.2 Bot ladder: re-bench all skills and set Proficient clearly between Amateur and Expert | milestone: at Normal, 8 maps x 6 seeds, the bench shows Amateur < Proficient < Expert at 20 and 40 waves with the gaps the developer settles at plan approval, Expert unchanged from 1.1's result, and every change committed with its before/after numbers. Command: `cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6` | scope: `core/src/bot.rs` only: re-measure the ladder after 1.1; if Proficient sits too close to Expert at 20 waves (45 vs 47 of 48 today), lower the 0.15 coverage weight in `proficient_spot` (bot.rs:406-413) or adjust Amateur's recipe and combine notice, chosen by bench; no change if the gaps already hold | depends: 1.1 | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.2.md | research: R0-001, R0-002
- 1.3 Race records: count wins against each rival skill and show them on the New Run page | milestone: after winning a Race and a Last One Standing run against a lineup with Amateur and Expert in it, the New Run record line for that setup shows one more win against each of them, a save.json from v0.1.15 still loads with its records intact, and `cargo test --release -p facet-core -- --nocapture` is green with a new store/load round-trip test | scope: a `#[serde(default)]` per-skill win (and race) count on `Record` (core/src/save.rs:10-20), keyed by the existing record key and contest key; written at race settle in `src/main.rs` (1162-1201), including Last One Standing wins, which today never reach `record_win` because that contest has no Victory (core/src/game.rs:2379); shown on the New Run record line (src/ui.rs:1470-1488) and, if it fits, the results screen; debug runs still write nothing | depends: — | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.3.md | research: R0-003
- 1.4 Playtest round: ship one release and playtest the bots, records, New Run page and long runs | milestone: the developer has played the release carrying 1.1-1.3 and signed off on each playtest item or filed the fixes, and the small fixes are committed. Command: `cargo run --release` | scope: an agent-side screenshot pass first (`FACET3D_SHOT`) over the New Run states R18 left unseen (focus ring and gold bar, Last One Standing, no rivals); a version bump for the developer to tag and push (the Deck needs the CI AppImage); then review tasks: the New Run page on a controller (focus highlight, row skipping, chip toggling) and with the mouse; races against Amateur, Proficient and Expert at 20 and 40 waves (feel, pace, Expert as a challenge, no stutter from its search); the 50-wave run (wave 41 mixed wave and forecast, bosses at 45 and 50, Crossroads and Frozen Crossing); endless Last One Standing (both endings, resume, other contests unchanged); the race records line. Small fixes land in the phase; anything larger goes to `TODO.md` | depends: 1.1, 1.2, 1.3 | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.4.md | research: R0-001, R0-003

## Ordering rationale

- Observation before optimization: 1.1 starts by making the bench report progress and by capturing a baseline from a clean build, because every later bot change is judged against it.
- 1.1 before 1.2: the ladder can only be set once Expert's final strength is known; tuning Proficient against today's Expert would be redone after 1.1.
- 1.3 depends on nothing in 1.1-1.2 and touches different files (save, race settle, UI); it runs third so the bot phases' bench runs are not disturbed by client rebuilds, and so the playtest can try the records against the new bots.
- 1.4 last: validation is its own phase, and one release covering all three changes plus the already-shipped but unplayed work (New Run redesign, 50-wave run, endless Last One Standing) costs the developer one playtest session instead of several.

## Standing constraints

- Bot work (1.1, 1.2) changes only `core/src/bot.rs` and what it calls; no change to rules, balance, creeps, towers or waves unless the developer says so (R13, in force).
- Expert never gets weaker; Amateur < Proficient < Expert stays (R13). Mazer models the developer's own play; its behaviour is not retuned, and it is benched only as a readout.
- Every bot change is benched before and after (Normal, 8 maps x 6 seeds = 48 games per skill, identical seeds, release build) and committed only if it helps. A win count that moves by a few games is noise until a second seed set confirms it (the last bot round saw no real change at 112 games for several knobs).
- Bots stay deterministic: fixed tie-breaks, `bots_never_block_and_replay_the_same` stays green.
- Expert's deeper search must not stutter races: rivals decide while the player plays, so the slowest-decision figure from bench is a gate, not a curiosity.
- Waves 1-50, the 50-wave content and endless Last One Standing stay as shipped (R8, R9, in force).
- Saves stay backward compatible: new record fields use `#[serde(default)]`; debug runs (any `FACET3D_*`) and tests never write the real save.
- Long bench runs follow the long-run recipe (background, `tools/pa_guard.py`, `PROGRESS:` lines).
- Out of scope this generation: flyer and maze rule redesign, mutators, audit leftovers (A-02, A-05 and the rest of R3/R4), leaderboards and all multiplayer (on hold), and the forecast's invisible-kind check for mixed waves (R12; the 50-wave playtest will show whether it matters).

## Research

- R0-001 — what the last bot round, the 50-wave run and endless Last One Standing learned; rejected Expert knobs; open playtest items (1.1, 1.2, 1.4)
- R0-002 — bot entry points, placement and gem scoring with file:line, path calls, the bot test, bench flags and output (1.1, 1.2)
- R0-003 — `Record` and save layout, record keys, race settle and record writes, record display, race trophies, save tests (1.3, 1.4)

## Developer decides

- Proficient's place in the ladder (1.2): how far below Expert it should sit at 20 waves. Recommended: Proficient at least 5 wins of 48 below Expert and at least 8 above Amateur at 20 waves, and below Expert at 40 waves (today 45 vs 47 vs 24 at 20 waves, so Proficient would come down a little).
- Mazer in race records (1.3): you named wins against Amateur, Proficient and Expert; Mazer is also a rival you can pick. Recommended: count Mazer too, so every rival in a lineup is credited.
- Expert's gem choice as a second lever (1.1): its biggest losses come from flying waves (Elder Dragon at wave 30 leaks about 4 lives), which no maze search can fix. Recommended: allow a bot-only change to how Expert values anti-air gems if the maze search alone does not lift the 40- and 50-wave results.

## Changes

<!-- - <date> claude|developer: <what> — <why> -->
- 2026-12-07 router: phase 1.1 status -> closed
- 2026-12-08 router: phase 1.2 status -> closed
- 2026-12-08 router: phase 1.3 status -> closed
- 2026-12-09 router: phase 1.4 status -> closed
