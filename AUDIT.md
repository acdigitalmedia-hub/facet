# Facet: Phase 1 housekeeping audit

Scope: read-only audit, 2026-12-06, commit 058c221 plus an untouched working tree. Findings carry an id (A-nn), a category tag and a severity. Approve by id or by category.

**Status (2026-12-10):** fixed: A-01, 03, 04, 08, 09, 14, 19, 22, 23, 24, 27, 28, 29 (marked below). The rest are open.

Category tags: **CH** code health, **PF** performance, **CR** correctness/robustness, **SC** security/data integrity, **HY** project hygiene.

## 1. What the project is

**Engine and language.** Rust (edition 2024, rustc 1.99.1 locally). The client is Bevy 0.20 with bevy_egui 0.43 (UI is immediate-mode egui). Audio goes through Bevy with a custom looping source on rodio 0.22. The updater uses `ureq` 3 and `sha2`. The Windows build also uses `zip` and `winresource`. Cargo workspace of two crates: `facet` (root, the Bevy client) and `facet-core` (`core/`, no graphics).

**Structure.**
- `core/src` is the whole rules engine:
  - `game.rs` (2307 lines) holds state, the `step()` simulation, building, forging and waves.
  - `game/powers.rs` (emergency powers) and `game/forecast.rs` (wave forecast on a throwaway copy).
  - `data.rs` loads and validates `data/balance.json` and `data/maps.json`, which are embedded with `include_str!`.
  - `path.rs` is A*.
  - `save.rs` holds records and settings.
  - `race.rs` has the computer rivals, `bot.rs` the test bot, `trophy.rs` the achievements, `rng.rs` a small global PRNG.
- `src/` is the Bevy client:
  - `main.rs` has the systems and the sim driver.
  - `view.rs` syncs the 3D scene.
  - `ui.rs` (2923 lines) and `menus.rs` are the egui screens.
  - `pad.rs` and `nav.rs` handle controller support.
  - `audio.rs`, `update.rs`, `run.rs` (saved run), `editor.rs` (map editor).
  - `terrain.rs`, `mesh.rs`, `atmosphere.rs`, `creatures.rs`, `theme.rs`, `glyph.rs`, `rivals.rs`, `forecast.rs`.
- `assets/` is 55 MB: 28 glTF creature models, two soundtracks, Kenney sfx, fonts. `packaging/`, `scripts/`, `.github/workflows/release.yml` (AppImage and Windows zip on `v*` tags).

**Architecture.**
- **Game loop.** `drive()` (main.rs:1005) feeds a fixed-timestep accumulator. STEP is 1/60 s, up to 64 steps a frame, frame delta capped at 0.1 s, speed 1/2/4/8x multiplies the accumulated time. The sim in `core` knows nothing about rendering and emits `Event`s that `events()` routes to sound and UI. `view::sync` then spawns and moves entities from the sim state each frame.
- **Gems and towers.**
  - Each round the player places `gems_per_round` (5) random gems.
  - In the Choose phase one is kept, optionally combined (2 equal gems: +1 tier, 4: +2), and the rest become rocks.
  - Specials are forged from recipes (a gem or special plus other gems or specials), which are data in `balance.json`.
  - Gold sinks: luck, refine, recut, special upgrade, rock removal, and 4 emergency powers.
- **Enemies and waves.**
  - Waves come from `waves.sequence` (kinds with traits such as invisible, healer, shield, sprinter, splitter, summoner, revenant, blink, rally).
  - HP uses `bal.hp_scale(diff, wave)`.
  - Mutators and difficulty modify the stats.
  - Endless mode and daily seeded runs exist.
- **Pathfinding.** 8-direction A* chained through checkpoints (`path.rs`). The route is recomputed in `board_changed()` only. Placement is refused if it would cut the path. Flyers ignore the maze.
- **UI.** egui panels, with controller navigation and a Steam Deck handheld layout.
- **Save data.**
  - `save.json`: records, trophies, settings.
  - `run.json`: the whole `Game` as JSON, written at round start and on quit.
  - Custom maps: `maps.json`.
  - All in `~/.local/share/facet` or `%APPDATA%\facet`.
  - Writes use temp file plus rename, except maps (see A-27).

## 2. Tools run (this session)

| Check | Result |
|---|---|
| `cargo build --release` | exit 0, 0 warnings |
| `cargo test --workspace` (debug) | 10 tests (facet) and 22 tests (facet-core) pass. facet-core took 66 s in debug. |
| `cargo clippy` | **not installed** (`cargo clippy` errors), so no lint run |
| `cargo audit`, `cargo outdated` | **not installed**, not run |
| `core/examples/steptime` (bot, map 0, expert) | `Game::step` avg 1.5 to 2.3 us, worst 304 us at wave 21; at most 13 creeps and 7 projectiles on screen; bot lost at wave 27 of 40 |
| Orphan scan (`.run/audit/orph.py`) | 16 unreferenced sfx files, all models referenced |

## 3. Findings (sorted by severity)

No critical findings.

### High

**A-01 [SC] A corrupt or newer-format `save.json` silently resets all records, trophies and settings, and the next write overwrites it.** **Fixed.**
`core/src/save.rs:171-173`. `serde_json::from_str(...).ok()...unwrap_or_default()`. One bad field fails the whole parse. `Settings` is `#[serde(default)]`, but `music`, `sfx` and `records` are not, and an unknown enum value (a build with a newer `Quality` or `Layout` followed by a downgrade) also fails the whole file. `store()` is then called after every run and replaces the file. Verified by reading.
Fix: on a parse error, copy the file to `save.json.bad` before continuing and show the load error once. Better, add `#[serde(default)]` to the top-level fields and use lenient per-field parsing for `records` and `trophies`.

### Medium

**A-02 [SC] Update checksums prove integrity, not origin.**
`src/update.rs:134-178` (`install`/`download`). `SHA256SUMS` is fetched from the same GitHub release as the binary. Anyone who can publish to the release (a stolen token, a compromised CI action) controls both, and the game replaces its own AppImage or exe with that file. TLS and the 600 MB cap are fine, and the Windows unzip uses `enclosed_name` (checked). The player must click Update except with `FACET3D_UPDATE` set.
Fix: sign `SHA256SUMS` in CI (minisign or ed25519) and pin the public key in the client. Or accept the risk and say so in README. Developer decision on effort.

**A-03 [CR] `Game::rebind` validates a loaded run only partly, and `RunSave.version` is never read.** **Fixed.**
`core/src/game.rs:664-686`, `src/run.rs:15`. Checked: tower kinds and ranks, creep kinds, diff, length, grid size, route. Not checked: `selected`, `placed`, `Projectile.src`, `Creep.poison_src`/`last_hit` against `grid.len()`; `creep.next` against the route; `wave` against the sequence; `lives` and `gold`. An edited or truncated `run.json` that still parses can panic on indexing (`grid[src]` in `damage_creep`, `grid[sel]` in `finish_choose`). Atomic writes make accidental corruption unlikely, so this is mostly self-inflicted. `grep` shows `.version` of the run save is not compared anywhere.
Fix: add bounds checks in `rebind` (return `Err`, which `resume_saved` already surfaces). Reject a run whose `version` is newer than the build.

**A-04 [HY] Release pipeline pulls unpinned code into shipped builds.** **Fixed.**
`scripts/build-appimage.sh:17-22` downloads and executes `appimagetool-…/continuous` with no checksum. `release.yml` uses `actions/*@v4`, `dtolnay/rust-toolchain@stable`, `softprops/action-gh-release@v2` by tag, with `contents: write` for the whole workflow (`release.yml:11-12`). The result is shipped and auto-installed (see A-02).
Fix: pin the appimagetool release and verify its sha256. Pin actions to commit SHAs. Set `permissions: contents: read` per job and write only on the release job.

**A-05 [CH] `Game::step` is one 365-line function; `ui.rs`, `view.rs`, `game.rs` and `main.rs` are 1.5k to 2.9k-line files.**
`core/src/game.rs:1473-1837`. Detection, healing, burning, movement, summoning, tower fire, projectiles, deaths and wave end are in one body with 10+ local Vecs. It works and the tests pass, which is why this is only medium. It is the main obstacle to changing enemy traits safely.
Fix: split `step` into private phase methods (`step_creeps`, `step_towers`, `step_projectiles`, `step_deaths`) with no behavior change. The existing deterministic tests (`save_and_resume`, `seeded_rolls_match`) cover the refactor. Optionally split `ui.rs` by panel.

**A-06 [CH] Balance numbers hardcoded in code, next to a mostly data-driven `balance.json`.**
The data file holds HP, gold, tiers, recipes and costs (good). Still in code:
- Per-rank scaling in `stats()`: splash +0.15, slow +0.07 (cap 0.7), crit +0.05 (cap 0.6), shred +1, aura +0.1 (`game.rs:714-730`); bounty is `mult.sqrt()`.
- Armor formula 0.06 and 0.94 (`game.rs:1843-1850`); shield regen 0.25 (`game.rs:1587`); chain falloff 0.75 and the 0.12/0.03/0.06 projectile size factors (`game.rs:1710`).
- Mutator effects: 1.3, 1.5, 0.75, 1.2, 3.0, 0.7 (`game.rs:1341-1360`).
- File-top constants (`game.rs:18-48`): ranges, durations, `CRIT_MULT` 2.5, `BOSS_GOLD_MULT` 10, `SPLASH_FRACTION`.
- Powers (`powers.rs:26-34`); the recut value test 1.25 (`game.rs:1260`).
Moving them is a refactor, not a balance change, but where the line sits is **needs developer decision**.
Fix: a `rules` block in `balance.json` (or one `const` module), same values.

### Low

**A-07 [CH] Help text, tips and meshes hardcode content names that live in data.**
`src/menus.rs:265,273,277,309,704` (gem names, "Frostfire + Ember Crown + Brilliant Ruby makes Inferno", enemy names, quality order), `src/ui.rs:1920,1924` ("Amethyst or Obsidian Eye"). `src/mesh.rs:176-224` picks the gem mesh by string name and falls back to the Diamond shape for any other name. Renaming or adding a gem or special in `balance.json` leaves stale help text and a wrong mesh, silently. The test at `src/ui.rs:2863` shows that recipes themselves are read from data, which is good.
Fix: generate the recipe and quality text from `bal`, or add a data-consistency test that checks the names these strings mention exist. Add a `mesh` key per gem in the data.

**A-08 [CR] Gold-spending actions skip the `hold` guard that `place` and `keep` have.** **Fixed.**
`core/src/game.rs:1097 (forge), 1125, 1147, 1176, 1285, 1307` versus `872` and `929`. `hold` is the paused-Race "no planning on a stopped clock" flag. `forge` from the Choose phase also calls `start_wave` (`game.rs:1112-1114`). Whether the UI lets a player reach these while paused was **not verified**; the guard belongs in core either way.
Fix: early-return with the same flash and `Event::Error` when `self.hold`.

**A-09 [CR] A few `unwrap` and `expect` calls can abort the game.** **Fixed.**
- `game.rs:1940`: `partial_cmp(...).unwrap()` in chain targeting panics on NaN positions.
- `game.rs:772`: `expect("route must stay open")` in `board_changed`; unreachable today thanks to `can_place`, but it relies on A-03's invariants.
- `race.rs:201`: `h.join().expect("rival thread panicked")` takes the whole game down if a rival's thread panics.
- `path.rs:35-39`: `astar` indexes with unchecked start or goal (guarded for maps by `MapDef::problem`).
Fix: `total_cmp`; fall back to the last good route (and log) instead of `expect`; on a rival panic, drop that rival.

**A-10 [PF] Projectile and hit target lookups are linear scans by creature id.**
`game.rs:1730-1735` (per projectile per step), `1874` (`resolve_hit` `position`), and `src/view.rs:830` (`creeps.iter().find` per projectile per frame). Measured step cost is tiny (section 2: 2 us average with at most 13 creeps), so this only matters if late waves reach hundreds of creeps. **Unverified** at that scale.
Fix: if profiling ever shows it, keep an id-to-index map built once per step.

**A-11 [PF] Tower targeting scans every creep with `distance` (sqrt), and `stats()` is rebuilt per tower per step.**
`game.rs:1507-1520` (detection pass, every tower every step), `1687-1700`. No spatial partition and no retarget throttle; towers only scan when off cooldown, which helps.
Fix: compare squared distances; cache `Stats` per tower and refresh it when the board changes (`rev`).

**A-12 [PF] Per-step and per-frame temporary allocations.**
`step()` allocates `detectors`, `tower_spots`, `healers`, `rallies`, `burns`, `summons`, `puffs`, `auras` every step. `view::sync` builds a `HashSet` of all creep ids each frame (`view.rs:605`). `wave_info`/`kind_info` clone the name and desc strings on every spawn (`game.rs:1392-1396`, `1337`). Cheap at this scale.
Fix: reuse scratch Vecs held on `Game`/`Scene`; return `&str` or an index from `kind_info`.

**A-13 [PF] The UI recomputes recipe lists several times per frame.**
`available_recipes`, `near_recipes`, `recut_paths` (each builds an ingredient pool) are called from `ui.rs:1133-1136, 1485-1493, 2353-2362, 2391`, `view.rs:1733` and the tip conditions `menus.rs:690`. The wave forecast is already keyed by a board hash and runs off-thread (`src/forecast.rs`), which is the right pattern.
Fix: cache these three results on `Game` keyed by `rev` plus gold and phase, or in `UiState`.

**A-14 [PF] `std::env::var_os("FACET3D_*")` is evaluated every frame inside the UI system.** **Fixed.**
`src/ui.rs:652, 656, 660, 761` (env check first, state check after) and `834`. Each lookup takes the environment lock and allocates.
Fix: read them once into a `OnceLock` (the `no_ui()` helper at `main.rs:402` already does this).

**A-15 [PF] Creature entities are spawned and despawned per creature, not pooled.**
`view.rs:729-731` spawns a glTF scene hierarchy per creep, and a despawn or `Corpse` follows. Projectiles and burn discs are pooled (`view.rs:~770-830`). Frame cost at large wave sizes was **not measured**; the TODO's own "frame rate in busy late waves" playtest item (`TODO.md:318`) is still open.
Fix: only if the playtest shows a problem; otherwise leave.

**A-16 [PF] A forecast in flight is not cancelled when the board changes.**
`src/forecast.rs:74` spawns a thread per change and waits for the old one to finish before starting the next. Wasted CPU at most; result is correctly keyed. Fix: skip.

**A-17 [SC] Developer overrides stay active in release builds.**
`src/update.rs:69-71,146` (`FACET3D_FAKE_VERSION`, `FACET3D_UPDATE_API` read the release JSON from any URL), `src/menus.rs:1056` (`FACET3D_UPDATE` installs without asking), plus about 30 other `FACET3D_*` variables (`main.rs`, `ui.rs`, `README.md:140-148`). Any process that controls the player's environment could redirect the updater, but that already means local compromise. Debug runs never write records (`main.rs:82,558`), which is the right guard. No cheat keys found (grep for cheat/godmode/debug keys found none; I did not read every key handler).
Fix: wrap the updater overrides in `cfg(debug_assertions)` or an explicit `--dev` flag.

**A-18 [SC] `Balance::load` and `MapDef::load_all` read `data/*.json` from the current directory in release builds too.**
`core/src/data.rs:386-394, 9, 112`. A shipped game launched from a folder with a `data/balance.json` plays that file instead of the embedded one (errors fall back to embedded and show a message). Harmless for single-player, but the behavior differs by launch directory.
Fix: gate the CWD lookup on `cfg(debug_assertions)` or an env var.

**A-19 [SC] Settings are not range-checked on load.** **Fixed.**
`core/src/save.rs:55-80`. `music_volume` and `sfx_volume` come straight from JSON; sfx is multiplied by 1.25 (`audio.rs:569`) with no clamp. `ui_scale` is clamped where used (`ui.rs:117`). A hand-edited value can be extremely loud.
Fix: clamp to 0..1 in `Save::load` or `apply_settings`.

**A-20 [SC] Records and trophies are plain local JSON and can be edited.**
`core/src/save.rs`. Fine today (no network, no leaderboard). `TODO.md:126-133` plans one, on hold. The sim is deterministic and seeded, which is the right basis for server replay verification, but the client must stay untrusted when that happens. No action now.

**A-21 [HY] Dependencies could not be checked for advisories.**
`cargo audit` and `cargo outdated` are not installed. From `Cargo.lock`: bevy 0.20.1, bevy_egui 0.43.1, egui 0.36.2, rodio 0.22.2, ureq 3.5.2, rustls 0.23.46, rustls-webpki 0.103.17, sha2 0.10.9, zip 9.8.2, serde_json 1.0.154. `Cargo.lock` is tracked and CI builds `--locked` (good). **Unverified**: any advisory status.
Fix: with the developer's approval, install `cargo-audit` once and run it.

**A-22 [HY] CI runs fewer tests than exist.** **Fixed.**
`release.yml:25` runs `cargo test --release --locked -p facet-core` only. The 10 tests in the `facet` crate (updater version parsing, audio, nav, glyph, ui) and the Windows job (`release.yml:34-50`) run none. Fix: `cargo test --release --locked --workspace` on Linux.

**A-23 [HY] No direct tests for `path.rs` or `rng.rs`.** **Fixed.**
Counted `#[test]` per file: none in `core/src/path.rs`, `data.rs`, `rng.rs`, `view.rs`, `main.rs`. A* is covered indirectly by `maps_are_valid`, `full_board` and the bot runs. Fix: a handful of unit tests (unreachable goal, diagonal corner cutting, multi-waypoint chain).

**A-24 [HY] `.gitignore` gaps.** **Fixed.**
Covers `target/`, `dist/`, `Reference/`, `.run/`, `*.bak`, `__pycache__/`. Missing: `.claude/settings.local.json` (the project instructions say never to commit it; the file does not exist now), editor folders (`.idea/`, `.vscode/`), `.DS_Store`. Engine caches are not an issue for Bevy. Fix: add those lines.

**A-25 [HY] Repository weight and loose objects.**
`git count-objects`: 929 loose objects, 56 MiB, 0 packs. Largest tracked files are the soundtrack `.ogg` files (up to 4.4 MB each, 41 MB for `assets/music`, two full sets: classic and `new/`), `packaging/steam/hero.png` 1.2 MB, models 12 MB. No `.gitattributes`. Nothing needs LFS yet. Each re-render of a track adds 2 to 4 MB to history permanently.
Fix: run `git gc` once (harmless). Whether to move music to LFS or keep the classic set in the repo is **needs developer decision**.

**A-26 [HY] 16 unreferenced sfx files (about 170 KB).**
`assets/sfx/`: bong_001, bookClose, bookOpen, confirmation_003, doorClose_1, glass_002, impactGlass_medium_000/001/002, impactPunch_heavy_000, maximize_001, maximize_006, pluck_001, pluck_002, select_001, select_002. Found by a name search of `src/`, `core/src/`, `data/`. Not exhaustive for names built at runtime (`audio.rs:392` builds paths from a list, which I matched by name). Fix: delete if the sound set is final, otherwise ignore.

**A-27 [CR] Map file writes are not atomic.** **Fixed.**
`core/src/data.rs:53-80`. `std::fs::write` straight to `maps.json` (a `.bak` copy is made first). `save.json` and `run.json` use temp plus rename. Fix: same temp-and-rename pattern.

**A-28 [CH] Small leftovers.** **Fixed.**
- `core/src/rng.rs:51`: "matches macroquad's semantics" (macroquad is gone; nothing else refers to it).
- `scripts/music/render.py:7` hardcodes `/home/austin/Downloads/Projects/Gem TD/Reference/...`.
- The asset import scripts (`scripts/convert.py`, `fixweights.py`, `import_ultimate.py`) depend on untracked `Reference/`.
- Env names are mixed: `FACET_ASSETS` versus `FACET3D_*`.
- Five dev examples under `core/examples/` and `core/src/bin/bench.rs` are fine but undocumented outside README.
Fix: edit the comment and path (take the path from an argument); leave the rest.

**A-29 [CH] The three-way "do I own these ingredients" logic is written three times.** **Fixed.**
`recipe_ingredients_in`, `near_recipes` and the closure in `recut_paths` (`game.rs:1004-1070, 1204-1240`) each match a recipe against a multiset of towers. Fix: one helper. Low priority; all three are covered by tests (`recut_completes_a_recipe`).

## 4. Checked and found fine (so they are not re-audited)

- **Path blocking.** `can_place` (`game.rs:837-856`) refuses any gem that would disconnect the route, so the player cannot trap the enemies. It only runs A* if the cell is on the current route. The hover preview is cached by (cell, board revision) (`main.rs:1440-1451`).
- **Route recompute.** Only in `board_changed`, on place, forge, rock removal and finish-choose. Never per frame or per enemy.
- **Spend and combine.** Reading `place`, `keep`, `forge`, `refine`, `recut`, `upgrade_special`, `buy_luck`, `remove_rock` found no double-spend or invalid state. Each checks phase, ownership and gold before mutating, gold is `u32` and checked first, and `keep` and `forge` consume the same cells they test. Gem rolls come from a per-run seeded stream saved with the run, so quitting and resuming cannot re-roll (`game.rs:599-610`).
- **Stale references.** Towers are never removed (only turned into rocks or specials in the build phase), projectiles are cleared at wave end (`game.rs:1817`), and a projectile whose target has died is dropped (`1730-1733`). Rocks cannot be removed mid-wave. Creeps killed this step skip movement.
- **Timing.** Fixed 1/60 step with accumulator and a 64-step cap (`main.rs:1043-1049`), cooldown overshoot carried over (`game.rs:1687`), run clock in f64. Pause returns before the accumulator (`main.rs:1035`).
- **Data validation.** `Balance::parse` (`data.rs:400-470`) checks recipes, tiers, odds, kinds and summons. Custom maps are checked with `MapDef::problem` and skipped if unplayable.
- **Network.** The only network code is the GitHub release check (`update.rs`), on the title screen, off with the `check_updates` setting. No analytics, no leaderboard, no keys or tokens (case-insensitive grep for key, secret, token, password, bearer over `src`, `core/src`, `scripts`, `.github` found nothing).
- **Code comments.** No TODO, FIXME or HACK comments, no commented-out code, and no `DISABLED:` blocks anywhere in `src`, `core`, `scripts`, `build.rs`, `.github`. The only `allow(dead_code)` are in `update.rs:75,354` (Windows-only paths). `TODO.md` is a roadmap with all items ticked except 12 open ones (Windows update path in a VM, map editor on controller, the on-hold leaderboard, late-game depth, "playtest the fix").
- **Build.** 0 warnings in release build and in the test build.

## 5. Could not check

- `cargo clippy`, `cargo audit`, `cargo outdated` (not installed; nothing was installed).
- Runtime frame cost with the real renderer (no windowed run was done): creature spawn cost, UI cost per frame, Steam Deck frame rate.
- Whether the UI blocks forge, refine and the other gold actions while a Race is paused (A-08).
- Windows paths (`install_windows`, `winresource`): reviewed by reading only, not built or run.
- Every key and pad handler in `main.rs`, `pad.rs` and `ui.rs` was not read in full, so "no cheat keys" rests on grep.
- Sim performance beyond what the expert bot reached (wave 27, 13 creeps); `bench` was not run for 40-wave endless play.

## 6. Only a playtest can verify

1. Frame rate at 8x speed in late waves and in Endless, on the PC and on the Deck (A-10, A-11, A-15).
2. Whether shots lost when a target dies mid-flight feel unfair for slow, high-damage towers (game.rs:1730; **needs developer decision** if it does).
3. Pausing during a Race and trying to forge, refine or buy luck (A-08).
4. Resuming a saved run mid-wave after killing the game, including after updating to a new version (A-03).
5. Quitting during a wave while the updater is downloading, then restarting.
6. Placing the last gem that would block the route, by mouse, controller and the double-click-to-place setting: confirm the message and no rock or gem is spent.
7. Controller-only play: map editor excluded by design, every other screen reachable.
8. Window close versus Save and Quit: `run.json` present and the title screen offers Continue.
9. A long Endless run: gold and kill counters, boss waves, revenants and summoners together, no leftover creeps blocking the wave end.
10. The updater on Windows (TODO item still open) and AppImage replace-in-place.
