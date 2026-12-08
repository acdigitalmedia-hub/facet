# PhaseEnd — Phase 1.2: Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert (implements Gen 1.2)
Approved: 2026-12-07 | Closed: 2026-12-08 | Planner: claude-opus-5-5/high | Tasks: 5 done, 0 superseded

## Milestone
Milestone: At Normal, 8 maps x 6 seeds, the bench shows Proficient at 20 waves at least 8 wins of 48 above Amateur and at least 5 below Expert (with today's Amateur 24 and Expert 47: 32-42), and Amateur < Proficient < Expert at 40 waves, the order also holding on seeds 7-18; Expert's and Mazer's win tables and losses by wave are identical to phase 1.1's; every kept change is committed with its before/after numbers in `docs/bench/README.md`; `cargo test --release -p facet-core -- --nocapture` green. Command: `cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6`
Confirmed by the developer at the close.

## Tasks
- T1 — Ladder before-numbers: capture Amateur and Proficient on the 12-seed confirmation set | Done: docs/bench/gen1-phase1.2-before/ holds commit.txt, run.sh, conf12-len20.txt, conf12-len40.txt; README section added. Summary: Measured Amateur and Proficient on the 12 confirmation seeds at 20 and 40 waves, before any phase 1.2 change. At 20 waves Amateur wins 52 of 96 and Proficient 81 of 96; at 40 waves Amateur 3 and Proficient 33. Rules and data were confirmed unchanged since the last bot commit. | commit: - | tasks/T1.md | logs/T1.md
- T2 — Proficient coverage weight | Done: weight set to 0.0, ladder confirmed on seeds 7-18, gate green. | commit: - | tasks/T2.md | logs/T2.md
- T3 — Amateur fallback (skipped) | Done: skip condition met after T2; Amateur notice rates unchanged (recipe 0.7, combine 0.8). Summary: The ladder already holds after Proficient's change, so Amateur was not touched. Proficient beats Amateur at 40 waves on both seed sets and leads it by 13 games at 20 waves, past the 8 required. | commit: - | tasks/T3.md | logs/T3.md
- T4 — Ladder confirmation: clean rebuild, rerun all four skills on both seed sets, record | Done: docs/bench/gen1-phase1.2/ holds clean-build ladder outputs; every R23 target met; Amateur/Expert/Mazer unchanged. Summary: Rebuilt from clean at the phase's last commit and reran all four bots on both seed sets. Only Proficient changed: it now wins 37 of 48 short games, between Amateur (24) and Expert (47) by the required margins, and stays between them at 40 waves on both seed sets. The numbers are recorded in the bench README and TODO notes. | commit: a73e00c | tasks/T4.md | logs/T4.md
- T5 — Phase cleanup: move what the repo still needs out of .run/1.2/ | Done: Nothing in .run/1.2/ is needed by the repo; phase 1.1 leftovers t3/ and t4/c1/ deleted. Summary: The scratch folder was checked against the project's records. The two leftovers from phase 1.1 (a bench compare script and a lever results table) were already fully recorded in that phase's task summaries and the bench README, so they were deleted. The remaining files are this phase's run logs, whose numbers are already in docs/bench; the close deletes them. | commit: - | tasks/T5.md | logs/T5.md

## Decisions that still bind
-

## Rules proposed
- (none)

## Cookbook entries added
- (none)

## Research
R1.2-001 | map Proficient/Amateur code paths in core/src/bot.rs for a Proficient tune-down at 20 waves, without moving Expert or Mazer | Code paths for Proficient and Amateur bots (core/src/bot.rs) | bot, proficient, amateur, expert, mazer, balance, bench | retriever-code | 2026-12-07 | 79 lines
R1.2-002 | Phase plan to bring Proficient at 20 waves from 45 to 32-42 of 48 (Amateur 24, Expert 47), keeping Proficient below Expert at 40 (Expert 39 per all6-len40; brief says 45) and above Amateur (5), editing only Proficient/Amateur code in core/src/bot.rs. Read-only. | Proficient and Amateur tuning: levers, bench numbers, loss patterns, noise | bots, proficient, amateur, bench, placement, coverage, noise, phase-plan | retriever-digest | 2026-12-07 | 55 lines

## Audit
- seed: median 25k, max 25k, n=5 (phase 1.2)
- previous phase 1.1: median 24k, growth 1.1%
- CLAUDE.md: 1193 bytes (unchanged)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 9605 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 15652 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 7801 bytes
- cookbook/INDEX.md: 1305 bytes
- rules/INDEX.md: 2963 bytes
### Carry audit — phase 1.2 (2026-12-08T04:17:12Z → open UTC, 1 sessions, 79 requests)

| file (read) | chars | n |
|---|---|---|
| bot.rs | 73.4k | 27 |
| TODO.md | 34.6k | 6 |
| PHASE_PLAN.md | 18.4k | 1 |
| save.rs | 12.4k | 2 |
| bench.rs | 11.9k | 3 |
| R0-002.md | 10.1k | 1 |
| R0-002.md | 10.1k | 1 |
| R1.1-004.md | 7.3k | 1 |
| main.rs | 5.0k | 4 |
| PRE_PA3_STATE.md | 5.0k | 1 |
| file (write) | chars | n |
|---|---|---|
| bot.rs | 102 | 1 |
| result kind | chars | n |
|---|---|---|
| Read | 228.9k | 72 |
| Grep | 102.2k | 32 |
| bash other | 48.3k | 26 |
| tools/plan_edit.py | 20.8k | 5 |
| run.sh | 8.5k | 13 |
| tools/outline.py | 7.3k | 1 |
| Glob | 3.3k | 5 |
| Agent | 2.1k | 2 |
| other | 1.8k | 27 |
| tools/task_log.py | 937 | 7 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,848 (n 4, prev 5,848) · retriever-digest 5,702 (n 4, prev 5,702)
- outline credit: 0 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 7 pings over 1 runs, 1 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.0713 + relay $0.0000 + re-arm $0.0000 = $0.0713 vs rewrites replaced $0.3502, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 47, relay 0, re-arm 0, other 0, relay cost $0.0000
- retriever re-asks: 0 of 1 retriever briefs repeat a lookup of the same run
- noise: 3 lines 407 chars — usage: : 1 lines/281, No such file or directory: 2 lines/126
- price: read $0.16/Mtok · 1h write $6.40/Mtok · output $16.01/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 5390 chars, 79 requests (prev 3748 chars, 125 requests, growth 43.8%)
- flag: carry per request grew 44% vs 1.1
- flag: 1 whole-plan reads by pa-planner

## Agent runs
- T5 | pa-claude | partner | claude-sonnet-5-5 | medium | ctx 88k | $0.746 | saved $5.31 | completed | parent 04a63fac
- T1 | pa-expert | expert | claude-opus-5-5 | low | ctx 38k | $0.325 | saved - | completed | parent 04a63fac
- T2 | pa-expert | expert | claude-opus-5-5 | low | ctx 46k | $0.578 | saved - | completed | parent 04a63fac
- T2 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 11k | $0.002 | saved - | completed | parent abc67102
- T2 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 27k | $0.111 | saved - | completed | parent abc67102
- T3 | pa-expert | expert | claude-opus-5-5 | low | ctx 35k | $0.237 | saved - | completed | parent 04a63fac
- T4 | pa-expert | expert | claude-opus-5-5 | low | ctx 49k | $0.493 | saved - | completed | parent 04a63fac
- T5 | pa-expert | expert | claude-opus-5-5 | low | ctx 37k | $0.298 | saved - | completed | parent 04a63fac

## Discussions
- (none)

## Deferred
- from T5: nothing (unconsumed)

## Changes
- 2026-12-07 router: T1 next -> done
- 2026-12-07 router: T2 next -> done
- 2026-12-07 router: T3 next -> done
- 2026-12-07 router: T4 next -> done
- 2026-12-07 router: T5 next -> done

## Plain-English Recap
Phase 1.2 closed. Proficient's coverage weight went from 0.15 to 0.0 (core/src/bot.rs:431, commit 1d85ee6). Wins at 20/40 waves: seeds 1-6 of 48: 37/8 (was 45/7); seeds 7-18 of 96: 79/29. Ladder holds: 20 waves Amateur 24 < Proficient 37 < Expert 47 (band 32-42 met); 40 waves 5 < 8 < 45 and 3 < 29 < 76. Amateur, Expert and Mazer unchanged. Amateur fallback (T3) skipped. Tests 32 pass. Race records were not part of this phase and remain open for the next phase.
