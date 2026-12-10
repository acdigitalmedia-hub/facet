# Phase 1.4 — Playtest round: screenshot New Run, release v0.1.16, developer playtests bots, records, long runs        (implements GENERATION_PLAN.md phase 1.4)
Milestone: The developer has played release v0.1.16, which carries phases 1.1-1.3 and the unplayed work since v0.1.15 (New Run redesign, 50-wave run, endless Last One Standing), and has signed off on each playtest item or filed its fix; the small fixes are committed with the gate green and the larger ones are items in `TODO.md`. Command: `cargo run --release`
Approved: 2026-12-08   Planner: claude-sonnet-5-5/medium   Plan-hash: 29af86aa8992fde451aba330183aecd7865e9622ab102d9b45e92e783a58145d

## Context
- Last phase of Generation 1. Agent side: one screenshot pass over the New Run states R18 left unseen, then a version bump the developer tags and pushes (agents never push; the Deck needs CI's AppImage, local glibc is too new for SteamOS). Developer side: review tasks, one per playtest area, each closing on the developer's word.
- Standing limits (R22, brief): no change to rules, balance, creeps, towers, waves or bot behavior without the developer's say-so. Small fixes land in T7; anything larger becomes a `TODO.md` item. Debug runs (any `FACET3D_*`) never write records; the playtest runs the plain release, so its records are real.
- What v0.1.16 carries beyond v0.1.15 (git log v0.1.15..HEAD, checked by the planner): audit fixes A-01..A-29 (cb2f548..c0f614a), endless Last One Standing acc7a3d (R8), 50-wave run 460076f (R9), bot changes 609ebe1/ecb14e3 (R16), New Run redesign 9698ee2 (R17), Expert maze spot 9a9b68c (R26), Proficient weight 0.0 1d85ee6 (R27), race records 809c4f1/cdf6baa/d9f6ac3. The music loop fix (a4344e3) already shipped in v0.1.15 but was never playtested (TODO.md:359) (R1.4-002).
- Correction to R17's wording (R1.4-001): Last One Standing has no static "Endless" row; the Length row stays, disabled, with the description "Endless: ..." (src/ui.rs:1346,1351); "Endless" also shows in the summary line (ui.rs:1463).
- Bench expectations the developer can feel (R1.4-002, TODO.md:344; wins of 48, Normal, 8 maps x 6 seeds): 20 waves Amateur 24, Proficient 37, Expert 47, Mazer 48; 40 waves 5, 8, 45, 35; 50 waves 2, 1, 26, 6. Proficient at 40 waves is barely above Amateur (R28: noise-level on seeds 1-6). Expert decides in 33 ms mean, 151 ms max at 50 waves (R26).
- Review tasks (T3-T6): the expert writes the task's checklist (at most 8 lines: what to do, what pass looks like) into its summary and returns `review` with it; Claude presents it. The developer's answer, as relayed, goes into the summary's `Findings:` as one line per item: `pass`, `small fix: <what>` or `large: <what>`. T7 reads those summaries; no review task edits code.

## Rationale
- Screenshots before the bump (T1 before T2): a layout defect in an unseen New Run state is cheaper to fix before the release than after a playtest finds it.
- The bump is its own `review: yes` task (T2): everything after it waits on the developer tagging, pushing and seeing CI build the AppImage, Windows zip and SHA256SUMS. A stop is the only way to wait on the developer (grammar: never a wait-for).
- Four review tasks, not one: each is one sitting and one sign-off, so a failure in one area does not hold the others' findings. Ordered by length of play: New Run (minutes), races (20/40 waves), the 50-wave run, endless Last One Standing.
- Fixes are gathered in T7 rather than made inside each review: a review task's stop waits on the developer, and a fix needs the gate and a commit; one fixes task applies the classified findings in one context and files the rest.
- No FACET3D_FOCUS hook by default: `FACET3D_NEWRUN=1 FACET3D_PAD=1` already draws the ring and gold bar on whatever nav focuses first (src/main.rs:709-712, src/nav.rs:98-108, src/ui.rs:1065-1067). The controller walk through every row is T3's playtest. T1 adds the hook only if the first focus is not a choice row.
- No `effort: high`: every done-when is a screenshot, a gate run or the developer's word.

## Interfaces
- `debug_shot` src/main.rs:471-482: reads `FACET3D_SHOT` (path) and `FACET3D_SHOT_AT` (seconds, default 6); `Screenshot::primary_window()` + `save_to_disk`; `AppExit` 2 s later. Update check skipped while shooting (main.rs:609) (R1.4-001).
- `FACET3D_NEWRUN` src/ui.rs:657-660: opens New Run in the first 3 s. `FACET3D_PAGE=newrun` also opens it (main.rs:725, undocumented). `FACET3D_PAD` main.rs:709-712: `pad::force_active()`, controller mode on. `FACET3D_SIZE` / `FACET3D_DECK` main.rs:426-450. `FACET3D_MAP` main.rs:561. `FACET3D_RACE` / `FACET3D_MODE` act only on the `FACET3D_PLAY` start path (main.rs:623-631), never on the New Run page (R1.4-001).
- Focus: an egui widget id, no row index (src/nav.rs:57). Ring drawn only when `n.on` (nav.rs:76-80, 197-208; set at ui.rs:612 from `pad::active()`). First focus when none is set: nearest to the last focus rect, else the first candidate (nav.rs:98-108).
- `fn choice_row(ui, p, r, label, opts, sel, desc, key, enabled, clicked) -> Option<usize>` src/ui.rs:1058; row keys `"diff"`, `"length"`, `"contest"`; gold bar = 4 px `GOLD` strip at ui.rs:1065-1067 when focused. Smallest focus hook, if needed: in `choice_row`, when `FACET3D_FOCUS == key`, `nav::focus(ui.ctx(), resp.id)` once, with a temp-data flag as in src/menus.rs:490-491, 585-589 (R1.4-001).
- Contest row with no rivals: `enabled = !lineup.is_empty()` ui.rs:1425; dimmed ui.rs:1063; arrows hidden ui.rs:1071,1087; skipped by the stepper ui.rs:1060 (R1.4-001).
- Save fields that set New Run state: `Settings.run_rivals: Vec<String>`, `Settings.run_contest: Contest` core/src/save.rs:92-93 (defaults empty and `Showdown`, save.rs:116-117); `enum Contest { Showdown, LastStanding, Race }` core/src/game.rs:484. Seed under `XDG_DATA_HOME=.run/1.4/...` (`~/.local/share/facet/` otherwise), as phase 1.3 T3 did; never the real save (R1.4-001).
- Version: Cargo.toml:3 `version = "0.1.15"`; Cargo.lock:2837 (package `facet`); core/Cargo.toml stays 0.1.0. Shown via `CARGO_PKG_VERSION` (ui.rs:918); updater compares at src/update.rs:71,116, main.rs:298. The 0.1.15 commit 495ad15 touched Cargo.toml and Cargo.lock only. `.github/workflows/release.yml:6-9` triggers on tag `v*`; artifacts `dist/*.AppImage`, `dist/Facet-windows.zip`, `SHA256SUMS` uploaded on tag refs (release.yml:28-73) (R1.4-001).

## Cookbook
- C0005 Updater end-to-end test against a local release JSON (T2: only if the developer reports the updater not offering 0.1.16).
- C0006 Controller buttons swapped: SDL mapping (T3, T7: if the 8BitDo or Deck reports wrong buttons).

## Research
- R0-001 — bots, 50-wave run and endless Last One Standing: what was learned, open playtest items (T4-T6)
- R0-003 — Record and save layout, record keys, settle and record writes, record display (T4)
- R1.4-001 — screenshot and New Run debug hooks, focus and gold bar, Contest and LOS states, version and release files (T1, T2)
- R1.4-002 — playtest checklist for v0.1.16: per-area items, bench expectations, music fix and Deck frame-rate items (T3-T7)

## Developer decides
- Extra checks folded into the review tasks from `TODO.md`: the music loop fix (TODO.md:359, in T3) and the Deck frame rate in busy late waves (TODO.md:325, in T5). Recommended: keep them; each costs a minute inside a session already planned.
- Outcome R5 (the pre-PA3 audit-fix playtest list: corrupt save.json, map save, resume edge cases, chain targeting) has no list on disk (R1.4-002). Recommended: close R5 as covered by this release's play and the core tests; no task of its own.
- A second bump: if T7 lands a fix the player can see, T7 ends with `Version 0.1.17` for the developer to tag when they choose. Recommended: yes (the Deck sees only CI builds).

## Triage
- P1.3-1: drop -- the item's text is "nothing."; there is nothing to schedule

## Tasks

- T1 | done | title: New Run screenshots: capture focus ring, Last One Standing and no-rivals states at both sizes | files: src/ui.rs, README.md | coder: opus55 | verify: cargo build --release | done-when: PNGs from `FACET3D_SHOT` show (a) the focus ring and gold bar on a choice row, (b) Contest = Last One Standing with the Length row disabled and its Endless description, (c) no rivals with the Contest row dimmed, each at desktop size and with `FACET3D_DECK=1`, read by the expert, with no overlap or clipping; any layout defect found is fixed and re-shot
  note: Research R1.4-001. (a) `FACET3D_NEWRUN=1 FACET3D_PAD=1`; if the first focus is not a choice row, add the debug-only `FACET3D_FOCUS=<row key>` hook in `choice_row` (Interfaces) and list it in README's debug vars. (b) seed `run_contest` = LastStanding plus two `run_rivals` in a save under `XDG_DATA_HOME=.run/1.4/t1/...`. (c) the default empty save. A hook or fix is a coder's job (opus55: one small UI edit, build-checked); shots alone the expert takes. PNGs stay in `.run/1.4/t1/` as evidence; the summary names them.

- T2 | done | title: Release v0.1.16: bump the version, gate green, developer tags, pushes and checks CI | deps: T1 | files: Cargo.toml, Cargo.lock, TODO.md | coder: none | verify: cargo build --release && bash tools/run.sh gate -- cargo test --release -p facet-core -- --nocapture | review: yes | done-when: Cargo.toml and Cargo.lock say 0.1.16, the gate is green, the version is committed, and the developer confirms the `v0.1.16` tag is pushed and the release page has the AppImage, the Windows zip and SHA256SUMS
  note: Research R1.4-001. Expert does it (under 10 tool calls). `cargo build` updates Cargo.lock:2837. Commit via `bash tools/commit_task.sh T2 "Version 0.1.16" Cargo.toml Cargo.lock TODO.md`; TODO.md Notes gains one line naming what 0.1.16 carries (Context). The `review` stop gives the developer the two commands (`git tag v0.1.16 && git push && git push origin v0.1.16`) and asks them to confirm CI and that the 0.1.15 build's updater offers 0.1.16.

- T3 | done | title: New Run playtest: controller and mouse on PC and Deck, title music, developer signs off | deps: T2 | coder: none | review: yes | done-when: the developer has answered each item of the checklist and every answer is in the summary's Findings as pass, small fix or large
  note: Research R1.4-002; R17 for the layout. Checklist: focus highlight and gold bar move row to row; up/down skips the dimmed Contest row with no rivals; left/right wraps values; A toggles Rivals and Mutators chips; LT/RT change the map; Start starts, B goes back; mouse clicks every pill and chip; the summary and record lines read right; title music plays and build music loops past its first pass (TODO.md:359). Devices: PC with the 8BitDo Ultimate 2, Deck.

- T4 | done | title: Bot races playtest: race each skill at 20 and 40 waves, check the records line | deps: T3 | coder: none | review: yes | done-when: the developer has answered each item of the checklist and every answer is in the summary's Findings as pass, small fix or large
  note: Research R0-001, R0-003, R1.4-002. Checklist: a Race against Amateur, Proficient and Expert at 20 waves and at 40; does each feel like its name (bench wins of 48 at 20/40: 24/5, 37/8, 47/45); is Expert a real challenge; is Proficient at 40 waves distinguishable from Amateur (R28); any stutter or hitch when Expert decides (bench max 151 ms at 50 waves); build pace fair; after a settled race the New Run record line shows `vs <Skill> W of R` and the results screen `Beat <skills>` on a win.

- T5 | done | title: 50-wave playtest: mixed late waves, two bosses, hard maps and Deck frame rate | deps: T4 | coder: none | review: yes | done-when: the developer has answered each item of the checklist and every answer is in the summary's Findings as pass, small fix or large
  note: Research R0-001, R1.4-002. Checklist: a 50-wave run; wave 41's mixed wave and its forecast read correctly; the boss at wave 45 (Mushroom King) and at 50 (Leviathan); trophy and endless after 50; Crossroads and Frozen Crossing difficulty (bench Expert 0 of 6 there before phase 1.1, R10); frame rate on the Deck in busy late waves (TODO.md:325). The forecast checks only the lead kind's invisibility (R12): note it if a mixed invisible wave misleads.

- T6 | done | title: Endless Last One Standing playtest: both endings, resume, other contests unchanged | deps: T5 | coder: none | review: yes | done-when: the developer has answered each item of the checklist and every answer is in the summary's Findings as pass, small fix or large
  note: Research R0-001, R1.4-002; R8. Checklist: a Last One Standing run with rivals runs endless; outlasting every rival ends as a win, losing all lives first ends as a loss (tie-break: time held, then damage); quit and resume mid-run continues; its record has its own ` · Last One Standing` key and the per-rival counts move; Showdown and Race still end at the chosen length.

- T7 | done | title: Playtest fixes: land the small findings from T3-T6, file the large ones in TODO.md | deps: T6 | reads: tasks/T3.md, tasks/T4.md, tasks/T5.md, tasks/T6.md | coder: opus55 | verify: cargo build --release && bash tools/run.sh gate -- cargo test --release -p facet-core -- --nocapture | done-when: every `small fix` finding is committed with the gate green, every `large` finding is an item in `TODO.md`, the playtest items that passed are ticked in `TODO.md` (325 and 359 included when they passed), and if a player-visible fix landed the version is 0.1.17 and committed
  note: Research R1.4-002; task summaries T3-T6. A fix that would touch rules, balance, creeps, towers, waves or bot behavior is filed, not made (R22). Coder opus55: each fix is a small, build-checked edit from a finding. With no findings, the task only ticks TODO.md. The 0.1.17 bump follows T2's pattern; tagging stays the developer's choice.

- T8 | done | title: Phase cleanup: move what the repo still needs out of .run/1.4/ | deps: T7 | coder: none | done-when: what the project still needs from .run/1.4/ is in its proper place in the repo
  note: T1's PNGs and seed saves are evidence named in T1's summary; they are expected to stay as scratch.

## Risks
- The first nav focus on New Run is the map row or Start, not a choice row: no gold bar in (a). Detection: T1's shot; remedy: the FACET3D_FOCUS hook (Interfaces).
- CI fails on the tag (runner image change, a new dependency). Detection: T2's stop; a fix is a T2 deviation, and the developer re-tags.
- Expert's decision runs on the frame thread and hitches (151 ms max on the bench at 50 waves). No report covers where the bot search runs. Detection: T4 and T5 on the Deck; a fix moves the search off the frame, which is bot plumbing, not behavior, and may be large: filed, not forced into T7.
- A playtest finding calls for a balance or bot change. It is filed (R22); the developer decides it in the next generation.

## Changes
- 2026-12-08 router: T1 next -> done
- 2026-12-08 router: T2 next -> done
- 2026-12-09 router: T3 next -> done
- 2026-12-09 router: T4 next -> done
- 2026-12-09 router: T5 next -> done
- 2026-12-09 router: T6 next -> done
- 2026-12-09 router: T7 next -> done
- 2026-12-09 router: T8 next -> done
