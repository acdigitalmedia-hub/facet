# Pre-PA3 state

As of 2026-12-06, before PA3's first phase. Sources: `TODO.md`, `README.md`, git log, the archived memory
(`.claude-state/memory/gen3.2.md`). No PA phase has run yet; there is no `GENERATION_PLAN.md`.

## What the project is
- Facet: an original single-player gem maze tower defense evoking WC3/SC2 Gem TD (own name, own art). Desktop:
  Linux AppImage, Windows zip; also played on a Steam Deck (handheld layout) and with a controller.
- Rust workspace (`Cargo.toml`, members `.` and `core`): root crate `facet` = Bevy 0.20 3D client (`src/`, egui UI via
  bevy_egui 0.43); `core/` = `facet-core` rules crate (data, pathfinding, simulation, saves, bots, race, trophies), no
  graphics. Layout detail: `README.md` (Build from source → Layout).
- All balance numbers in `data/balance.json`; built-in maps in `data/maps.json`; both embedded, re-read from cwd at
  startup. Custom maps and saves: `~/.local/share/facet/`.
- Latest release v0.1.15 (commit `495ad15`, 2026-12-06). Releases: bump `Cargo.toml` version, commit, the developer
  tags `v*` and pushes; `.github/workflows/release.yml` builds AppImage + Windows zip + `SHA256SUMS`, which the in-game
  updater (`src/update.rs`) checks. GitHub repo is public.

## History in brief (`TODO.md` items 1-26, git log)
- 2026-11-25: 2D macroquad milestones (core loop, recipes/specials/bosses, difficulties, endless, synth audio, maps).
- 2026-11-26: Bevy 3D port; 2D version retired (git history only); packaging, CI releases, controller/Deck, updater.
- 2026-11-27..30: run lengths 20/30/40 with eased late HP curve; bot skills (Amateur/Proficient/Expert, `mazer` =
  the developer's style) and bench (`core/src/bin/bench.rs`); race mode; long-game enemies (waves 21-40, elites);
  wave forecast; maze readouts, medals, achievements.
- 2026-12-01..02: new soundtrack (Classic kept as an option); Xbox-style tiered achievements (47); 8x speed; racing
  rework (lineups 1-5, Last One Standing, shared-clock Race); gold sinks (Refine, Mastery Lv 4-5, Recut, emergency
  powers); controller remap.
- 2026-12-03..06: Deck handheld layout (v0.1.12); effects pass rounds 1-2 (v0.1.13, v0.1.14); music resumes per track
  via Symphonia (v0.1.14); music loop fix (v0.1.15).

## In flight (awaiting the developer)
- Playtest of the v0.1.15 music fix: title music audible, build music keeps looping (`TODO.md` item 26).
- Playtest of effects round 2 (enemy status effects, boss death, forge, coins), on the Deck too, incl. frame rate in
  busy late waves (`TODO.md` item 25).
- Windows update path to be tested in a VM (no Windows PC) (`TODO.md` item 7).
No code change is in flight: the working tree held only PA3 install changes at intake.

## Next (as the roadmap states it)
- Stated focus since 2026-12-04: visuals. Remaining ideas listed then: status effects on enemies, bigger forge and
  boss-death moments, coin pops/hit flash; status effects, boss death, forge and coins shipped in v0.1.14 (`TODO.md` item 25).
- `TODO.md` item 19: late-game tools (6th quality, in-place special upgrades), then tune flying waves (Elder Dragon
  first) with the bench and a playtest. Item 23 since added Refine and Mastery Lv 4-5 as gold sinks.
- Later: late-game depth (6th quality / special tier, new bosses, mixed waves) (item 14); race records (wins vs each
  skill) (item 15).
- On hold: online leaderboards (item 10, plan kept: deterministic runs + move log, Cloudflare Workers + D1), Versus,
  all multiplayer.

## Decided; do not undo
- Original game, own name and art; WC3/SC2 Gem TD feel (not Dota 2 Gem TD). Single-player for now.
- 2D version retired; Bevy 3D client at the root; `core/` stays graphics-free.
- Balance is data-driven (`data/balance.json`); the first 20 waves of the HP curve stay unchanged by the late easing.
- AppImage only on Linux (no Flatpak); public repo for releases; fixed release file names + `SHA256SUMS`.
- Map editor stays mouse/touch only. Handheld layout never changes the PC layout. No forecast for rivals.
- Ghost race dropped; leaderboards, Versus and multiplayer on hold (2026-12-04).
- Powers kept as a gold sink as they are (2026-12-04). New soundtrack is the default; Classic kept as an option.
- Debug runs (any `FACET3D_*` var) never write records; tests never write the real save.
- Screenshots only through `FACET3D_SHOT` (game framebuffer), never a desktop capture.
- Signed off by playtest (2026-12-04): forecast, achievements, race pacing, 40-wave pacing, handheld layout.

## Where details live
- Roadmap and per-item decisions: `TODO.md` (Notes at the bottom). Player guide, build, debug env vars: `README.md`.
- Asset sources and licences: `assets/CREDITS.md`. Techniques and traps: `cookbook/INDEX.md` (C0001-C0006).
- Standing facts, tools, the developer's preferences: `HOW_WE_WORK.md`.
