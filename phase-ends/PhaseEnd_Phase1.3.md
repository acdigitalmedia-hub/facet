# PhaseEnd — Phase 1.3: Race records: count wins and races against each rival skill, shown on New Run (implements Gen 1.3)
Approved: 2026-12-08 | Closed: 2026-12-08 | Planner: claude-sonnet-5-5/medium | Tasks: 4 done, 0 superseded

## Milestone
Milestone: A won Race and a won Last One Standing run against a lineup with Amateur and Expert each add one win against both skills to that setup's record (core tests drive the settle decision and the record write), the New Run page shows those per-rival counts on its record line at desktop and Steam Deck size (screenshots from a scratch save), a save.json in v0.1.15's shape loads with its records intact, and `cargo test --release -p facet-core -- --nocapture` is green with a new store/load round-trip test. Command: `cargo test --release -p facet-core -- --nocapture`
Confirmed by the developer at the close.

## Tasks
- T1 — Rival record data: add per-skill race and win counts to Record, round-trip tested | Done: `Record.rivals: BTreeMap<String, RivalCount{races,wins}>` (`#[serde(default)]`); `Save::record_rivals(key, &[Skill], won)` counts each distinct skill once, stores once. Summary: Records can now hold how many contests the player has played against each bot skill and how many of those they won. Saves from earlier versions still load with every record kept and empty counts. Nothing writes the counts yet; the next task wires the client to call the new function. | commit: - | tasks/T1.md | logs/T1.md
- T2 — Settle wiring: credit every rival once per settled contest | Done: every settled contest with rivals (Showdown, Race, LOS) calls record_rivals once outside debug; resumed settled runs don't recount. Summary: When a contest with rivals finishes, the game now adds one race against each rival's skill, plus one win if the player came first, including Last One Standing. Resuming a run that had already finished does not count it twice. Trophies are unchanged. | commit: cdf6baa | tasks/T2.md | logs/T2.md
- T3 — Records display: per-rival wins on New Run and results | Done: New Run shows `vs <Skill> W of R · ...` for picked lineup skills with counts; results show `Beat <skills>` after a settled win. Summary: The New Run page now shows how often you have beaten each rival type in the chosen lineup on that setup, under the existing record line, and the results screen names the rivals you just beat. README and TODO were updated. | commit: d9f6ac3 | tasks/T3.md | logs/T3.md
- T4 — Phase cleanup: move what the repo still needs out of .run/1.3/ | Done: .run/1.3/ checked; nothing in it is needed by the repo, so nothing moved. Summary: The phase scratch folder holds only gate and build logs, T3's screenshots and the small script that set up save data for them. None of it is needed by code, tools or docs. The screenshots are evidence already described in T3's log, so they stay as scratch and are deleted when the phase closes. | commit: - | tasks/T4.md | logs/T4.md

## Decisions that still bind
-

## Rules proposed
- (none)

## Cookbook entries added
- (none)

## Research
R1.3-001 | per-opponent race records (Gem TD) for a phase plan's `## Interfaces` | Race record keys, lineup, settle, and LOS ending at HEAD | race, save, record, trophy, interfaces | retriever-code | 2026-12-08 | 48 lines
R1.3-002 | Gem TD save.json: load/store, lenient parse, path resolution, test redirection, debug gate, fixtures, Skill serde, v0.1.15 Record diff (for phase plan Interfaces and test design) | save.json load/store, record parsing, test isolation, and v0.1.15 Record diff | save, save-json, record, serde, lenient-parse, test-isolation, facet3d-debug, skill, v0.1.15 | retriever-code | 2026-12-08 | 41 lines

## Audit
- seed: median 25k, max 25k, n=4 (phase 1.3)
- previous phase 1.2: median 25k, growth 0.2%
- CLAUDE.md: 1193 bytes (unchanged)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 9605 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 15652 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 7801 bytes
- cookbook/INDEX.md: 1305 bytes
- rules/INDEX.md: 2963 bytes
### Carry audit — phase 1.3 (2026-12-08T12:02:49Z → open UTC, 1 sessions, 62 requests)

| file (read) | chars | n |
|---|---|---|
| bot.rs | 74.6k | 27 |
| save.rs | 47.1k | 11 |
| TODO.md | 34.6k | 6 |
| race.rs | 26.0k | 12 |
| main.rs | 25.2k | 11 |
| ui.rs | 18.5k | 10 |
| PHASE_PLAN.md | 18.4k | 1 |
| menus.rs | 14.5k | 3 |
| bench.rs | 11.9k | 3 |
| R0-002.md | 10.1k | 1 |
| file (write) | chars | n |
|---|---|---|
| race.rs | 3.1k | 2 |
| main.rs | 1.5k | 3 |
| menus.rs | 881 | 1 |
| ui.rs | 858 | 1 |
| result kind | chars | n |
|---|---|---|
| Read | 344.7k | 126 |
| Grep | 146.3k | 42 |
| bash other | 73.8k | 30 |
| tools/plan_edit.py | 30.3k | 4 |
| Glob | 11.2k | 9 |
| tools/outline.py | 7.3k | 1 |
| tools/task_log.py | 2.2k | 3 |
| Agent | 2.1k | 2 |
| run.sh | 1.7k | 5 |
| other | 1.1k | 16 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,766 (n 6, prev 5,766) · retriever-digest 5,702 (n 4, prev 5,702)
- outline credit: 0 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 0 pings over 0 runs, 0 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.0000 + relay $0.0000 + re-arm $0.0000 = $0.0000 vs rewrites replaced $0.0000, cheaper than one rewrite: n/a, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 33, relay 0, re-arm 0, other 0, relay cost $0.0000
- retriever re-asks: 0 of 0 retriever briefs repeat a lookup of the same run
- noise: 2 lines 336 chars — usage: : 1 lines/281, No such file or directory: 1 lines/55
- price: read $0.15/Mtok · 1h write $5.81/Mtok · output $14.52/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 10053 chars, 62 requests (prev 39390 chars, 79 requests, growth -74.5%)
- flag: 1 whole-plan reads by pa-planner

## Agent runs
- T4 | pa-claude | partner | claude-sonnet-5-5 | medium | ctx 95k | $0.891 | saved $8.26 | completed | parent 04a63fac
- T1 | pa-expert | expert | claude-opus-5-5 | low | ctx 43k | $0.486 | saved - | completed | parent 04a63fac
- T2 | pa-expert | expert | claude-opus-5-5 | low | ctx 51k | $0.504 | saved - | completed | parent 04a63fac
- T2 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 36k | $0.159 | saved - | completed | parent ae0b7530
- T3 | pa-expert | expert | claude-opus-5-5 | low | ctx 44k | $0.378 | saved $0.14 | completed | parent 04a63fac
- T3 | pa-coder | coder | claude-sonnet-5-5 | medium | ctx 57k | $0.283 | saved - | completed | parent a2d1c26d
- T4 | pa-expert | expert | claude-opus-5-5 | low | ctx 34k | $0.238 | saved - | completed | parent 04a63fac

## Discussions
- (none)

## Deferred
- from T4: nothing. (unconsumed)

## Changes
- 2026-12-08 router: T1 next -> done
- 2026-12-08 router: T2 next -> done
- 2026-12-08 router: T3 next -> done
- 2026-12-08 router: T4 next -> done

## Plain-English Recap
Phase 1.3 closed. Per-opponent race records built: Record gains a rivals map (per skill: races, wins), Save::record_rivals counts each distinct skill once per settled contest (win credits all; loss adds races only), commits 809c4f1 and cdf6baa. race::settle in core decides settled and won; src/main.rs calls it once per finished run (Showdown, Race, Last One Standing) outside debug; resume sets race_checked so a finished run is not counted twice; no save-format flag added. v0.1.15 saves load with empty counts. New Run page shows "vs Amateur 2 of 3 · Expert 1 of 4" for lineup skills with counts; results screen shows "Beat ..." after a win (d9f6ac3). Tests 36 pass, no new warnings. Screenshots seen for New Run page (Race and LOS, desktop and Deck); results line checked in code only. Not yet playtested by the developer.
