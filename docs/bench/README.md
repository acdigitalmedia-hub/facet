# Bench results

Raw outputs per capture live in subfolders; never edited. Bench: `core/src/bin/bench.rs`.

## gen1-baseline (phase 1.1 T2)

- Commit: `1b73e18` (code identical to T1's `d3ca116`: `git diff d3ca116 1b73e18 -- core src data Cargo.*` empty).
- Build: `cargo clean --release -p facet-core && cargo build --release && cargo build --release -p facet-core --bin bench`
  (root `cargo build --release` does not build the `bench` bin).
- Machine: developer's Linux box, all cores (`available_parallelism`). Runs were sequential.
- Script: each run is `target/release/bench <args>`; file = header line, stdout, `wall_s:`.

Runs (all `--diff 0 --maps all`):

| file | args | wall s |
|---|---|---|
| all6-len20 | `--skill amateur,proficient,expert,mazer --len 20 --seeds 6` | 22 |
| all6-len40 | same, `--len 40` | 46 |
| all6-len50 | same, `--len 50` | 53 |
| conf12-len20 | `--skill expert,mazer --seed-from 7 --seeds 12 --len 20` | 29 |
| conf12-len40 | same, `--len 40` | 63 |
| conf12-len50 | same, `--len 50` | 71 |
| expert6-len20 / -repeat | `--skill expert --len 20 --seeds 6` | 7 / 7 |
| timing-{expert,mazer}-len{20,40,50} | `--skill <one> --len <L> --seeds 6` | 7-24 |

Determinism: `expert6-len20` and `expert6-len20-repeat` win tables and loss lines are identical (only the timing lines differ).

Wins, 6-seed set (48 games each):

| skill | 20 | 40 | 50 |
|---|---|---|---|
| Amateur | 24 | 5 | 2 |
| Proficient | 45 | 7 | 0 |
| Expert | 47 | 39 | 16 |
| Mazer | 48 | 35 | 6 |

Wins, confirmation set (seeds 7-18, 96 games each):

| skill | 20 | 40 | 50 |
|---|---|---|---|
| Expert | 90 | 66 | 28 |
| Mazer | 95 | 49 | 7 |

Decision times (`bot decisions` from the single-skill timing runs, 6 seeds; mixed-skill runs pool all skills):

| skill | 20 mean/max ms | 40 mean/max ms | 50 mean/max ms |
|---|---|---|---|
| Expert | 20.0 / 79.1 | 24.1 / 85.0 | 24.7 / 117.4 |
| Mazer | 21.0 / 93.9 | 26.0 / 102.7 | 25.4 / 100.8 |

Timing noise: Expert len 20 measured twice more at 21.3/92.5 (expert6-len20) and in pooled runs; the max moves ~±15 ms run to run.

## Decision-time budget (phase 1.1 Rationale: 3x the Expert 50-wave 6-seed baseline, this machine)

- Expert mean at 50 waves ≤ **74 ms** (3 × 24.7)
- Expert slowest decision at 50 waves ≤ **352 ms** (3 × 117.4)

Measured with `--skill expert --len 50 --diff 0 --maps all --seeds 6` alone (not pooled with other skills).

## gen1-phase1.1 (phase 1.1 T8, after T4's Expert spot change `9a9b68c`)

- Commit: `296c45e` (last bot commit `9a9b68c`). Same build line as the baseline, after `cargo clean --release -p facet-core`.
- Files: same names as gen1-baseline (all6-, conf12-, timing-expert-len{20,40,50}); header `args:`, stdout without the `\r` counter, `wall_s:`.

Wins, after (baseline):

| skill | set | 20 | 40 | 50 |
|---|---|---|---|---|
| Amateur | 6 seeds /48 | 24 (24) | 5 (5) | 2 (2) |
| Proficient | 6 seeds /48 | 45 (45) | 7 (7) | 0 (0) |
| Expert | 6 seeds /48 | 47 (47) | 45 (39) | 26 (16) |
| Mazer | 6 seeds /48 | 48 (48) | 35 (35) | 6 (6) |
| Expert | seeds 7-18 /96 | 92 (90) | 76 (66) | 32 (28) |
| Mazer | seeds 7-18 /96 | 95 (95) | 49 (49) | 7 (7) |

Mazer per-map columns are identical to the baseline in all six runs. Expert decisions (timing-expert runs) are 24.3/110.3 ms at 20 waves, 33.6/273.1 at 40 and 33.1/151.1 at 50 (mean/max), which is inside the 74/352 ms budget.

## gen1-phase1.2-before (phase 1.2 T1, ladder before-numbers)

- Commit: `ea09a66`; `git diff 9a9b68c HEAD -- core data` empty (checked in `run.sh`). Incremental release build of `bench`.
- Files: conf12-len{20,40}, `--skill amateur,proficient --seed-from 7 --seeds 12 --diff 0 --maps all`; same format as gen1-phase1.1.

Wins, seeds 7-18 /96 (6 seeds /48 from gen1-phase1.1):

| skill | 20 | 40 |
|---|---|---|
| Amateur | 52 (24) | 3 (5) |
| Proficient | 81 (45) | 33 (7) |

## gen1-phase1.2 T2: Proficient coverage weight sweep (bot.rs `proficient_spot`, was 0.15)
Seeds 1-6, `--skill proficient --diff 0 --maps all --seeds 6`, wins of 48 at len 20 / 40:
- 0.15 (before): 45 / 7 · 0.10: 47 / 16 · 0.05: 46 / 13 · 0.0: 37 / 8
- Band at 20 (Amateur 24 + 8 .. Expert 47 - 5) = 32..42: only 0.0 qualifies (margin min(5,5) = 5); 40w 8 < Expert 45, > Amateur 5.
- Chosen: 0.0 (coverage term kept in the expression, multiplied by 0).
- Confirmation seeds 7-18 (`--seed-from 7 --seeds 12`), wins of 96 at 20 / 40: Proficient 79 / 29, vs Amateur 52 / 3 (T1), Expert 92 / 76 (1.1 T8): order holds.

## gen1-phase1.2 (phase 1.2 T4, ladder after; last bot commit `1d85ee6`, T3 skipped)

- Commit: `a73e00c`. `run.sh`: clean build (`cargo clean --release -p facet-core`), then all6-len{20,40,50} and conf12-len{20,40} with all four skills; same format as gen1-phase1.1.
- Amateur, Expert, Mazer per-map tables and losses by wave identical to gen1-phase1.1 in every shared run (Amateur 12-seed vs gen1-phase1.2-before).

Wins, after (phase 1.1 / 1.2-before):

| skill | set | 20 | 40 | 50 |
|---|---|---|---|---|
| Amateur | 6 seeds /48 | 24 (24) | 5 (5) | 2 (2) |
| Proficient | 6 seeds /48 | 37 (45) | 8 (7) | 1 (0) |
| Expert | 6 seeds /48 | 47 (47) | 45 (45) | 26 (26) |
| Mazer | 6 seeds /48 | 48 (48) | 35 (35) | 6 (6) |
| Amateur | seeds 7-18 /96 | 52 (52) | 3 (3) | - |
| Proficient | seeds 7-18 /96 | 79 (81) | 29 (33) | - |
| Expert | seeds 7-18 /96 | 92 (92) | 76 (76) | - |
| Mazer | seeds 7-18 /96 | 95 (95) | 49 (49) | - |

Ladder (R23): at 20 waves Proficient 37 is inside [Amateur+8 = 32, Expert-5 = 42]; at 40 waves Amateur < Proficient < Expert on both sets (5 < 8 < 45; 3 < 29 < 76).

## v0.1.17: three new specials (Wayfinder, Bloodstone, Skyreaver)

- Files: all6-len{20,40,50}, `--skill amateur,proficient,expert,mazer --diff 0 --maps all --seeds 6`, run on
  the working tree after `commit.txt` with the new specials in `data/balance.json`.
- Bots forge any recipe the moment it's ready, so new recipes change their play.

Wins /48 at 20 / 40 / 50 (v0.1.16 in brackets):

| skill | 20 | 40 | 50 |
|---|---|---|---|
| Amateur | 22 (24) | 0 (5) | 0 (2) |
| Proficient | 36 (37) | 9 (8) | 4 (1) |
| Expert | 47 (47) | 44 (45) | 25 (26) |
| Mazer | 48 (48) | 32 (35) | 8 (6) |

Amateur's 40-wave loss comes from Wayfinder (benched with each new special left out: without Wayfinder
4/48, without Bloodstone or Skyreaver 0/48): Amateur forges it wherever its ingredients lie, often with
little road in range. Wayfinder's base damage was raised (40 → 80, +5% per road cell instead of 6%) so a
poorly placed one still pays for its gems; the ladder Amateur < Proficient < Expert holds at every length.
