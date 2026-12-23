# Facet

An original 3D gem-themed maze-building tower defense, inspired by the classic
Warcraft III / StarCraft II custom-map genre. Built in Rust with the Bevy engine.

## Play

Download a release from the GitHub **Releases** page:

- **Linux:** `Facet-x86_64.AppImage` – make it executable
  (`chmod +x Facet-*.AppImage`, or Properties → "Allow executing") and run it.
- **Windows:** unzip `Facet-windows.zip` and run `Facet.exe` (keep the `assets`
  folder next to it).

- **Steam Deck:** see [Steam Deck](#steam-deck) below.

**Updates:** the game checks GitHub for a new release when it starts. If there is one, the
title screen offers to download and install it (the AppImage replaces itself; on Windows the
files are swapped and the old ones cleaned up next start), then restart. Your saves are kept.
Turn it off under Settings → Check for updates.

Saves, settings and your own maps live in `~/.local/share/facet/` on Linux and
`%APPDATA%\facet\` on Windows.

## How to play

The in-game **How to Play** page (title screen, or `Esc` → How to Play) explains everything. In short:

- **Build:** each round you place 5 random gems. Every gem is also a wall, so use them to stretch
  the enemies' path through the checkpoints (Start → 1 → 2 → … → Exit).
- **Choose:** **Keep** one of the new gems; the rest turn to rock. Two matching gems **Combine**
  into a better one, and recipes of 3 specific gems forge **special towers** (Recipe Book, `B`).
- **Wave:** enemies walk your maze. Flyers ignore it; bosses every 5 waves have abilities; some
  enemies are invisible, heal, shield, sprint or split.
- **Gold:** raise gem quality, upgrade specials, or remove rocks to rework the maze.

**Saved runs:** leaving a run (Save & Quit, closing the window) saves it, and so does the start
of every round. Next time the title screen asks whether to continue it.

**Racing:** on the New Run page, add up to five rivals (Amateur, Proficient, Expert or Mazer;
click a rival to change its skill). They play the same map and gems on their own boards, wave
for wave with you. **Showdown**: most lives left after the run's waves wins. **Last One
Standing**: everyone plays on into endless, and the last board left wins (boards that fall on
the same wave are split by who held it longer). **Race**: the lowest time wins. Your score is time building
at 1× plus time fighting in game seconds plus 5 seconds per life lost. Fast-forward
advances all boards together, so a 60-second wave counts for a minute even if you
watch it in under two seconds at 32×. No one waits for you. On each round,
the bots take human-like time to build (pausing stops the clock, but you can't build while
paused). Your place shows on the HUD, rivals' forges
and knockouts pop up on the right, and each wave ends with everyone's results.
Each lineup keeps its own record per map, difficulty and contest: the New Run page shows your
wins against each rival skill ("vs Amateur 2 of 3 · Expert 1 of 4"), and a win on the results
screen credits the skills you beat.

**Trophies:** winning a run without mutators earns a medal for that map, difficulty and run
length (bronze: a win, silver: half your lives or more left, gold: no lives lost). There are
54 achievements too, in three tiers (bronze, silver and rare gold, each with its own unlock
sound), some counted across all your runs. Both are on the title screen under **Trophies**.

**Spending gold:** besides gem quality, select a gem from an earlier round and **Refine** it
one quality up where it stands, or level up a special tower; levels 4 and 5 are **Mastery**,
dearer and adding a little less each (`L` / controller `X`, or the button in the side panel).
**Recut** takes a gem one quality down (25 gold, `Shift+L`, or `X` then pick), for recipes
that need a low quality once those stop turning up; the game points out recipes a recut away.

**Emergency powers** cost gold and can each be used once per wave. Starfall strikes a
crowd near the gate and deals at most 30% of a boss’s maximum health. Frost halves the
speed of susceptible enemies already on the board for six seconds. Revealing Light shows
invisible enemies, and Skyhook slows flyers and doubles the damage they take. Use keys
`5`–`8`, the bottom bar or controller `Y`. By default the powers menu slows every board
to 1× until you close it. You can switch this off in Settings.

**Special towers ready** appears above the side panel's scrolling content whenever
you can forge a special. Tap a name to preview it before confirming. Pink outlines
mark eligible gems in the tray. On a controller, Y jumps to an ingredient and X
opens its actions.

**Planning** gets easier when you select a fresh gem. The Tower panel and controller
`X` menu compare the next wave for Keep, Combine and available recipes that start the
wave. While building, the X menu previews affordable upgrades, refining, recutting
and rock removal using your current towers, before any new gem is kept.
Mixed waves show counts and stats per enemy type. Advice focuses on the type
predicted to cost the most lives. During placement, the tooltip counts road cells
within a reference range of four.
After enemies escape, the Run panel reports their health and time without a hit.
An orange line highlights the last gap in coverage for the costliest enemy type until
you place another gem.

**Targeting:** select a tower to set what it shoots at: First, Last, Strongest or Weakest.

**Misclicks:** turn on Settings → Click twice to place: the first click marks a cell, the second
places the gem there.

Difficulties: Normal, Hard, Nightmare; Endless after a win; a daily challenge (same gem rolls for
everyone that day) and run mutators on the title screen.

Controls: click to place / select · `Tab`/`Shift+Tab` next / previous tower · `T` targeting · `K` keep · `C` combine · `F` forge a ready recipe · `U` quality · `X` remove rock ·
`L` upgrade special · `B` recipe book · `1`/`2`/`3`/`4` speed (1×–8×) · `9`/`0` fast-forward (16×/32×) · `Space` pause · `M`/`N` music/sound ·
`WASD` or arrows pan · `Q`/`E` or right-drag rotate · scroll zoom · middle-drag pan ·
`Home` reset view · `V` top-down view · `F11` fullscreen · `Esc` menu.

Controller (Xbox, PlayStation or Steam Deck): left stick moves a cursor over the board ·
`A` place / select · `B` deselect / back · `X` a menu of everything for the tower or rock under
the cursor (keep, combine, forge, upgrade, refine, recut, targeting, remove), so no single press
spends gold or ends a round · `Y` emergency powers during a wave, otherwise go to the next ready
recipe or affordable upgrade (it only moves the cursor) · `LB`/`RB` jump between towers (the new
gems while choosing) · `LT`/`RT` game speed (1×–32×) · D-pad ↑ gem quality, ↓ pause, ←/→ watch rivals (handheld layout: side panel page) ·
right stick turns (left/right) and zooms (up/down) · `R3` top-down view and back · `L3` watch
rivals · `Start` menu · `Select` recipe book. In menus the
stick or D-pad moves the highlight, `A` chooses, `B` goes back. Touching the mouse or trackpad
switches the on-screen hints back to keyboard and mouse.

## Steam Deck

1. In Desktop Mode, download the AppImage (e.g. into `~/Applications`). Right-click it →
   Properties → Permissions → tick "Is executable".
2. Open Steam → **Games → Add a Non-Steam Game to My Library…** → **Browse…**, set the file type
   to "All Files", pick the AppImage and click **Add Selected Programs**.
3. Optional artwork: `packaging/steam/` has a library capsule (`capsule.png`, 600×900), a wide
   capsule (`capsule_wide.png`), a hero banner (`hero.png`) and a logo (`logo.png`). In the Steam
   library, right-click Facet → **Manage → Set custom artwork** for the capsules; right-click the
   banner on its page for the hero and logo.
4. Back in Game Mode, launch Facet from the library. It starts fullscreen on the Deck. Steam's
   default gamepad layout works as is; the right trackpad acts as a mouse.
5. On the Deck the game uses the **handheld layout** (Settings → Layout: Auto): the side panel
   shows Tower (selected tower and recipes), Run (gem quality and waves), or Rivals
   (full standings and wave results when racing). Use D-pad left or right, or tap a tab.
   Live rankings and lives also stay above the board. Tap a rival there to watch them.
   Interface size defaults to 115% on handhelds. Manual choices up to 145% are saved
   separately from Auto (menus stop at 130%). Settings shows the
   size the game draws at; on the Deck it should read 1280×800.

The Deck's own performance menu (… button → battery icon) can cap the frame rate to save battery;
the Low and Medium graphics settings also help.

## Build from source

Needs Rust (stable) and, on Linux, the ALSA and udev development packages
(Fedora: `sudo dnf install alsa-lib-devel systemd-devel`; Ubuntu: `sudo apt install libasound2-dev libudev-dev`).

    cargo run --release

`scripts/install-desktop.sh` builds it and adds a "Facet" launcher to your app menu
(`--remove` to take it out). `scripts/build-appimage.sh` builds `dist/Facet-x86_64.AppImage`.

### Layout

- `src/` – the Bevy client: 3D scene (`view.rs`, `terrain.rs`, `mesh.rs`, `env.rs`, `atmosphere.rs`,
  `creatures.rs`), egui interface (`ui.rs`, `menus.rs`, `editor.rs`), controller (`pad.rs`, `nav.rs`),
  audio (`audio.rs`).
- `core/` – the game rules (data, pathfinding, simulation, saves, the test bot). No graphics.
- `data/` – `balance.json` (all numbers: gems, odds, waves, recipes) and `maps.json` (built-in maps).
  Both are built into the game; when run from the project folder the files are read at startup,
  so edits apply on relaunch without recompiling.
- `assets/` – creature models, sound effects, music and fonts (see `assets/CREDITS.md`).
- `packaging/` – icon, desktop entry and Steam library artwork. `.github/workflows/release.yml` – release builds.

### Tests and balance

    cargo test --release -p facet-core -- --nocapture

runs the rules tests and a headless bot through 6 games as a balance check
(`MAP=n`, `DIFF=0|1|2`, `TRACE=1`, `ENDLESS=1`).

Debug helpers (debug runs never write records): `FACET3D_MAP=n`, `FACET3D_PLAY=difficulty`
(skip the title), `FACET3D_WAVE=n` (bot fast-forwards to wave n; `FACET3D_INTO=1` stops mid-wave, `FACET3D_PLACE=n` places n gems),
`FACET3D_BOOK=1`, `FACET3D_TROPHIES=1` (open the Trophies page), `FACET3D_NEWRUN=1` (open the New Run page), `FACET3D_FOCUS=diff|length|contest` (focus that New Run row; use with `FACET3D_NEWRUN=1 FACET3D_PAD=1`), `FACET3D_XMENU=1` (open the controller's X menu),
`FACET3D_RACE=expert,mazer` (race those rivals; `FACET3D_MODE=last|race` for Last One Standing or a timed Race), `FACET3D_TOAST=id,id` (preview achievement notices), `FACET3D_EDITOR=1`, `FACET_ASSETS=path` (assets folder),
`FACET3D_SIZE=1280x800` (window size), `FACET3D_DECK=1` (imitate the Steam Deck: 1280x800 at one pixel per point, windowed, handheld layout), `FACET3D_SELECT=gem|special` (select the strongest built tower of that kind), `FACET3D_SETTINGS=1` (open Settings), `FACET3D_UISCALE=1.3`, `FACET3D_PADLOG=1` (print controller buttons), `FACET3D_FAKE_VERSION=0.0.1` (pretend to be old, to test
updating; `FACET3D_UPDATE=1` also installs without asking), `FACET3D_NOUPDATE=1` (skip the check), `FACET3D_RUNSAVE=1` (debug runs normally leave the saved
run alone; this lets them save and load it), `FACET3D_RESUME=1` (continue the saved run at once), `FACET3D_UPDATE_API=url` (read the release JSON from elsewhere), `FACET3D_PAD=1` (controller hints
without a controller), `FACET3D_NOUI=1` (hide the interface), `FACET3D_SHOT=out.png` (save a
screenshot of the game window after `FACET3D_SHOT_AT` seconds, default 6, then quit).

## Map editor

Title screen → **Map Editor**. Paint walls (cliffs or water), place and reorder checkpoints, pick
the setting and size, and watch the enemy route update live. **Playtest** plays it without saving.
**Save** stores your maps in the user folder (`maps.json`, previous version kept as `maps.json.bak`).
Your maps never appear in the daily challenge.

Built-in maps can be opened and saved as your own copy under a new name. When the game runs from
the project folder (`cargo run`, or the `install-desktop.sh` launcher) the editor can also change
the built-in maps themselves, writing `data/maps.json`.

## Releases

Bump `version` in `Cargo.toml`, commit, then tag and push:

    git tag v0.1.0 && git push origin v0.1.0

Write the release notes in the GitHub release afterwards if you like: the game's update box
shows them under "What's new". GitHub Actions builds the AppImage (on Ubuntu 22.04, so it runs on older distros too) and the
Windows zip, plus a `SHA256SUMS` file the updater checks downloads against, and attaches them
to a new release. The workflow can also be run by hand from the
Actions tab to get test builds without a release.

## Credits

Creature models by Quaternius, sound effects by Kenney, classic soundtrack by Juhani Junkala (all CC0); the new
soundtrack was made for the game.
Fonts: Cinzel and Liberation Sans (SIL Open Font License). Details in `assets/CREDITS.md`.
