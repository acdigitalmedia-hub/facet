## project-facet-gem-td

---
name: project-facet-gem-td
description: "Original gem maze-TD game Facet (Rust + Bevy 3D); user's goals, milestones, layout and preferences"
metadata:
  node_type: memory
  type: project
  originSessionId: 7159bdb2-3668-4a2d-9341-3c3a6b0be2ba
  modified: 2026-11-26T00:44:30.947Z
---

User wants a modern standalone game capturing the fun of WC3/SC2 Gem TD custom maps, built as an original game (own name/art). They love the maze-building strategy and the RNG gamble most; single-player only for now; desktop app; simple procedural art first, polish later. User playtests each milestone.

Stack: Rust + macroquad (no Node on machine). Working title "Facet" (steered away from "Gem TD Revival"). Balance is data-driven in data/balance.json.

Milestones (agreed 2026-11-25): 1) core loop (done 2026-11-25; user won first run with 12 lives, hard from wave ~17), 2) depth: recipes, 4-of-a-kind, flyers, bosses, gold sinks (done 2026-11-25; user won Normal with zero lives lost, specials came by luck, bosses felt like HP sponges), 2b) challenge pass: difficulties Normal/Hard/Nightmare, boss abilities, near-recipe hints, endless mode (done 2026-11-25), 3) feel: synthesized sound+music, particles/shake/banners, saved records, desktop launcher via scripts/install-desktop.sh (done 2026-11-25; awaiting playtest of Hard + M3), 4) maps + art pass (started 2026-11-25: 5 maps in data/maps.json, procedural art in src/art.rs, Cinzel/Liberation fonts) — user wants it to eventually look "really nice and inspired by the original" (keep it original art, evoke the fantasy feel), 5) extras: daily seeds, leaderboards, maybe multiplayer.

**How to apply:** Prioritize maze and RNG decision depth; ask the user for playtest feedback before big balance changes.

## 3D move (2026-11-26)
User wants the game in 3D. Chosen: Bevy 0.20 (user approved), free CC0 models OK for creatures, I pick free music/SFX packs.
Plan: (1) 3D prototype [done] → (2) full port to parity [done 2026-11-26: egui UI via bevy_egui 0.43, own Camera2d for egui, title w/ bot demo backdrop, ported synth audio] → (3) polish (CC0 animated creatures, effects, real audio).
Layout: core/ (rules, no graphics, own workspace), facet3d/ (Bevy, own workspace; can't share a workspace with macroquad due to alsa `links` conflict), src/ = frozen 2D game.
User lost The Coil at wave 20 on Normal (Hydra wave) — possible balance check later.
User finds synthesized music/SFX basic; replace with real CC0 audio in step 3.

## Step 3 (2026-11-26): CC0 assets added
Creatures: Quaternius Cute Animated Monsters (OpenGameArt; Google Drive mirror is quota-blocked) FBX→glTF via system `assimp`, scripts/convert.py + fixweights.py; manifest.json in facet3d/assets/models.
Gotcha: Bevy 0.20 needs `StaticTransformOptimizations::Disabled` or animated bones of moving creatures stretch to their spawn point.
Audio: Kenney SFX (download via kenney.nl/download-link/<data-download-id>), Junkala CC0 music; crossfaded per mood.

## Roadmap
The shared TODO list lives in the project root: TODO.md (user asked to reference it across sessions). Update checkboxes as work lands.

## Packaging (2026-11-26)
2D macroquad version retired (in git history). Layout now: root crate `facet` = Bevy client (src/, assets/), core/ = workspace member. Repo: GitHub acdigitalmedia-hub/facet (private). Releases: push a `v*` tag → .github/workflows/release.yml builds AppImage (ubuntu-22.04) + Windows zip. User chose AppImage only (no Flatpak); has no Windows PC, will test the Windows zip in a VM later.
Custom maps live in ~/.local/share/facet/maps.json; built-ins only editable when cwd has data/maps.json.
Auto mode blocked downloading+running appimagetool locally; ask the user to run scripts/build-appimage.sh themselves if needed.

## Controller / Steam Deck (2026-11-26, TODO item 6)
User owns a Steam Deck and a controller; map editor stays mouse/touch only (user's choice). Controller code: src/pad.rs (board cursor, actions) + src/nav.rs (egui menu focus via `.nav_clicked()` and nav::Group). Deck testing needs the CI-built AppImage (local glibc too new for SteamOS).
Screenshots: use the in-game `FACET3D_SHOT=out.png` (+ FACET3D_SIZE, FACET3D_PAD, FACET3D_UISCALE, FACET3D_NOUI) instead of spectacle: it only captures the game's framebuffer, so no private desktop content.

## Updater (2026-11-26, TODO item 7)
Repo made public by the user (chose public repo over a separate releases repo). src/update.rs checks GitHub releases/latest; AppImage self-replaces via $APPIMAGE, Windows swaps files. Releases need SHA256SUMS + fixed names (Facet-x86_64.AppImage, Facet-windows.zip). User tagged v0.1.0 themselves (pre-updater). Test end-to-end with FACET3D_FAKE_VERSION + FACET3D_UPDATE=1 + FACET3D_UPDATE_API=local json. 8BitDo Ultimate 2 needed an SDL mapping (pad::EXTRA_MAPPINGS) for X/Y.

## Long runs + New Run page (2026-11-29, TODO item 14)
User felt 20 waves too short (maze only comes together ~wave 20) and endless ramped too fast. Added run lengths 20/30/40 (40 = "long game", user's pick) and an eased HP curve after wave 20 (first 20 unchanged). Title split into main menu + New Run page because the old title was busy and awkward on controller.
Bot tuning tip: test binary reads data/balance.json from its cwd, so several configs can run in parallel from scratch dirs (cd cfg && MAP=n LEN=40 target/release/deps/facet_core-* bot_runs --nocapture). Bot is much weaker than the user (user wins Normal 20 with no lives lost).

## Bot skills + bench (2026-11-29, TODO item 15)
User wants bot skill levels (Amateur/Proficient/Expert) for balance testing and maybe racing against bots. Built in core/src/bot.rs + core/src/bin/bench.rs (run from project root). Baselines (6 seeds × 8 maps): Normal 20: A 11/48, P 36/48, E 47/48 (~18 lives, close to the user's skill). Normal 40: A 0, P 6, E 39/48. Hard 20: E 40/48; Hard 40: E 1/48 (median wave 34).
Dota 2 Gem TD fandom wiki blocks fetching (402); user is more familiar with WC3/SC2 Gem TD and is fine staying with that feel.
Race mode (2026-11-29): core/src/race.rs; rivals = bot Games with the player's seed, lockstep gating (keep only once the player started that wave), background thread for placements. Peek key O / L3 (V is top-down view). Ranking: alive first by lives, then waves; out by waves reached.

## User's play style + long game (2026-11-30, TODO item 19)
User plays maze-first and simply: keeps the gem with the biggest damage number, forges any ready recipe, buys quality and special upgrades ASAP (biggest-damage special first). Prefers focusing on the maze over deep build planning, so design help/info around that rather than expecting optimal builds. Bench bot `mazer` mimics this.
Hadn't beaten Normal-40 (lost wave 38 Phantoms, 24 Ninjas); said they had "no answer" to those waves. Diagnosis: flying waves are the long-game wall. Built the wave forecast; next planned: late-game tools then flyer tuning after the user playtests the forecast.
2026-11-30 (TODO item 20): built maze readouts, medals (per map × difficulty × length, from records) and 24 achievements (core/src/trophy.rs, Trophies page). User asked for achievements + medals; awaiting their playtest feedback on forecast + these.

## Music + Xbox-style achievements (2026-12-01/02, TODO item 21)
User generated a new soundtrack with another AI (MP3s in Reference/Facet Music) and loves it; wanted calmer battle/boss/placing music. Cut into loops/stings with scripts/music/ (loop-point search + loudness match), in assets/music/new; old Junkala music kept as Settings → Soundtrack → Classic. User is a big Xbox achievements fan: wanted tiers (easy/medium/hard, no points) with distinct unlock sounds, rare fanfare, wider notice, and creative achievements. Now 47. 8x speed added. User wants to test before the next release (would be v0.1.9).

## Racing rework (2026-12-02, TODO item 22)
User forgot they were racing 3 bots mid-game; wants racing to feel present and more flexible. Built: lineups of 1–5 rivals (any skills incl. Mazer), gem-named rivals, HUD rank, rival notices, per-wave results strip, Last One Standing (endless, tiebreak time held then damage). User explicitly does NOT want a forecast for rivals. Agreed roadmap: next a real Race on a shared clock (bot build pacing), later ghost race, then Versus (sending enemies).

## Deck handheld layout (2026-12-03, TODO item 24)
User's Deck playtest: side panel only half fit (scroll needed touchscreen), UI small/soft at 130%. User wants no scrollbar and the PC layout untouched. Built Settings → Layout (Auto/Desktop/Handheld) with a two-page panel (Tower / Run, D-pad ←/→), 145% in-game size on handheld. Test on desktop with `FACET3D_DECK=1`. Shipped in v0.1.12; user playtested 2026-12-04 (20 waves): pages switch as expected, liked the layout, 145% big enough, no blur seen (likely not a real issue; Settings shows the drawing resolution if it returns).

## Playtest sign-offs + effects pass (2026-12-04, TODO items 24–25)
User signed off on all open playtests (forecast, achievements, race pacing, powers kept as a gold sink, 40-wave pacing). Dropped ghost race; leaderboards / Versus / anything multiplayer on hold. Next focus: visuals. Shipped v0.1.13 effects pass (bigger shots + halos/trails/muzzle flashes/per-style hits, thick lightning; gems less glow, tilted, glints, Radiant halo). Awaiting Deck playtest incl. frame rate. Remaining visual ideas: status effects on enemies, bigger forge/boss-death moments, coin pops/hit flash.
- 2026-12-05: user approved the shots/gems pass; round 2 (enemy status effects, boss-death, forge, coins) built in view.rs, uncommitted until asked.
- 2026-12-05: music now resumes per track (audio.rs left_off, symphonia-vorbis for seeking); uncommitted, awaiting playtest.
- 2026-12-05: released v0.1.14 (enemy status fx, boss/forge moments, coins, music resume). Awaiting playtest.
- 2026-12-06: v0.1.14 music bug (silent title, build music cut out): Bevy Loop + symphonia = silence; fixed with audio::Music self-looping source. Uncommitted until asked.
- 2026-12-06: released v0.1.15 (music loop fix). Awaiting playtest.
