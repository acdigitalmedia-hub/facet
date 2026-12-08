# Phase 1.1 — Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves        (implements GENERATION_PLAN.md phase 1.1)
Milestone: Expert wins at least as many bench games as its captured baseline at 20, 40 and 50 waves (Normal, 8 maps x 6 seeds) and more at 40 or 50, the gain confirmed on a second, larger seed set (8 maps x 12 seeds, seeds 7-18); its slowest decision stays inside the budget T2 sets from the baseline; Mazer's results are identical to its baseline; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill expert --len 50 --diff 0 --maps all --seeds 6`
Approved: 2026-12-07   Planner: claude-opus-5-5/high   Plan-hash: 843589953180e648bfd29ab802b4ed4506a79c993f3f9feb1d4d68f353e35df4

## Context
- Bot-only phase: changes live in `core/src/bot.rs` (and `core/src/bin/bench.rs` for the bench itself). No change to rules, balance, creeps, towers, waves (R13, binding). Expert never gets weaker; Amateur < Proficient < Expert holds (R13). Waves 1-50 and endless Last One Standing stay as shipped (R8, R9, binding).
- Today (R1.1-004): `act_as` (bot.rs:62) dispatches Build to `expert_spot` for both `Skill::Expert` and `Skill::Mazer` (bot.rs:71-75). `expert_spot` (bot.rs:445) takes `candidates()` (bot.rs:173: empty non-waypoint cells within ±2 of the route; on-route cells cost one `g.route_with(Some(i))`, game.rs:764), filters `near_path(r,c,2)` (bot.rs:459), scores `gain + tower_w*coverage(r,c,4.0)` with `tower_w` 0.6, or 0.15 once a keeper exists (bot.rs:453-462), stable-sorts desc (bot.rs:468), then looks ahead on the top 8: `total = s + 0.5*follow_up` with strict `>` (bot.rs:470-478). `follow_up` (bot.rs:482) runs `full_route` (path.rs:92, A* per leg, no node cap, path.rs:33) per empty on-route cell within ±4. Off-route candidates are free; on-route ones dominate the cost.
- Keep/rock choice is `expert_choose` (bot.rs:709): forge options :713-726, best keep over `g.placed` by `value_of + recipe_progress` (:729-741, :681), forge if `net >= 0.8*keep` (:744), else `g.keep(combine)` (:752-754; game.rs:942). Placement has no air term; anti-air only enters gem value in `value_of` (bot.rs:639; air :645-646: weight 0.25, or `0.5 + 2*air_short` when `ctx.air_soon`, a flyer wave within 4 waves; `Ctx` bot.rs:591-631).
- Determinism: Expert uses no RNG; ties go to the earliest candidate in grid-index order (stable sort + strict `>`). `bots_never_block_and_replay_the_same` (bot.rs:788-793) asserts `play(skill,3) == play(skill,3)` for all four skills (map 0, Normal, 20 waves, to wave 6; idle < 10_000; route non-empty). No time or node budget exists anywhere; race rivals place on a background thread (race.rs:5).
- Bench (R1.1-004): `--seeds N` runs seeds 1..=N per (skill, map), so `--maps all --seeds 6` = 48 games per skill; `--maps all` = all non-custom maps; `--skill all` = `Skill::ALL` (bot.rs:38), which omits Mazer. Games run on `available_parallelism` threads via `std::thread::scope` (bench.rs:106-125); the worker prints `\r{n}/{total}` at bench.rs:122; summary "N games in Xs" bench.rs:127; table :131-163; `losses by wave` :170-178; `bot decisions` :179-184 = mean and max ms of `act_as` calls that acted, timed with `Instant` (bench.rs:50-57, globals :16-18), excluding `g.step()`. Bench reads `data/balance.json` from cwd, else the embedded copy (data.rs:404-411). The card's bench line says `--skill all ... --seeds 8`: wrong for our 48-game convention and silent about Mazer.
- Starting numbers (R1.1-005, R10, R16; Normal, 48 games): Expert 47 at 20, 39 at 40, 16 at 50; Mazer 48 / 35 / —. Expert decisions: ~12-16 ms mean at 20 waves; 20.3 mean / 107 max at 40; 22.2 mean / 83.5 max at 50. Expert's losses at 40/50: Flyers 18, Gremlins 23/33, Phantoms 28/38, Elder Dragon 30 (x2), mixed waves 42-50; 0 of 6 on Crossroads and Frozen Crossing at 50. Bench wall-clock per run was never saved: T1 makes the bench print it, T2 records it.
- Rejected before (R1.1-005): maze knobs FW, TOP, tower weights, candidate window (no change beyond noise at 112 games); ranking special levels by tower value alone 36 -> 26; gold reserve on power prices 16/48; Expert Recut 36 -> 33. Do not retry these as-is.
- Noise: a change of a few games out of 48 is noise until a second seed set confirms it.

## Rationale
- Observation before optimization: T1-T2 make the bench report progress and time, and capture one baseline from a clean build, because every lever is judged against it and later phases (1.2) reuse it.
- T3 freezes Mazer's search before any lever lands: Mazer models the developer's play and is not retuned, and today it shares `expert_spot`. A refactor whose bench output must be bit-identical isolates "split" from "change".
- Levers one at a time (T4 cheap ones, T5 the two-step lookahead, T6 route cost only if the budget needs it), each benched at 20/40/50 against the running best, so a win or loss is attributable. Cheap levers first: if wider top-N or distinct-cell coverage already lift 40/50, T5 builds on them.
- The confirmation set is seeds 7-18, disjoint from the 1-6 the levers are chosen on, so the milestone's "confirmed" does not re-count the games we tuned on. This needs one small bench flag (`--seed-from`), added in T1.
- T7 (anti-air gem value) is conditional, as the developer settled: it runs only if T4-T6 leave Expert at or below baseline at both 40 and 50. Placement cannot fix flying waves (Elder Dragon at 30 is Expert's most repeated loss), so it is the planned fallback, not a first resort.
- Decision-time budget, set by T2 from the baseline (the milestone's "budget"): Expert's slowest decision at 50 waves at most 3x the baseline max, and its mean at most 3x the baseline mean, both on the 6-seed set on this machine. Why 3x: today's max is ~0.1 s on a background thread; ~0.3 s keeps a rival's 5 placements per round well under a second, so race pace (racetime Expert ~16:08 at 20 waves) barely moves. A lever over budget is either paid for by T6 or dropped.
- No `effort: high`: every done-when is a bench number or a test. No `review: yes`: the milestone is the developer's gate; the playtest of Expert's feel is phase 1.4.

## Interfaces
- `pub enum Skill { Amateur, Proficient, Expert, Mazer }` core/src/bot.rs:26-35; `Skill::ALL` :38 (no Mazer); `Skill::parse` :49
- `pub fn act_as(g: &mut Game, skill: Skill, seed: u64) -> bool` bot.rs:62; Build dispatch :71-75 (`Expert | Mazer => expert_spot(g)`); `set_targets` Expert-only :67-68; `mazer_choose` :91, :536; `wave_powers` Expert and Mazer :98
- `fn proficient_spot(g: &Game) -> Option<Cell>` bot.rs:406; `fn amateur_spot(g, seed)` :422
- `fn expert_spot(g: &Game) -> Option<Cell>` bot.rs:445 (score :452-464, sort :468, lookahead :470-478)
- `fn candidates(g: &Game) -> Vec<(Cell, Cow<'_, [Cell]>)>` bot.rs:173 (on-route `g.route_with(Some(i))` :195)
- `fn coverage(route: &[Cell], c: Cell, range: f32) -> f32` bot.rs:208
- `fn follow_up(g: &Game, c: Cell, route: &[Cell]) -> f32` bot.rs:482 (`full_route` :500)
- `struct Ctx` bot.rs:591, `Ctx::new` :602 (`air_soon` :605, :630; `air_short` :614-631)
- `fn value_of(g: &Game, t: &Tower, i: usize, route: &[Cell], ctx: &Ctx) -> f32` bot.rs:639 (air :645-646)
- `fn expert_choose(g: &mut Game)` bot.rs:709; `pub fn keep(&mut self, combine: bool)` core/src/game.rs:942
- `pub fn route_with(&self, extra: Option<usize>)` game.rs:764
- `pub fn astar(w: i32, h: i32, a: Cell, b: Cell, blocked: &dyn Fn(i32,i32)->bool) -> Option<Vec<Cell>>` core/src/path.rs:33; `pub fn full_route(w, h, waypoints, blocked)` path.rs:92
- Test `bots_never_block_and_replay_the_same` bot.rs:788-793, helper `fn play` :769-786; `bot_runs` game.rs:2446-2452 (readout, no asserts)
- Bench: `fn arg()` core/src/bin/bench.rs:29; flags `--skill` :78-81, `--len` :82, `--diff` :83, `--seeds` :84 (default 8), `--endless` :85, `--maps` :86-90, `--muts` :91-93; game list :96-102; worker loop and `\r` counter :104-125 (line :122); "N games in Xs" :127; decision timing :16-18, :50-57; `bot decisions` :179-184

## Cookbook
- C0004 (bench before/after on identical seeds; per-folder data configs under `.run/<phase>/`; deterministic in map, diff, len, seed, skill)
- Rule M10 (determinism and pinning: fixed tie-breaks)

## Research
- R0-001 — what the last bot round, the 50-wave run and endless LOS learned; open playtest items (T2, T4)
- R0-002 — bot placement, gem scoring, path calls, bench flags and output (T3-T7)
- R1.1-004 — exact interfaces for this phase: `expert_spot`, dispatch, `value_of`, `expert_choose`, path cost, bench flags/timing/threads, the determinism test (all tasks)
- R1.1-005 — rejected Expert knobs with numbers, decision times, where Expert loses at 40/50, noise (T2, T4-T8)

## Developer decides
- (none: the ladder gaps, Mazer in race records and the anti-air fallback were settled at generation approval)

## Triage
- (none)

## Tasks

- T1 | done | title: Bench readiness: PROGRESS lines, run time, a disjoint seed offset, the corrected card line | files: core/src/bin/bench.rs, HOW_WE_WORK.md, cookbook/C0004.md | verify: cargo build --release -p facet-core --bin bench && cargo test --release -p facet-core -- --nocapture | done-when: bench prints `PROGRESS: games n/m` to stderr only when the count changes (replacing the `\r` counter at bench.rs:122) and still prints its "N games in Xs" line; a new `--seed-from K` flag (default 1) runs seeds K..K+N-1, so `--seed-from 7 --seeds 12` is the confirmation set; the win table for `--skill expert --len 20 --seeds 2` is unchanged from before the edit; the card's bench row reads `--skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6` and says 48 games per skill and that `all` omits Mazer; the gate is green
  Research: R1.1-004 (bench.rs lines), R1.1-005 (seeds 6 vs 8 conflict in C0004). C0004 gets the same 6-seed correction. Coder: default tier; a small, test-checked edit.
- T2 | done | title: Bench baseline: capture all four skills at 20/40/50 waves from a clean release build | deps: T1 | files: docs/bench/ | done-when: `docs/bench/gen1-baseline/` holds the raw bench outputs, from a clean `cargo build --release` at T1's commit, for `--skill amateur,proficient,expert,mazer` at `--len 20`, `40` and `50` (`--diff 0 --maps all --seeds 6`) and for `--skill expert,mazer --seed-from 7 --seeds 12` at 20, 40 and 50; a repeat of the Expert len-20 run gives an identical win table (determinism checked); `docs/bench/README.md` states the commit, the commands, each run's wall time, the win counts per skill and length, Expert's and Mazer's `bot decisions` mean/max at each length, and the decision-time budget computed by the Rationale's rule
  Runs follow the long-run recipe (background, `tools/pa_guard.py`, PROGRESS lines; first estimate from the first run's "N games in Xs"). Run sequentially, not in parallel with each other: the bench already uses every core, and parallel runs would distort the decision times the budget comes from. Research: R1.1-005 (earlier numbers to sanity-check against: Expert 47/39/16), R0-001.
- T3 | done | title: Mazer freeze: give Mazer its own copy of today's spot search, results unchanged | deps: T2 | files: core/src/bot.rs | verify: cargo test --release -p facet-core -- --nocapture | done-when: `act_as` sends `Skill::Mazer` to a `mazer_spot` that is today's `expert_spot` (with frozen copies of whichever helpers later tasks will change: `candidates`, `coverage`, `follow_up`), Expert still uses `expert_spot`; bench win tables and losses-by-wave for expert and mazer at 20, 40 and 50 (6 seeds) are identical to T2's baseline; the gate is green
  A refactor with no behaviour change, so identical output is the proof. Research: R1.1-004 (dispatch bot.rs:71-75, helper lines).
- T4 | done | title: Cheap search levers: wider top-N and distinct-cell coverage for Expert, each benched | deps: T3 | files: core/src/bot.rs | verify: cargo test --release -p facet-core -- --nocapture | done-when: each lever tried alone against the running best, with its Expert bench results at 20/40/50 (6 seeds) and decision mean/max in the task log: (a) lookahead width 8 -> 12, 16 and 24 (bot.rs:470); (b) coverage counted once per distinct route cell within range, weighted toward the cells near the keeper, in place of the current `coverage` term for Expert; a lever is kept and committed only if Expert gains 3 or more games over 40+50 combined, loses none at any length below baseline, and stays inside T2's budget; gains of 1-2 are logged as noise and not kept; Mazer's bench output still matches its baseline; the gate is green
  Not a retry of R1.1-005's rejected "TOP" and "tower weights" knobs unless the task log says how this differs (those changed the candidate cut and the weight; (b) changes what coverage measures). Research: R1.1-004, R1.1-005, R0-002.
- T5 | done | title: Two-step lookahead: plan the round's five placements together for Expert, benched | deps: T4 | files: core/src/bot.rs | verify: cargo test --release -p facet-core -- --nocapture | done-when: Expert's placement looks two gems ahead within the round (for each top candidate, the best second placement on the route it leaves, scored on route gain and coverage near where the keeper is likely to stand), with fixed tie-breaks; benched at 20/40/50 (6 seeds) against the running best and kept by T4's rule; if it is over T2's budget, the log gives its decision mean/max and T6 runs; Mazer unchanged; the gate is green
  The round's keep/rock choice (`expert_choose`, bot.rs:709) stays as is unless the log shows the lookahead needs a hint from it; a change to it is a lever of its own, benched alone. Research: R1.1-004 (`follow_up`, cost model), R0-002.
- T6 | done | title: Cheaper route checks: speed up Expert's candidate evaluation to pay for deeper search | deps: T5 | files: core/src/bot.rs, core/src/path.rs | verify: cargo test --release -p facet-core -- --nocapture | done-when: either skipped with the reason in the summary (T4-T5's kept levers are inside T2's budget and no further depth is wanted), or Expert's decision mean/max at 50 waves drops while every bench win table (Expert and Mazer, 20/40/50, 6 seeds) is identical to the state before this task; any depth bought with the saving is a separate lever, benched and kept by T4's rule; the gate is green
  Ideas: re-route only the legs a candidate cell touches; reuse the base route's legs; cap or share `follow_up`'s `full_route` calls. A change to `path.rs` must leave every caller's result identical (game routing uses it too). Research: R1.1-004 (path.rs:33, :92; cost notes).
- T7 | done | title: Anti-air gem value: weigh Expert's anti-air gems higher if search alone failed | deps: T6 | files: core/src/bot.rs | verify: cargo test --release -p facet-core -- --nocapture | done-when: either skipped, with the reason in the summary, because Expert after T4-T6 is above baseline at 40 or 50 on the 6-seed set; or Expert's air term in `value_of` (bot.rs:645-646, `air_soon`/`air_short` in `Ctx` bot.rs:591-631) is tuned for `Skill::Expert` only (Mazer's gem choice unchanged), each value benched at 20/40/50 and kept by T4's rule, with Expert's wave-30 (Elder Dragon) and flyer-wave losses before/after in the log; the gate is green
  Developer-settled fallback: bot-only, gem valuation only, no balance change. Check first whether `mazer_choose` (bot.rs:536) shares `value_of`; if so, gate the change on the skill. Research: R1.1-004 (value_of, Ctx), R1.1-005 (losses by wave).
- T8 | done | title: Confirmation: rerun the final Expert on the disjoint seed set and record results | deps: T7 | files: docs/bench/, TODO.md | done-when: from a clean release build at the phase's last bot commit, `docs/bench/gen1-phase1.1/` holds the raw outputs for `--skill amateur,proficient,expert,mazer` at 20/40/50 (6 seeds) and `--skill expert,mazer --seed-from 7 --seeds 12` at 20/40/50; `docs/bench/README.md` gains the after table beside the baseline: Expert >= baseline at 20, 40, 50 on both sets and > baseline at 40 or 50 on both; Mazer identical to baseline on both; Expert's decision max and mean inside the budget; the ladder (Amateur < Proficient < Expert at 20 and 40) still holds; `cargo test --release -p facet-core -- --nocapture` green; TODO.md ticks the Expert search item with the numbers
  If the disjoint set does not confirm the gain, the task returns `blocked` with both tables and a recommendation (keep, revert to baseline, or replan), never a softer reading of "confirmed". The Amateur/Proficient numbers are 1.2's starting point. Research: R1.1-005 (noise), R0-001.
- T9 | done | title: Phase cleanup: move what the repo still needs out of .run/1.1/ | deps: T8 | done-when: what the project still needs from .run/1.1/ is in its proper place in the repo

## Risks
- The deeper search finds no real gain: earlier knob sweeps moved nothing beyond noise at 112 games (R1.1-005). Detection: T4-T6 logs; T7 is the planned fallback; T8 blocks rather than claiming an unconfirmed gain.
- Overfitting to seeds 1-6: levers are picked on 48 games per length. Detection: T8's disjoint seed set 7-18.
- Noisy decision times: bench times decisions under full-core parallel load, so max is jittery. Mitigation: budget runs sequential, same machine, same thread count; a budget miss is re-run once before it counts.
- Mazer drifts: shared helpers changed under it. Detection: Mazer's bench output compared to baseline in T3-T8.
- A faster or deeper route check changes game routing (path.rs is shared). Detection: T6 requires identical win tables for all benched skills, and the gate.
- Bench runs take longer than expected at 50 waves. Detection: T1 prints wall time; T2 records it to size `--estimate`.

## Changes
- 2026-12-07 router: T1 next -> done
- 2026-12-07 router: T2 next -> done
- 2026-12-07 router: T3 next -> done
- 2026-12-07 router: T4 next -> done
- 2026-12-07 router: T5 next -> done
- 2026-12-07 router: T6 next -> done
- 2026-12-07 router: T7 next -> done
- 2026-12-07 router: T8 next -> done
- 2026-12-07 router: T9 next -> done
