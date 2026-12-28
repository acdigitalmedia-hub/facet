# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Facet is an original 3D gem-themed maze tower defense (inspired by the WC3/SC2 Gem TD custom-map genre, but with its own name and art). Rust 2024, Bevy 0.20 with bevy_egui for all UI. Player-facing docs, controls and the full list of `FACET3D_*` debug variables are in `README.md`.

## Commands

Linux builds need the ALSA and udev dev packages (Fedora: `alsa-lib-devel systemd-devel`).

```sh
cargo run --release                                   # play
bash scripts/try-branch.sh                            # play this branch with a copy of the save
cargo test --release -p facet-core -- --nocapture     # rules tests + headless bot balance check (6 games)
cargo test --release -p facet-core <name> -- --nocapture   # one test, e.g. bots_never_block_and_replay_the_same
cargo test --release --locked --workspace             # what CI runs (also the client's tests in src/audio.rs, src/nav.rs)
cargo run --release -p facet-core --bin bench -- --skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6
```

- The `bot_runs` test takes env vars `MAP=n`, `DIFF=0|1|2`, `TRACE=1`, `ENDLESS=1`.
- `bench` plays many bot games in parallel. Results depend only on (map, difficulty, length, seed, skill), so compare before and after a bot or balance change on identical seeds. Past results and their exact commands are in `docs/bench/README.md`. A root `cargo build --release` does not build the `bench` binary.
- Screenshots without touching the desktop: `FACET3D_SHOT=out.png cargo run --release` captures only the game's framebuffer after `FACET3D_SHOT_AT` seconds (default 6), then quits. Combine with `FACET3D_MENU=play|solo|versus|rush|options|create` (a title page), `FACET3D_PLAY=…`, `FACET3D_WAVE=n`, `FACET3D_DECK=1` (Steam Deck layout), `FACET3D_PAD=1` (controller hints) and the other variables listed in the README.

## Architecture

The Cargo workspace has two crates:

- **`core/` (`facet-core`)**: all game rules with no graphics. `game.rs` holds `Game`, its `Phase` (Build → Choose → Wave …) and `step()`, a fixed 1/60 s simulation tick. Emergency powers and the wave forecast live in `game/` (the forecast runs a throwaway copy of the game). `path.rs` is A* over the checkpoints, `bot.rs` holds the bot skills (Amateur, Proficient, Expert, Mazer; Mazer imitates the developer's maze-first play), `race.rs` holds the rivals, `game/trial.rs` makes the Maze Trials (boards from a seed, medals from a search; the boards and the search must never change, or everyone's medals do), `game/mischief.rs` plays random clumsy games as a test (`GAMES=n` for more), `save.rs` handles records and settings, and `trophy.rs` holds achievements and medals. Boss Rush is a run of the special length `data::RUSH` (rules under `rush` in the balance file); `Game::quiet` counts the building rounds still to come before its next wave, and `Balance::strength` says which normal wave each one is as strong as.
- **root crate `facet` (`src/`)**: the Bevy client. `main.rs` owns the `Sim` resource and drives `game.step()` from frame time, with an accumulator, the speed multiplier and a 64-step cap. Rendering is in `view.rs`, `terrain.rs` (ground, hills, rounded shores), `water.rs`, `dressing.rs` (grass, flowers, pebbles), `solid.rs` (bevelled rocks and leaves), `paint.rs` (generated textures), `towers.rs` (how the special towers move, their small pictures) and `towers/models.rs` (one function per special tower), `gems.rs` and `gem.wesl` (the six gem cuts, their shader and small pictures), `effects.rs` (all effect shapes in one mesh, at most 600), `shots.rs` (each tower's shot and hit), `moments.rs` (kills, keeping and combining, forging, bosses, powers), `mesh.rs`, `creatures.rs` and `creature.wesl` (the enemies; frost, poison, cracks and shields are drawn on the body from a `State` packed into the mesh tag) and `ailments.rs` (what surrounds an enemy). Enemy colour sheets in `assets/models/skins/` are painted by `scripts/paint_creatures.py`; never edit them by hand. The title screen's pages are in `title.rs` (Play → a setup page per `Mode`, one `Setup` each in the save), the other egui screens in `ui.rs`, `menus.rs` and `editor.rs`. `trials.rs` is the Maze Trials' screen and page. `plan.rs` is the maze planner (one plan per map, `Save::plans`; the rules never see it). `bestiary.rs` is the page about the enemies and the card that introduces a new one; its pictures in `assets/bestiary/` are taken by the game itself (`portraits.rs`), so run `scripts/portraits.py` after changing a creature's model or colours. Controller support is `pad.rs` (board cursor) and `nav.rs` (egui focus navigation). `audio.rs` decides which sound goes with what and plays the music (`assets/music/`, performed from the scores in `scripts/music/orchestra/` with `make.py`; never edit it by hand; `assets/music/classic/` is the soundtrack before it), `desk.rs` mixes the effects (place, pitch, priority, limiter); `surroundings.rs` plays the birds, wind and water of each map; `assets/sfx/cut/` and `assets/sfx/world/` are made by `scripts/cut_sounds.py`. `update.rs` is the self-updater, which checks GitHub releases and verifies downloads against `SHA256SUMS`.

Cross-cutting points:

- **Data:** `data/balance.json` and `data/maps.json` hold every number and the built-in maps. They are embedded with `include_str!`, but if `data/` exists in the current directory, it is read at startup instead. Balance edits therefore apply on relaunch without recompiling, and tests and bench can run with alternate configs from scratch directories.
- **Determinism:** gem rolls come from a per-run seeded stream that is saved with the run, and `core/src/rng.rs` is a seedable global PRNG. Tests that seed it take turns through a lock. Bots must stay deterministic (fixed tie-breaks), and `bots_never_block_and_replay_the_same` guards this.
- **Races:** each rival is a bot playing its own `Game` with the player's seed. Bot decisions run on background threads (`race.rs`, `State::Thinking`) so they don't stall the frame, which makes a slow Expert search show up as race stutter. The client side is `src/rivals.rs`, and settlement and records are in `main.rs`.
- **Saves:** stored in `~/.local/share/facet/` (Linux) or `%APPDATA%\facet\` (Windows): `save.json`, an in-progress run, and custom `maps.json`. New fields must be `#[serde(default)]` so old saves still load. Debug runs (any `FACET3D_*` variable) and tests never write records or the real save. The client's tests link `facet-core` like the game does (its `cfg(test)` is off), so `Save::live`, set only by `Save::load`, is what keeps them off the player's file.

## Releases

Bump `version` in `Cargo.toml` and commit. The developer tags `v*` and pushes. `.github/workflows/release.yml` then builds the AppImage (on Ubuntu 22.04) and the Windows zip and attaches them with `SHA256SUMS`. The updater relies on the fixed asset names `Facet-x86_64.AppImage` and `Facet-windows.zip`. Steam Deck testing needs the CI AppImage, because the local glibc is too new for SteamOS.
