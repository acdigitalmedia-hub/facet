# PhaseEnd — Phase 1.1: Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves (implements Gen 1.1)
Approved: 2026-12-07 | Closed: 2026-12-07 | Planner: claude-opus-5-5/high | Tasks: 9 done, 0 superseded

## Milestone
Milestone: Expert wins at least as many bench games as its captured baseline at 20, 40 and 50 waves (Normal, 8 maps x 6 seeds) and more at 40 or 50, the gain confirmed on a second, larger seed set (8 maps x 12 seeds, seeds 7-18); its slowest decision stays inside the budget T2 sets from the baseline; Mazer's results are identical to its baseline; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill expert --len 50 --diff 0 --maps all --seeds 6`
Confirmed by the developer at the close.

## Tasks
- T1 — Bench readiness: PROGRESS lines, run time, a disjoint seed offset, the corrected card line | Done: bench prints `PROGRESS: games n/m` to stderr and takes `--seed-from K`; card + C0004 bench line use 6 seeds. Summary: The balance bench now reports progress in a form the run guard reads and can run a separate set of seeds for confirming a result. The documented bench command was corrected to 6 seeds and the four skills by name, since `all` leaves out Mazer. | commit: d3ca116 | tasks/T1.md | logs/T1.md
- T2 — Bench baseline: capture all four skills at 20/40/50 waves from a clean release build | Done: `docs/bench/gen1-baseline/` holds raw outputs; `docs/bench/README.md` has wins, wall times, decision times, budget. Summary: Captured the baseline every later lever is compared against. Expert wins 47/39/16 of 48 at 20/40/50 waves, Mazer 48/35/6; on the 12-seed confirmation set Expert 90/66/28 and Mazer 95/49/7 of 96. The bench is deterministic. The decision-time budget is an Expert mean of at most 74 ms and a slowest decision of at most 352 ms at 50 waves. | commit: - | tasks/T2.md | logs/T2.md
- T3 — Mazer freeze: give Mazer its own copy of today's spot search, results unchanged | Done: `act_as` sends `Skill::Mazer` to `mazer_spot` (frozen copy of `expert_spot` with `mazer_candidates`, `mazer_coverage`, `mazer_follow_up`); Expert unchanged. Summary: Mazer now has its own copy of the spot search, so later Expert tuning cannot move Mazer. Bench output at 20, 40 and 50 waves (all four skills, 6 seeds) is identical to the T2 baseline apart from wall-clock lines. | commit: - | tasks/T3.md | logs/T3.md
- T4 — Cheap search levers: wider top-N and distinct-cell coverage for Expert, each benched | Done: Expert's spot score uses `keeper_view` (distinct route cells within range 4, each once, weight 1+idx/len) instead of `coverage`; lookahead width stays 8. Summary: Two cheap ways to make Expert pick better tower spots were each benched on their own. Looking further down the candidate list helped a little but cost time. Counting each path cell a tower covers only once, and weighting cells near the end of the path more, helped a lot (16 more wins over the 40- and 50-wave runs), so only that change was kept. | commit: 9a9b68c | tasks/T4.md | logs/T4.md
- T5 — Two-step lookahead: plan the round's placements together for Expert | Done: Two-gem lookahead built and benched at 20/40/50; it lost wins at 40 and 50 in both weightings, so it was rejected and bot.rs is unchanged. Summary: Expert was taught to judge each tower spot by the best second gem it leaves room for, counting both the extra maze length and how well the path still passes the round's strongest gem. Benched against the current best, it won fewer games at 40 and 50 waves, so it was not kept. Expert stays at 47/45/26 wins out of 48 at 20/40/50. | commit: f11e03d | tasks/T5.md | logs/T5.md
- T6 — Cheaper route checks: speed up Expert's candidate evaluation to pay for deeper search | Done: Skipped by the done-when's skip branch; no code changed. Summary: This task would only have been needed if the deeper search had pushed Expert's thinking time over the allowed budget. The kept improvement and every rejected variant stayed well inside it, and no further depth is planned, so the speed-up was skipped as the approved plan allows. | commit: - | tasks/T6.md | logs/T6.md
- T7 — Anti-air gem value: weigh Expert's anti-air gems higher if search alone failed | Done: Skipped by the done-when's skip branch; no code changed. Summary: This fallback was only allowed if the deeper maze search left Expert no better than before at both 40 and 50 waves. Expert now wins 45 of 48 at 40 waves (was 39) and 26 at 50 (was 16), so the gem valuation stays as it is, as the developer's decision requires. | commit: - | tasks/T7.md | logs/T7.md
- T8 — Confirmation: rerun the final Expert on the disjoint seed set and record results | Done: Phase 1.1 Expert gain confirmed on both seed sets; after table in docs/bench/README.md; TODO ticked. Summary: Rebuilt the bench from clean at the phase's final commit and reran every baseline configuration. Expert won as many or more games everywhere and clearly more at 40 and 50 waves, on the tuning seeds and on 12 fresh seeds. Mazer matched its baseline game for game, the skill ladder held, and decision times stayed well inside the budget. | commit: - | tasks/T8.md | logs/T8.md
- T9 — Phase cleanup: move what the repo still needs out of .run/1.1/ | Done: `.run/1.1/` holds only gate run.sh logs; T2 baseline script kept at `docs/bench/gen1-baseline/run_all.sh`. Summary: Checked the phase scratch folder for anything the project still needs. The only lasting item was the script that produced the generation baseline benches; it now sits beside those results so the baseline can be reproduced. The rest is gate logs, left for the close to delete. | commit: - | tasks/T9.md | logs/T9.md

## Decisions that still bind
- T2 — decision times for the budget come from single-skill runs (`--skill expert` alone); pooled multi-skill runs mix skills in the `bot decisions` line.
-

## Rules proposed
- (none)

## Cookbook entries added
- (none)

## Research
R0-001 | Digest bot-improvement (bots.c1), 50-wave (waves50.c1), endless LOS (endless.c1), TODO 14/15/19/22/23 + Notes, cookbook C0004; plan Expert maze search, bench tuning, race records, playtests. Read-only. | Bots, 50-wave and Last One Standing: what was learned, what remains to playtest | bots, expert, bench, waves50, endless, last-one-standing, race, playtest | retriever-digest | 2026-12-07 | 40 lines
R0-002 | map how bots choose maze spots and gems, and how bench measures them, for a plan deepening Expert's maze search and tuning Proficient/Amateur | Bot maze placement, gem choice, and bench measurement (core/src/bot.rs) | bot, expert, proficient, amateur, mazer, bench, placement, gems, path | retriever-code | 2026-12-07 | 93 lines
R0-003 | generation plan: per-opponent race win records (TODO 15). Read-only code survey. | Race records: where records and race results are stored, decided and shown | race, records, save, trophy, ui, last-one-standing | retriever-code | 2026-12-07 | 48 lines
R1.1-004 | phase plan 1.1 "Expert search", ## Interfaces | Expert maze-search interfaces (Gem TD core) | bot, expert, placement, bench, interfaces, read-only | retriever-code | 2026-12-07 | 66 lines
R1.1-005 | What earlier Expert/bench work the phase 1.1 plan must respect (rejected knobs, bench times, where Expert loses at 40/50, race-time limits, C0004 technique) | Expert maze search (phase 1.1): constraints from earlier bot work | expert, bench, bots, waves50, racetime, flyers, phase-1.1 | retriever-digest | 2026-12-07 | 39 lines

## Audit
- seed: median 24k, max 25k, n=9 (phase 1.1)
- CLAUDE.md: 1193 bytes
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes
- .claude/skills/pa-planning/SKILL.md: 9605 bytes
- .claude/skills/project-architect/SKILL.md: 15652 bytes
- .claude-state/memory/MEMORY.md: 53 bytes
- HOW_WE_WORK.md: 7801 bytes
- cookbook/INDEX.md: 1305 bytes
- rules/INDEX.md: 2963 bytes
### Carry audit — phase 1.1 (2026-12-08T03:29:07Z → open UTC, 1 sessions, 125 requests)

| file (read) | chars | n |
|---|---|---|
| bot.rs | 75.8k | 27 |
| TODO.md | 35.0k | 7 |
| save.rs | 12.4k | 2 |
| R0-002.md | 10.1k | 1 |
| bench.rs | 8.3k | 1 |
| main.rs | 5.0k | 4 |
| PRE_PA3_STATE.md | 5.0k | 1 |
| path.rs | 4.4k | 2 |
| R0-001.md | 3.5k | 1 |
| README.md | 3.3k | 1 |
| file (write) | chars | n |
|---|---|---|
| README.md | 2.4k | 1 |
| T4.md | 1.9k | 1 |
| run_all.sh | 1.6k | 2 |
| T4.md | 870 | 1 |
| TODO.md | 378 | 1 |
| bot.rs | 165 | 2 |
| result kind | chars | n |
|---|---|---|
| Read | 182.4k | 65 |
| bash other | 66.6k | 49 |
| Grep | 59.6k | 18 |
| tools/plan_edit.py | 47.2k | 10 |
| tools/outline.py | 7.3k | 1 |
| tools/task_log.py | 5.9k | 8 |
| run.sh | 4.0k | 11 |
| Glob | 3.3k | 5 |
| tools/pa_guard.py | 3.1k | 6 |
| Agent | 2.1k | 2 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,802 (n 3, prev —) · retriever-digest 5,702 (n 2, prev —)
- outline credit: 2 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 0 pings over 0 runs, 0 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.0000 + relay $0.0000 + re-arm $0.0000 = $0.0000 vs rewrites replaced $0.0000, cheaper than one rewrite: n/a, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 78, relay 0, re-arm 0, other 0, relay cost $0.0000
- retriever re-asks: 0 of 0 retriever briefs repeat a lookup of the same run
- noise: 5 lines 277 chars — No such file or directory: 4 lines/254, usage: : 1 lines/23
- price: read $0.17/Mtok · 1h write $6.82/Mtok · output $17.05/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 3090 chars, 125 requests

## Agent runs
- T9 | pa-claude | partner | claude-sonnet-5-5 | medium | ctx 77k | $0.510 | saved $2.42 | completed | parent 04a63fac
- T1 | pa-expert | expert | claude-opus-5-5 | low | ctx 38k | $0.435 | saved - | completed | parent 04a63fac
- T2 | pa-expert | expert | claude-opus-5-5 | low | ctx 51k | $0.560 | saved - | completed | parent 04a63fac
- T3 | pa-expert | expert | claude-opus-5-5 | low | ctx 45k | $0.464 | saved - | completed | parent 04a63fac
- T4 | pa-expert | expert | claude-opus-5-5 | low | ctx 42k | $0.376 | saved $0.07 | completed | parent 04a63fac
- T4 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 33k | $0.187 | saved - | completed | parent ad84af3b
- T5 | pa-expert | expert | claude-opus-5-5 | low | ctx 46k | $0.476 | saved - | completed | parent 04a63fac
- T5 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 35k | $0.179 | saved - | completed | parent a478f2d4
- T6 | pa-expert | expert | claude-opus-5-5 | low | ctx 34k | $0.217 | saved - | completed | parent 04a63fac
- T7 | pa-expert | expert | claude-opus-5-5 | low | ctx 36k | $0.245 | saved - | completed | parent 04a63fac
- T8 | pa-expert | expert | claude-opus-5-5 | low | ctx 46k | $0.496 | saved - | completed | parent 04a63fac
- T9 | pa-expert | expert | claude-opus-5-5 | low | ctx 35k | $0.259 | saved - | completed | parent 04a63fac

## Discussions
- (none)

## Deferred
- from T9: close may delete `.run/1.1/` whole. (unconsumed)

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

## Plain-English Recap
Phase 1.1 closed. One bot change kept: Expert scores a tower spot by distinct path cells in range (weighted toward the path end), commit 9a9b68c. Expert wins (Normal) at 20/40/50 waves: seeds 1-6 of 48 went 47/39/16 to 47/45/26; seeds 7-18 of 96 went 90/66/28 to 92/76/32. Decision time stays inside budget (50 waves alone: mean 33.1 ms, max 151.1 ms vs limit 74/352). Mazer matches baseline exactly, now with its own frozen spot search. Rejected: wider candidate search and two-step lookahead. Skipped by plan: T6 cheaper route checks and T7 anti-air change. Added --seed-from bench flag, baseline outputs in docs/bench/. Tests 32 pass. Open: Proficient (45 at 20 waves) too close to Expert (47), phase 1.2; race records; developer playtests.
