# How we work — Gem TD

<!-- The card: standing facts for every agent. Never appended to; the cap is
     card.max_chars in .claude/pa.json (default 10000) on the project's own lines (PA3's lines don't count).
     Each role prints its slice with `tools/card.py slice <role>`.
     Written at install (interview) and edited in the same task as whatever changed it (H7). -->

## Project <!-- roles: claude expert coder planner review auditor curator -->
Gem TD — Facet: an original single-player gem maze tower defense (Rust; Bevy 0.20 3D client in `src/`, rules crate
`core/`), shipped as a Linux AppImage and a Windows zip. Roadmap and open items: `TODO.md`. Constitution `PROJECT_CONTEXT.md`; roadmap `GENERATION_PLAN.md`;
rules `rules/INDEX.md`; techniques `cookbook/INDEX.md`; ops detail `docs/ops/INDEX.md`.

## Developer <!-- roles: claude planner review auditor curator -->
Who: Austin Cox. Experience: advanced. Domain: Gem TD.
Preferences: recommendations, not questions. Plain-English recaps at phase end. A notification
whenever anything waits on them. Autonomy: full inside an approved plan; stop only at the two gates. Notification channel: toast.
The developer pushes; agents never do. They ratify rules at the next plan approval.
- Wants an original game evoking WC3/SC2 Gem TD (own name and art). Values maze and RNG decision depth most.
- Playtests every release (PC, Steam Deck, 8BitDo Ultimate 2); ask for playtest feedback before big balance changes.
- Plays maze-first and simply (keeps the biggest-damage gem, forges ready recipes, buys upgrades at once): design
  help and info around that; bench bot `mazer` mimics it. Big Xbox-achievements fan. No Windows PC (VM later).
- On hold by his choice: leaderboards, Versus, all multiplayer/online. No rival forecast; map editor mouse/touch only;
  handheld work never changes the PC layout.

## Tools <!-- roles: expert coder planner review auditor curator -->
PY = /usr/bin/python3

| Name | Command | Purpose |
|---|---|---|
| launch | `PY tools/launch.py --state-json` | the state detector: the mod's read-only report; never typed by the developer |
| plan_edit | `PY tools/plan_edit.py` | the only writer of `PHASE_PLAN.md` (status, Changes, add/reopen) |
| status | `PY tools/status.py` | `.run/status.json` for the statusline; INBOX consume; waiting flags |
| task_log | `PY tools/task_log.py` | lint and finish a task summary |
| research_add | `PY tools/research_add.py` | allocate a report id, write the index line |
| rules_add | `PY tools/rules_add.py` | add, supersede, promote, retire a rule |
| skill_add | `PY tools/skill_add.py` | turn a `workflow:` gotcha into `.claude/skills/<name>/SKILL.md` |
| cookbook_add | `bash tools/cookbook_add.sh` | add a cookbook entry and its index line |
| phaseend_index | `PY tools/phaseend_index.py` | assemble and archive a PhaseEnd; `history` rebuilds `docs/PHASE_HISTORY.md` |
| genend_index | `PY tools/genend_index.py` | assemble a GenerationEnd |
| commit_task | `bash tools/commit_task.sh` | the only commit path; explicit paths, no trailers, never pushes |
| run | `bash tools/run.sh` | any command that may print >40 lines |
| curate | `PY tools/curate.py` | `memory --route\|--reindex`, `rules --reseed\|--demote`, `cookbook --demote`, `claude-md\|card --refresh`, `living-docs --entry`, `how-we-work --retire`; `--dry-run` first |
| bench | `cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6` | 48 games per skill (8 maps × 6 seeds; `all` omits Mazer); `--seed-from 7 --seeds 12` = confirmation set (C0004) |
| shot | `FACET3D_SHOT=out.png cargo run --release` | screenshot of the game framebuffer only (never a desktop capture) |

## Skills <!-- roles: expert planner -->
<!-- one line per captured workflow; the SKILL.md is the canonical text -->
- <!-- TODO SKILL_NAME: no source found --> — <what it automates, when to invoke it>

## Paths <!-- roles: claude expert coder planner review auditor curator -->
- Oracles (the ground truth X3 names): the developer's playtests; `core` rules tests; bench bot results
- Data: `data/balance.json` (all numbers), `data/maps.json` (built-in maps): embedded, re-read from cwd at startup;
  user data `~/.local/share/facet/` (custom maps, saves, records)
- Generated (never hand-edited, H1): `target/`, `dist/` (AppImage)
- Hand-edited: `src/`, `core/`, `data/`, `assets/` (credits `assets/CREDITS.md`), `scripts/`, `packaging/`, `TODO.md`
- Scratch: all of a phase's work in `.run/` goes under `.run/<phase>/` (gitignored; never the system temp), nowhere
  else in `.run/`. It is a temp folder only, never a home for long-term content: what the project needs lives in its
  proper place in the repo, and nothing tracked points into `.run/`. A tool or coder deletes the copies it made
  (tree copies, build output) when done with them; an expert, at its task's end, moves what later tasks, docs or
  tools need to its proper place and deletes leftover copies; the phase's cleanup task checks the rest and the
  close deletes it.
- Tool data: no tool reads a phase's scratch by a fixed path. A tool whose data is missing rebuilds it or stops with
  a message naming the command that rebuilds it; it never skips a check quietly.

## Build / run / test <!-- roles: claude expert coder planner review auditor curator -->
- Build: `cargo build`
- Run: `cargo run --release`; debug env vars `FACET3D_*` listed in `README.md` (Tests and balance)
- Test / the gate: `cargo test --release -p facet-core -- --nocapture` — green means every test passes (the `bot_runs`
  games are a balance readout, not the gate)
- Modes: `MAP=n`, `DIFF=0|1|2`, `LEN=20|30|40|50`, `TRACE=1`, `ENDLESS=1`
- Release: bump `version` in `Cargo.toml`, commit `Version 0.1.N`; the developer tags `v*` and pushes; CI
  (`.github/workflows/release.yml`) builds AppImage + Windows zip + `SHA256SUMS` (fixed names; the updater needs them)
Long gates go through `tools/run.sh` with a raised timeout, never a poll loop.

## Conventions & house style <!-- roles: claude expert coder planner review auditor curator -->
- Balance numbers live in `data/balance.json`, never in code.
- Debug runs (any `FACET3D_*` var) never write records; tests never write the real save.
- `TODO.md`: check items off as they land; newest decisions in its Notes.
<!-- project-specific only; the general house style is in the project-architect skill -->

## Environment <!-- roles: claude expert coder planner review auditor curator -->
- OS / shells: Linux / bash
- Python: /usr/bin/python3 (3.14.10)
- Pins: Bevy 0.20, bevy_egui 0.43, `symphonia-vorbis` (rodio 0.22); build deps alsa-lib-devel, systemd-devel — detail in `docs/ops/INDEX.md`
- Harness gotchas that bite here: local glibc too new for SteamOS (Deck tests use the CI AppImage); auto mode blocks
  downloading+running appimagetool: the developer runs `scripts/build-appimage.sh`

## Docs map <!-- roles: expert coder planner review auditor curator -->
- `docs/ops/INDEX.md` — setup, env, pins, per-topic ops notes
- `cookbook/INDEX.md` — techniques, grep by tag
- `rules/INDEX.md` — full rule texts
- `phase-ends/TASK_INDEX.md`, `phase-ends/RESEARCH_INDEX.md` — what was done and what was learned
- `docs/research-archive/` — migrated legacy reports
- `docs/retired/` — everything moved out of the load order

## Living docs <!-- roles: claude expert planner curator -->
- `TODO.md`: the roadmap: open and done items, newest decisions in Notes; tick items in the same change that lands them
- `README.md`: how to play, Deck guide, build, layout, debug env vars, map editor, releases; update with any change to those
- `assets/CREDITS.md`: asset sources and licences; update in the same change that adds or replaces an asset
