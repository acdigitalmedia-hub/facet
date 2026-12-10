# PhaseEnd — Phase 1.4: Playtest round: screenshot New Run, release v0.1.16, developer playtests bots, records, long runs (implements Gen 1.4)
Approved: 2026-12-08 | Closed: 2026-12-09 | Planner: claude-sonnet-5-5/medium | Tasks: 8 done, 0 superseded

## Milestone
Milestone: The developer has played release v0.1.16, which carries phases 1.1-1.3 and the unplayed work since v0.1.15 (New Run redesign, 50-wave run, endless Last One Standing), and has signed off on each playtest item or filed its fix; the small fixes are committed with the gate green and the larger ones are items in `TODO.md`. Command: `cargo run --release`
Confirmed by the developer at the close.

## Tasks
- T1 — New Run screenshots: focus ring, Last One Standing, no rivals, both sizes | Done: all three New Run states shot at desktop (2000x1150) and FACET3D_DECK=1 (1280x800), read by the expert; no overlap or clipping; no layout fix needed. Summary: Took screenshots of the New Run page in the states nobody had seen yet: controller focus on a row, Last One Standing picked, and no rivals. Both window sizes look right. Focus never starts on a choice row, so a small debug switch was added to put it there for the shot. | commit: - | tasks/T1.md | logs/T1.md
- T2 — Release v0.1.16 | Done: Cargo.toml and Cargo.lock say 0.1.16; gate green (36/36); version committed. Tag and push are the developer's. Summary: The game's version is bumped to 0.1.16 and the core test gate passes. The developer now tags and pushes so CI builds the AppImage, Windows zip and checksums. | commit: - | tasks/T2.md | logs/T2.md
- T3 — New Run playtest: controller and mouse on PC and Deck, title music, developer signs off | Done: checklist written for the developer's New Run playtest (PC with 8BitDo Ultimate 2, and Deck); answers pending. Summary: The New Run page and the music fixes from v0.1.16 need a hands-on check on both devices. This task gives the developer an eight-item checklist. Each answer is recorded below as pass, small fix or large, and T7 acts on the fixes. | commit: - | tasks/T3.md | logs/T3.md
- T4 — Bot races playtest: race each skill at 20 and 40 waves, check the records line | Done: checklist written for the developer's bot-race playtest (Amateur, Proficient, Expert at 20 and 40 waves); answers pending. Summary: The bot changes and race records from this generation need a hands-on check. This task gives the developer an eight-item checklist covering how each rival skill feels, Expert's challenge and smoothness, and the record lines. Each answer is recorded below as pass, small fix or large, and T7 acts on the fixes. | commit: - | tasks/T4.md | logs/T4.md
- T5 — 50-wave playtest: mixed late waves, two bosses, hard maps and Deck frame rate | Done: checklist written for the developer's 50-wave playtest (late mixed waves, bosses at 45 and 50, hard maps, Deck frame rate); answers pending. Summary: The 50-wave length added this generation has never been played by hand. This task gives the developer a seven-item checklist: a full 50-wave run, the mixed wave 41 and its forecast, both bosses, what happens after wave 50, the two hardest maps, and frame rate on the Deck. Each answer is recorded below as pass, small fix or large, and T7 acts on the fixes. | commit: - | tasks/T5.md | logs/T5.md
- T6 — Endless Last One Standing playtest: both endings, resume, other contests unchanged | Done: checklist written for the developer's Last One Standing playtest (endless run, win and loss endings, resume, records, other contests unchanged); answers pending. Summary: Last One Standing became endless this generation: a run with rivals goes on until lives run out, and winning means outlasting every rival. This task gives the developer a six-item checklist covering the endless run, both ways it can end, quitting and resuming, its separate records, and a check that Showdown and Race still stop at the chosen length. Each answer goes below as pass, small fix or large; T7 acts on the fixes. | commit: - | tasks/T6.md | logs/T6.md
- T7 — Playtest fixes: land the small findings from T3-T6, file the large ones in TODO.md | Done: playtest results recorded; TODO.md ticks the Deck frame-rate and music-loop playtests; deferred bot-race playtest filed. Summary: Every checklist item the developer played in the New Run, 50-wave and Last One Standing reviews passed, so there was nothing to fix and no version bump. The bot-race playtest was put off by the developer and is now an open TODO item. | commit: - | tasks/T7.md | logs/T7.md
- T8 — Phase cleanup: move what the repo still needs out of .run/1.4/ | Done: .run/1.4/ checked against every tracked cite; it holds nothing the repo needs, so nothing moved. Summary: The phase's scratch folder holds only T1's screenshots and seed saves, which the plan keeps as scratch evidence, plus raw build and gate logs that a fresh gate run rebuilds. No tool, doc or script depends on anything in it, so the phase close can delete it. | commit: ade5a8a | tasks/T8.md | logs/T8.md

## Decisions that still bind
-

## Rules proposed
- (none)

## Cookbook entries added
- (none)

## Research
R1.4-001 | Phase 1.4 planning: screenshot pass over unseen New Run states, then bump to 0.1.16 | FACET3D screenshot, New Run states, and 0.1.16 release facts | facet, screenshot, new-run, nav, version, release | retriever-code | 2026-12-08 | 44 lines
R1.4-002 | Build the developer playtest checklist for Gem TD Phase 1.4 (v0.1.16, everything since v0.1.15): open playtest items (R0-001, R0-003), pre-PA3 audit-fix list (R5), TODO 325/359 music and frame rate, expected bot numbers. Read-only. | v0.1.16 playtest checklist: sources and what is open | playtest, v0.1.16, new-run, races, 50-wave, endless, race-records, audit-fixes, music, deck, bench | retriever-digest | 2026-12-08 | 50 lines

## Audit
- seed: median 25k, max 25k, n=8 (phase 1.4)
- previous phase 1.3: median 25k, growth -1.0%
- CLAUDE.md: 1193 bytes (unchanged)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 9605 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 15652 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 7801 bytes
- cookbook/INDEX.md: 1305 bytes
- rules/INDEX.md: 2963 bytes
### Carry audit — phase 1.4 (2026-12-08T12:25:42Z → open UTC, 1 sessions, 100 requests)

| file (read) | chars | n |
|---|---|---|
| bot.rs | 74.6k | 27 |
| TODO.md | 42.5k | 9 |
| save.rs | 39.7k | 8 |
| ui.rs | 22.7k | 11 |
| main.rs | 20.1k | 13 |
| PHASE_PLAN.md | 18.4k | 1 |
| race.rs | 17.6k | 9 |
| bench.rs | 11.9k | 3 |
| menus.rs | 10.3k | 6 |
| R0-002.md | 10.1k | 1 |
| file (write) | chars | n |
|---|---|---|
| ui.rs | 601 | 1 |
| README.md | 193 | 1 |
| result kind | chars | n |
|---|---|---|
| Read | 352.4k | 146 |
| Grep | 206.0k | 62 |
| bash other | 58.0k | 33 |
| tools/plan_edit.py | 43.9k | 10 |
| Glob | 11.6k | 12 |
| other | 7.5k | 70 |
| tools/outline.py | 7.3k | 1 |
| run.sh | 4.1k | 5 |
| tools/task_log.py | 3.5k | 8 |
| Agent | 1.1k | 1 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,802 (n 7, prev 5,802) · retriever-digest 5,794 (n 5, prev 5,794)
- outline credit: 0 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 8 pings over 2 runs, 1 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.0895 + relay $0.0000 + re-arm $0.0000 = $0.0895 vs rewrites replaced $0.2539, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 66, relay 0, re-arm 0, other 4, relay cost $0.0000
- retriever re-asks: 0 of 0 retriever briefs repeat a lookup of the same run
- noise: 5 lines 490 chars — usage: : 2 lines/319, No such file or directory: 3 lines/171
- price: read $0.13/Mtok · 1h write $5.28/Mtok · output $13.20/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 6966 chars, 100 requests (prev 101935 chars, 62 requests, growth -93.2%)
- flag: 2 whole-plan reads by pa-expert, pa-planner

## Agent runs
- T3 | pa-claude | partner | claude-sonnet-5-5 | medium | ctx 110k | $1.246 | saved $10.17 | completed | parent 04a63fac
- T1 | pa-expert | expert | claude-opus-5-5 | low | ctx 57k | $0.602 | saved - | completed | parent 04a63fac
- T1 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 30k | $0.111 | saved - | completed | parent aa340d10
- T2 | pa-expert | expert | claude-opus-5-5 | low | ctx 35k | $0.270 | saved - | completed | parent 04a63fac
- T3 | pa-expert | expert | claude-opus-5-5 | low | ctx 34k | $0.223 | saved - | completed | parent 04a63fac
- T8 | pa-claude | partner | claude-sonnet-5-5 | medium | ctx 81k | $0.567 | saved - | completed | parent 04a63fac
- T4 | pa-expert | expert | claude-opus-5-5 | low | ctx 35k | $0.343 | saved - | completed | parent 04a63fac
- T5 | pa-expert | expert | claude-opus-5-5 | low | ctx 35k | $0.246 | saved - | completed | parent 04a63fac
- T6 | pa-expert | expert | claude-opus-5-5 | low | ctx 36k | $0.252 | saved - | completed | parent 04a63fac
- T7 | pa-expert | expert | claude-opus-5-5 | low | ctx 41k | $0.323 | saved - | completed | parent 04a63fac
- T8 | pa-expert | expert | claude-opus-5-5 | low | ctx 34k | $0.233 | saved - | completed | parent 04a63fac

## Discussions
- (none)

## Deferred
- from T8: nothing. (unconsumed)

## Changes
- 2026-12-08 router: T1 next -> done
- 2026-12-08 router: T2 next -> done
- 2026-12-09 router: T3 next -> done
- 2026-12-09 router: T4 next -> done
- 2026-12-09 router: T5 next -> done
- 2026-12-09 router: T6 next -> done
- 2026-12-09 router: T7 next -> done
- 2026-12-09 router: T8 next -> done

## Plain-English Recap
Phase 1.4 closed. T1 screenshots of New Run states (focus ring, Last One Standing, no rivals) at desktop and Deck size showed no layout problems; added debug-only FACET3D_FOCUS switch (68afce3). T2 committed Version 0.1.16, gate green 36/36; not tagged or pushed (developer skipped for now, so the Deck cannot test it). Playtests by the developer: T3 New Run page and music, all 8 items pass; T5 50-wave run, all 7 pass; T6 endless Last One Standing, all 6 pass; T4 bot races not played, developer will report problems later. T7: no fixes needed, no code change; TODO.md ticked Deck frame rate and music loop, added open item for the bot-race playtest. T8: nothing in .run/1.4 needed by the repo. Open: bot-race playtest; tag and push v0.1.16.
