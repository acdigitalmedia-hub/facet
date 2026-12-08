# Phase 1.2 — Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert        (implements GENERATION_PLAN.md phase 1.2)
Milestone: At Normal, 8 maps x 6 seeds, the bench shows Proficient at 20 waves at least 8 wins of 48 above Amateur and at least 5 below Expert (with today's Amateur 24 and Expert 47: 32-42), and Amateur < Proficient < Expert at 40 waves, the order also holding on seeds 7-18; Expert's and Mazer's win tables and losses by wave are identical to phase 1.1's; every kept change is committed with its before/after numbers in `docs/bench/README.md`; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6`
Approved: 2026-12-07   Planner: claude-opus-5-5/high   Plan-hash: 10740f2c75dff1b85270cedd76f764c740e1cb0afa3baeb8a79c03c354c2f636

## Context
- Bot-only phase: changes live in `core/src/bot.rs`, Proficient and (only if T3 runs) Amateur code. No change to rules, balance, creeps, towers, waves (R22, binding). Expert never gets weaker; Mazer is not retuned (R22, generation standing constraints). Race records are phase 1.3, not this phase.
- Ladder targets (R23, binding): Proficient >= Amateur + 8 and <= Expert - 5 wins of 48 at 20 waves; Proficient < Expert at 40 waves; Amateur < Proficient < Expert at 20 and 40 (generation milestone).
- Starting point (phase 1.1 T8, `docs/bench/gen1-phase1.1/`, commit 296c45e; no code change in core/src/data since bot commit 9a9b68c, checked with `git diff 9a9b68c HEAD`): wins of 48 at 20/40/50: Amateur 24/5/2, Proficient 45/7/0, Expert 47/45/26, Mazer 48/35/6; Expert seeds 7-18: 92/76/32 of 96, Mazer 95/49/7. No 12-seed numbers exist yet for Amateur or Proficient: T1 captures them.
- What sets Proficient (R1.2-001): `proficient_spot` (bot.rs:424-437) scores `r.len() - base + 0.15 * coverage(&r, c, 4.0)` (bot.rs:431) over `candidates` filtered by `near_path(&r,c,2)`, strict `>` tie-break, fallback `longest_spot`. Keep/forge is its own `proficient_choose` (bot.rs:631, no notice rates); spend loop bot.rs:309-320. Proficient uses no RNG.
- History (R1.2-002): before ecb14e3 Proficient placed by route gain alone (`longest_spot`): 37/48 at 20, 8/48 at 40. Adding the 0.15 coverage term gave 45 and 7. No bench exists for weights between 0 and 0.15; a 0.3 trial's result was not recorded. So weight 0 should land near 37 at 20 waves (inferred, not benched), inside the band.
- Proficient's 40-wave lead over Amateur is 2 games (7 vs 5): the most fragile part of the ladder. Lowering Proficient may close it.
- Amateur (R1.2-001): `amateur_spot` bot.rs:440 (noise `* 6.0` :448), `amateur_choose` :681 (recipe notice `noise(g,seed,1) < 0.7` :683, combine notice `noise(g,seed,2) < 0.8` :697), spend :294-308 (quality buy 1.5x at 70% :297-299, spare gold 0.5 :301). `noise` :161 is a stateless hash of seed, wave, placed count: deterministic per seed. The 1.1 round's Amateur changes were one commit (609ebe1), so no per-lever numbers exist.
- Shared code (R1.2-001): `coverage` bot.rs:209 is also called by Expert (`value_of` :763/:776/:781, `expert_choose` :837): never change the fn, only the call's arguments in `proficient_spot`. `candidates`, `near_path`, `longest_spot` are shared with Expert (and `near_path`, `longest_spot` with Mazer): untouched. `refine_hardest_hitting` :383 is shared by Amateur, Proficient and Mazer: untouched.
- `bot::act` (bot.rs:55) is `act_as(g, Skill::Proficient, 0)`: the client's debug autoplay and `FACET3D_PLACE` (src/main.rs:656, :1093) and two core tests (game.rs:2111, :2170) use it, so they play the new Proficient. Race rivals of skill Proficient also change: that is the point.
- Noise: 48 games cannot resolve changes under about 3-5 wins (R1.1-005 via R1.2-002); the seed set 7-18 (`--seed-from 7 --seeds 12`, 96 games) is the second look.

## Rationale
- One variable at a time, smallest first: Proficient's coverage weight is a one-literal, Proficient-only change, and it alone caused the 37 -> 45 jump, so it is the first lever (T2). Amateur is touched only if the 40-wave order breaks or the 20-wave gap above Amateur falls short (T3, conditional), because Amateur's 24 is the floor the developer's gap is measured from.
- T1 captures 12-seed before-numbers for Amateur and Proficient first, because the order on seeds 7-18 is part of the milestone and no such numbers exist.
- Choice rule for T2 (no judgment left to taste): among weights whose 6-seed results meet every ladder target, take the one with the largest smaller margin, `min(Expert-5-P20, P20-Amateur-8)`; ties go to the higher weight (the smaller change). Then the chosen weight must keep Amateur < Proficient < Expert at 20 and 40 on seeds 7-18 too, or the next-best weight is tried.
- Expert and Mazer code is not touched, so their bench output must be identical, not merely close: identical is the proof that "Expert unchanged" holds.
- T4 reruns everything from a clean build at the phase's last bot commit, as phase 1.1 T8 did, so the milestone numbers come from one build.
- No `effort: high`: every done-when is a bench number or a test. No `review: yes`: the milestone is the developer's gate; how the bots feel is phase 1.4's playtest.
- Bench runs: sequential, long-run recipe (background, `tools/pa_guard.py`, the bench's own `PROGRESS: games n/m`). Measured wall times (docs/bench/README.md): all four skills at 6 seeds 22 s at 20 waves, 46 s at 40, 53 s at 50; two skills at 12 seeds 29-71 s. A one-skill 6-seed run is ~7-24 s. No decision-time budget applies: Expert and Mazer are not touched, and Proficient's search gets cheaper or stays as is.

## Interfaces
- `pub fn act(g: &mut Game) -> bool` core/src/bot.rs:55 (= `act_as(g, Skill::Proficient, 0)`); callers src/main.rs:656, :1093, core/src/game.rs:2111, :2170
- `pub fn act_as(g: &mut Game, skill: Skill, seed: u64) -> bool` bot.rs:62; Build dispatch :71-76; Choose dispatch :88-93; `spend(g, skill, seed)` :281
- `fn proficient_spot(g: &Game) -> Option<Cell>` bot.rs:424-437; score line :431 `r.len() as f32 - base + 0.15 * coverage(&r, c, 4.0)`; tie-break :432
- `fn proficient_choose(g: &mut Game)` bot.rs:631 (detector need `wave >= 5` :643; pick score :647)
- Proficient spend loop bot.rs:309-320
- `fn amateur_spot(g: &Game, seed: u64) -> Option<Cell>` bot.rs:440 (noise `* 6.0` :448); `fn amateur_choose(g: &mut Game, seed: u64)` :681 (recipe notice :683, combine notice :697); Amateur spend :294-308
- `fn noise(...)` bot.rs:161 (stateless hash; Amateur only)
- Shared, do not change: `fn candidates` bot.rs:174, `fn near_path` :203, `fn coverage(route: &[Cell], c: Cell, range: f32) -> f32` :209, `fn longest_spot` :412, `fn refine_hardest_hitting` :383
- Test `bots_never_block_and_replay_the_same` bot.rs:909-914, helper `fn play(skill: Skill, seed: u64)` :890-907
- Bench core/src/bin/bench.rs: `--skill` :78-81, `--len` :82, `--seeds` :84 (default 8), `--seed-from` :85 (default 1), `--maps` :88-91, `PROGRESS:` :123, `bot decisions:` :182
- Bench capture recipe: `docs/bench/gen1-phase1.1/run.sh` (clean build line, `run()` helper writing `args:`, stdout without the `\r` counter, `wall_s:`)

## Cookbook
- C0004 (bench before/after on identical seeds; deterministic in map, diff, len, seed, skill; confirmation set `--seed-from 7 --seeds 12`)
- Rule M10 (determinism and pinning: fixed tie-breaks)

## Research
- R1.2-001 — current Proficient/Amateur code paths, constants and shared helpers with file:line; bench flag lines (all tasks)
- R1.2-002 — Proficient/Amateur tuning history with numbers (37 -> 45 from the coverage term), losses by wave, noise (T2, T3)
- R1.1-005 — noise at 48 games; Expert knobs already rejected (context for T2's noise reading)
- R0-002 — bot placement and gem scoring map from before 1.1 (background for T3)

## Developer decides
- (none: the ladder gaps, bot-only scope and Expert/Mazer unchanged were settled at generation approval, R22-R23)

## Triage
- P1.1-1: drop -- `.run/1.1/` was already deleted by the phase 1.1 close; nothing left to do

## Tasks

- T1 | done | title: Ladder before-numbers: capture Amateur and Proficient on the 12-seed confirmation set | files: docs/bench/ | done-when: `docs/bench/gen1-phase1.2-before/` holds `commit.txt`, the run script, and raw outputs of `--skill amateur,proficient --seed-from 7 --seeds 12 --diff 0 --maps all` at `--len 20` and `40`, from a release build at HEAD after confirming `git diff 9a9b68c HEAD -- core data` is empty; `docs/bench/README.md` gains a short gen1-phase1.2-before section with those win counts beside the 6-seed numbers from gen1-phase1.1 (Amateur 24/5, Proficient 45/7)
  Two runs, ~1 min each; follow the long-run recipe anyway (background, `tools/pa_guard.py`). Base the script on `docs/bench/gen1-phase1.1/run.sh`. No clean rebuild needed: the bench is deterministic and no code changed since T8's clean build. Research: R1.2-001 (bench flags), R1.2-002. Coder: none needed; bench runs and a doc edit, expert-sized.
- T2 | done | title: Proficient coverage weight: lower the 0.15 term and pick the weight by bench | deps: T1 | files: core/src/bot.rs, docs/bench/README.md | verify: cargo test --release -p facet-core -- --nocapture | done-when: Proficient-only bench results (`--skill proficient --diff 0 --maps all --seeds 6`, at `--len 20` and `40`) for the weight at bot.rs:431 set to 0.10, 0.05 and 0.0 are in the task log; the weight is chosen by the Rationale's rule and its seeds 7-18 results keep Amateur < Proficient < Expert at 20 and 40 against T1's and phase 1.1's numbers; the literal at bot.rs:431 carries the chosen value with the old one in a comment (`// was 0.15`); `docs/bench/README.md` records the sweep and the choice; the gate is green; or, if no weight meets every target, bot.rs is unchanged and the summary gives all results and which target failed, for T3
  Only the literal in `proficient_spot` changes; `coverage` (bot.rs:209) is shared with Expert and stays as is. If 0.10 already lands Proficient at 20 waves in the band with margin, still bench 0.05 and 0.0 so the rule picks with all three in view. If even 0.0 leaves Proficient above Expert - 5 at 20, try the coverage range (`4.0` in the same call) at 3.0 and 2.0 with weight 0.15, by the same rule. A weight of 0 leaves `coverage` uncalled by Proficient; keep the expression (do not delete the term) so the comment shows what was there. Research: R1.2-001 (bot.rs:424-437, shared helpers), R1.2-002 (37 at weight 0 inferred, 45 at 0.15). Coder: default tier; a one-literal change benched in a short loop.
- T3 | done | title: Amateur fallback: lower Amateur's notice rates only if Proficient's change broke the ladder | deps: T2 | files: core/src/bot.rs, docs/bench/README.md | verify: cargo test --release -p facet-core -- --nocapture | done-when: either skipped, with the numbers in the summary, because after T2 Amateur < Proficient at 40 waves on both seed sets and Proficient >= Amateur + 8 at 20 on the 6-seed set; or Amateur's combine notice (bot.rs:697, 0.8) and then recipe notice (:683, 0.7) are lowered one at a time (steps of 0.05-0.1, never below the pre-1.1 values 0.65 and 0.5), each benched (`--skill amateur`, 20 and 40, 6 seeds) and the first value that restores every ladder target on the 6-seed set and the order on seeds 7-18 is kept with the old value in a comment; `docs/bench/README.md` records the tries; the gate is green
  The scope allows Amateur's recipe and combine notice only; other Amateur levers (placement noise, quality buy) stay as they are. If no value restores the ladder, return `blocked` with the tables and a recommendation; never a softer reading of the targets. Research: R1.2-001 (Amateur lines), R1.2-002 (609ebe1 history, pre-1.1 values). Coder: default tier.
- T4 | done | title: Ladder confirmation: clean rebuild, rerun all four skills on both seed sets, record | deps: T3 | files: docs/bench/, TODO.md | done-when: from a clean release build at the phase's last bot commit, `docs/bench/gen1-phase1.2/` holds `commit.txt`, the run script, and raw outputs of `--skill amateur,proficient,expert,mazer --diff 0 --maps all --seeds 6` at 20, 40 and 50, and `--skill amateur,proficient,expert,mazer --seed-from 7 --seeds 12` at 20 and 40; Expert's and Mazer's win tables and losses by wave are identical to `docs/bench/gen1-phase1.1/` in every run they share; Amateur's are identical too unless T3 changed it; at 20 waves (6 seeds) Proficient >= Amateur + 8 and <= Expert - 5; at 40 waves Amateur < Proficient < Expert on both seed sets; `docs/bench/README.md` gains the after table beside phase 1.1's; TODO.md's Notes record the ladder numbers; `cargo test --release -p facet-core -- --nocapture` green
  Script based on `docs/bench/gen1-phase1.1/run.sh` (its clean-build line). If any target misses or Expert/Mazer output differs, return `blocked` with both tables and a recommendation. Research: R1.2-001, R1.1-005 (noise). Coder: none needed; bench runs and docs, expert-sized.
- T5 | done | title: Phase cleanup: move what the repo still needs out of .run/1.2/ | deps: T4 | done-when: what the project still needs from .run/1.2/ is in its proper place in the repo
  `.run/1.2/` already held `t3/` and `t4/c1/` before this phase started: phase 1.1's T3 and T4 scratch (a bench compare script and the T4 lever table, both recorded in phase-1.1's logs and docs/bench/README.md). Delete them unless something there is missing from those records.

## Risks
- Lowering Proficient pulls it to or below Amateur at 40 waves (lead today 7 vs 5). Detection: T2's 40-wave runs; T3 is the planned fallback; T4 blocks rather than claiming the order.
- The inferred 37 at weight 0 is wrong and no weight lands in 32-42. Detection: T2's sweep; T2's coverage-range fallback; else T2 reports and T3 or a replan follows.
- 6-seed overfitting: a weight that fits 48 games misses on 96. Detection: the order on seeds 7-18 is required in T2 and T4.
- Proficient's change moves core tests that play `bot::act` (game.rs:2111 waits for mid-wave state at wave 3; game.rs:2170 asserts a valid placement exists). Detection: the gate in T2 and T3; a failing test is a bug to fix in Proficient's change, never by editing the test's expectations.
- Expert or Mazer drift through a shared helper. Prevention: only literals in `proficient_spot` / `amateur_choose` change; detection: T4's identical-output check.

## Changes
- 2026-12-07 router: T1 next -> done
- 2026-12-07 router: T2 next -> done
- 2026-12-07 router: T3 next -> done
- 2026-12-07 router: T4 next -> done
- 2026-12-07 router: T5 next -> done
