# Phase history

Built by `tools/phaseend_index.py history` from the PhaseEnds and rebuilt at each close; never edited by hand. Each phase's PhaseEnd holds the rest.

## Phases

- 1.1 | 2026-12-07 | Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves | Phase 1.1 closed.
- 1.2 | 2026-12-08 | Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert | Phase 1.2 closed.

## This generation's recaps (1, newest first)

### 1.2: Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert (2026-12-08)

Phase 1.2 closed. Proficient's coverage weight went from 0.15 to 0.0 (core/src/bot.rs:431, commit 1d85ee6). Wins at 20/40 waves: seeds 1-6 of 48: 37/8 (was 45/7); seeds 7-18 of 96: 79/29. Ladder holds: 20 waves Amateur 24 < Proficient 37 < Expert 47 (band 32-42 met); 40 waves 5 < 8 < 45 and 3 < 29 < 76. Amateur, Expert and Mazer unchanged. Amateur fallback (T3) skipped. Tests 32 pass. Race records were not part of this phase and remain open for the next phase.

### 1.1: Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves (2026-12-07)

Phase 1.1 closed. One bot change kept: Expert scores a tower spot by distinct path cells in range (weighted toward the path end), commit 9a9b68c. Expert wins (Normal) at 20/40/50 waves: seeds 1-6 of 48 went 47/39/16 to 47/45/26; seeds 7-18 of 96 went 90/66/28 to 92/76/32. Decision time stays inside budget (50 waves alone: mean 33.1 ms, max 151.1 ms vs limit 74/352). Mazer matches baseline exactly, now with its own frozen spot search. Rejected: wider candidate search and two-step lookahead. Skipped by plan: T6 cheaper route checks and T7 anti-air change. Added --seed-from bench flag, baseline outputs in docs/bench/. Tests 32 pass. Open: Proficient (45 at 20 waves) too close to Expert (47), phase 1.2; race records; developer playtests.
