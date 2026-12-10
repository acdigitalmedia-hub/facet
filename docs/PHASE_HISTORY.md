# Phase history

Built by `tools/phaseend_index.py history` from the PhaseEnds and rebuilt at each close; never edited by hand. Each phase's PhaseEnd holds the rest.

## Phases

- 1.1 | 2026-12-07 | Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves | Phase 1.1 closed.
- 1.2 | 2026-12-08 | Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert | Phase 1.2 closed.
- 1.3 | 2026-12-08 | Race records: count wins and races against each rival skill, shown on New Run | Phase 1.3 closed.
- 1.4 | 2026-12-09 | Playtest round: screenshot New Run, release v0.1.16, developer playtests bots, records, long runs | Phase 1.4 closed.

## This generation's recaps (1, newest first)

### 1.4: Playtest round: screenshot New Run, release v0.1.16, developer playtests bots, records, long runs (2026-12-09)

Phase 1.4 closed. T1 screenshots of New Run states (focus ring, Last One Standing, no rivals) at desktop and Deck size showed no layout problems; added debug-only FACET3D_FOCUS switch (68afce3). T2 committed Version 0.1.16, gate green 36/36; not tagged or pushed (developer skipped for now, so the Deck cannot test it). Playtests by the developer: T3 New Run page and music, all 8 items pass; T5 50-wave run, all 7 pass; T6 endless Last One Standing, all 6 pass; T4 bot races not played, developer will report problems later. T7: no fixes needed, no code change; TODO.md ticked Deck frame rate and music loop, added open item for the bot-race playtest. T8: nothing in .run/1.4 needed by the repo. Open: bot-race playtest; tag and push v0.1.16.

### 1.3: Race records: count wins and races against each rival skill, shown on New Run (2026-12-08)

Phase 1.3 closed. Per-opponent race records built: Record gains a rivals map (per skill: races, wins), Save::record_rivals counts each distinct skill once per settled contest (win credits all; loss adds races only), commits 809c4f1 and cdf6baa. race::settle in core decides settled and won; src/main.rs calls it once per finished run (Showdown, Race, Last One Standing) outside debug; resume sets race_checked so a finished run is not counted twice; no save-format flag added. v0.1.15 saves load with empty counts. New Run page shows "vs Amateur 2 of 3 · Expert 1 of 4" for lineup skills with counts; results screen shows "Beat ..." after a win (d9f6ac3). Tests 36 pass, no new warnings. Screenshots seen for New Run page (Race and LOS, desktop and Deck); results line checked in code only. Not yet playtested by the developer.

### 1.2: Bot ladder: lower Proficient's 20-wave strength so it sits clearly between Amateur and Expert (2026-12-08)

Phase 1.2 closed. Proficient's coverage weight went from 0.15 to 0.0 (core/src/bot.rs:431, commit 1d85ee6). Wins at 20/40 waves: seeds 1-6 of 48: 37/8 (was 45/7); seeds 7-18 of 96: 79/29. Ladder holds: 20 waves Amateur 24 < Proficient 37 < Expert 47 (band 32-42 met); 40 waves 5 < 8 < 45 and 3 < 29 < 76. Amateur, Expert and Mazer unchanged. Amateur fallback (T3) skipped. Tests 32 pass. Race records were not part of this phase and remain open for the next phase.

### 1.1: Expert search: deepen Expert's maze search, benched against a captured baseline at 20/40/50 waves (2026-12-07)

Phase 1.1 closed. One bot change kept: Expert scores a tower spot by distinct path cells in range (weighted toward the path end), commit 9a9b68c. Expert wins (Normal) at 20/40/50 waves: seeds 1-6 of 48 went 47/39/16 to 47/45/26; seeds 7-18 of 96 went 90/66/28 to 92/76/32. Decision time stays inside budget (50 waves alone: mean 33.1 ms, max 151.1 ms vs limit 74/352). Mazer matches baseline exactly, now with its own frozen spot search. Rejected: wider candidate search and two-step lookahead. Skipped by plan: T6 cheaper route checks and T7 anti-air change. Added --seed-from bench flag, baseline outputs in docs/bench/. Tests 32 pass. Open: Proficient (45 at 20 waves) too close to Expert (47), phase 1.2; race records; developer playtests.
