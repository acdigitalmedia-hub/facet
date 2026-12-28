# Facet

An original 3D gem-themed maze-building tower defense, inspired by the classic
Warcraft III / StarCraft II custom-map genre. Built in Rust with the Bevy engine.

See the [project roadmap](docs/ROADMAP.md) for completed changes, current playtests and future modes.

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

**Run length** defaults to Classic at 20 waves. For a short game, choose **Blitz · 10**.
Start with 40 extra gold and a free gem quality level. Quality upgrades cost half as much,
rounded up. Fight the Juggernaut on wave 5 and the Hydra on wave 10. Blitz supports solo,
Showdown and Race, with its own records and medals.

**Ways to play:** choose one under **Play**. A new player gets a **Start Here** card on top.

- **Solo:** clear every wave on your own.
- **Boss Rush:** eight rounds to build with 350 extra gold, then the seven bosses one after another, with two rounds to build before each. On Nightmare the enemies have 20% less health than that difficulty usually gives them. It has its own records and medals.
- **Versus:** up to five bots on the same map and gems. Pick how to win: Showdown, Last One Standing or Race.
- **Expedition:** four maps in a row, carrying lives, gold and relics over.
- **Daily Challenge:** one set run a day, the same for everyone.
- **Puzzles:** one wave and five set gems, and Maze Trials.

Solo and Versus each remember their last map and settings. Everything optional (Draft, mutators,
a fixed seed) is under **More Options**, whose row always says what is on.

**Draft** is under More Options. Pick one of three gems for each of your five
placements with a click, `Tab` / `Shift+Tab` or `LB` / `RB`. Place the highlighted gem
to reveal the next three. After the last placement, keep, combine or forge as usual.
Each board sees the same gem types and quality rolls for a given wave and placement.
Quality upgrades change how those rolls translate into tiers. Draft has its own records.
The standard medal grid tracks runs with Draft off.

**Recipe tracking** works with either placement style. Open the Recipe Book with `B`
or `Select`, then pin one special. The side panel marks each ingredient as owned, placed
this round or still needed. Rings mark the matching towers and the Draft tray calls out
useful picks. A placed gem counts toward a recipe only if you use it before it turns to rock.

**Seeds and challenges** are entered under Play → Enter a Code, or More Options. Use the keypad,
type or paste a number to play your current setup with that seed. A complete F1 code
also sets the built-in map, difficulty, length, mutators, Draft, contest and rival lineup.
Try `F1-9427-0-0-10-0-1-0-1234` for a Normal Blitz Showdown on Crossroads with Draft and four
rivals. Review the settings and press Start Run. Random clears a fixed seed.

The results screen offers Same Seed and New Seed for ordinary runs. Copy challenge
shares the setup of a built-in map. Custom maps need the same map file and a numeric
seed. Daily challenges retain their own rules. Codes reproduce starting conditions
with the same game rules and balance files. They contain no player moves or saves.

**Rivals** play the same map and gem rolls on their own boards. Add up to five on the
Versus page. Click each name to change its skill. Clearing the final wave earns personal
credit. In solo it also wins the run. Against rivals, only outright first place wins the
match. Equal scores share a place. If everyone falls in a finite match, nobody wins.

**Showdown** ranks surviving boards by waves cleared, then lives left, then fewer emergency
powers, then faster combat. Take as long as you like to build. **Last One Standing** plays
into endless until one board remains. On wave 25 and every five waves after that, new
Last One Standing runs add 6% of base wave HP and 2% of base speed per stage (speed
capped at +10%). Escort groups grow from one to four enemies. Air waves keep flying
escorts. The Run panel shows the next increase.

Fallen boards rank by waves cleared, time survived
on the final wave and damage dealt. **Race** rewards the fastest finish. Your score is time building
at 1× plus time fighting in game seconds plus 5 seconds per life lost. Fast-forward
advances all boards together, so a 60-second wave counts for a minute even if you
watch it in under two seconds at 32×. No one waits for you. On each round,
the bots take human-like time to build (pausing stops the clock, but you can't build while
paused). Your place shows on the HUD, rivals' forges
and knockouts pop up on the right, and each wave ends with everyone's results.
The Versus page shows your clears, match wins and podiums. The head-to-head totals count each
opposing board you finished ahead of, even in a second-place finish. Each contest has
separate standings records for the selected map, difficulty, length and mutators.

**Longest Mazes** (on the Trophies page) keeps the longest path you've built on each map, with a picture,
and can use it as your plan.

**Trophies** include medals for clearing a standard run without mutators at each map, difficulty and run
length. Bronze requires a clear, silver requires at least half your lives and gold requires
a flawless defense. There are
61 achievements too, in three tiers (bronze, silver and rare gold, each with its own unlock
sound), some counted across all your runs. Both are on the title screen under **Trophies**.

The **Bestiary**, on the Trophies page and in the pause menu, shows every enemy you've met: what
it does, what works against it and how many you've defeated. An enemy you haven't faced yet is
introduced on the board before its wave.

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

**Planning a maze:** `J` (L3 on a controller, or Plan Your Maze in the pause menu) opens the planner.
Mark cells and see how long the enemies' path would be. The plan stays on the board as outlines to
build along, and each map keeps its own. The results screen can keep the maze you built as the plan.

**Misclicks:** turn on Settings → Click twice to place: the first click marks a cell, the second
places the gem there.

Difficulties: Normal, Hard, Nightmare; Endless after a win; a daily challenge (same gem rolls for
everyone that day) and run mutators under More Options. High Stakes is the one with a choice to make:
once a round you can gamble one new gem, which gains a quality half the time and otherwise cracks
into a rock. Enemies have 15% more HP in return.

Controls: click to place / select · `Tab`/`Shift+Tab` next / previous tower · `T` targeting · `K` keep · `C` combine · `F` forge a ready recipe · `U` quality · `X` remove rock ·
`L` upgrade special · `B` recipe book · `J` plan your maze · `1`/`2`/`3`/`4` speed (1×–8×) · `9`/`0` fast-forward (16×/32×) · `Space` pause · `M`/`N` music/sound ·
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

## Expedition

Select **Play → Expedition** for a solo run through four maps. Each
battle lasts five waves on Normal difficulty. Choose a path on the route screen.
Entering the first battle replaces any suspended run.

- A **Normal** battle awards 20 extra gold on clear. From the second battle on,
  choosing this path takes you to the shop before the fight.
- An **Elite** battle has 45% more enemy health than the normal path and awards
  85 extra gold on clear. The elite path skips the shop.
- The last stop always offers a shop. Defeat the **Hydra** on wave 5 of the
  final map. An escaped Hydra ends the expedition.

Each route shows the two enemy groups coming on wave 3. The seven stops on
the map draw different pairs from a seeded pool, so you can plan around the
mix before committing. On wave 5 of the first three battles, the **Juggernaut**
charges at half health. It moves 40% faster, loses four armor and becomes
vulnerable to slows. The **Hydra** releases two Hydralings at two-thirds health
and two more at one-third. It gains 30% speed at one-third health and splits
into another six Hydralings when killed.

You start with Blitz gold, gem quality and half-price quality upgrades. Lives,
gold, training and relics carry between maps. Towers, rocks and quality upgrades
bought on the board reset when you enter a new battle. At the shop, 30 gold
restores up to four lives, 65 gold permanently raises starting quality by one
level for the rest of this expedition, and 35 gold sharpens towers for 15% more
damage in the next battle. Training and sharpening are limited to once per shop.

Choose one of three relics after each of the first three victories.

| Relic | Effect |
| --- | --- |
| Jeweler’s Lens | Start each remaining battle one quality level higher. |
| Philosopher’s Purse | Earn 10% interest after each wave, capped at 20 gold. |
| Frozen Heart | Add 15 percentage points to tower slows, capped at 80%. |
| Twin Prism | On wave 3, keep the highest-tier unused gem too. Ties favor the first placed. |
| Dragon’s Eye | Deal 60% more tower damage to bosses. |
| Stonebreaker | Remove one rock free each wave. |
| Blood Diamond | Gain 30% tower damage and lose five maximum lives. |

Choose **Save & quit to title** at a stop, or use the pause menu during battle.
**Continue Run** restores the board or camp, including offers and purchases.
Expedition keeps separate records for clears, waves, lives and high score.
Runs saved before the new encounter and scoring rules use their original waves
and boss behavior. They still count toward clears, waves and lives.

### Expedition scoring

| Accomplishment | Points |
| --- | ---: |
| Clear a wave | 100 |
| Clear it without losing a life | +25 |
| Win an Elite battle | +150 |
| Win a battle without using powers on that board | +75 |
| Finish all four battles | +1,100 |
| Each life left after finishing all four battles | +10 |

A clear always beats an unfinished run. Build time and fast-forward speed have
no effect. After a win or loss, **Journey** summarizes all the boards you played
and **Score** lists each bonus. Select a map to review its waves, top tower,
relic, shop purchases and spending. The final board also lists individual tower
performance. On a controller, switch report tabs with `LB` and `RB` and scroll
with the right stick.

## Maze Trials

Under **Play**, **Puzzles**, **Maze Trials**: a small board, 12 to 21 rocks and no enemies. Build the
longest path you can. There is a new board every day at 00:00 UTC, the same for everyone, and twelve
that are always there. The game searches for a very good maze itself ("the builder's path"); bronze,
silver and gold need 45%, 70% and 88% of what it gained. The builder can be beaten. Once you have
gold you can look at its maze.

Click or drag to build, and start on a rock to take rocks back. **C** clears (and undoes that), **B**
brings back your best maze, **H** shows the builder's, **[** and **]** change the trial. On a
controller: hold **A** and move, **X**, **Y**, **L3**, **LB** and **RB**.

## Puzzles and replays

Puzzles are under **Play**, their editor under **Create** and replays under **Trophies**.
**This Week's** rotates through eight
one-wave puzzles on Mondays at 00:00 UTC. Pick any of them under **All Puzzles**.
You start with two towers, three rocks, an ordered hand of five gems and one life.
Place all five, then keep, combine or forge. Spend carefully. Kills pay no gold.
**Retry** restores the exact starting board. Your best clear keeps the most gold.

**Edit copy** changes the built-in maze, wave, starting gold, gem quality and
the five gems. Select a gem to cycle its type. Use **Playtest** before sharing.
The editor checks settings and space for the hand. A custom challenge can still
be impossible. **Copy puzzle** copies a P1 code. To try one, paste
`P1-0-5-60-1-0-1-0-2-4` into the import box, choose **Import**, then **Playtest**.

**Replays** keeps a local best for each combination of built-in map, difficulty,
length, mutators, Draft and mode. Solo and Showdown favor lives left, fewer
powers, then faster combat. Race uses the penalized finish time. When nobody
clears, surviving more waves wins, then time on the last wave and damage.
Daily runs, custom maps and optional Endless continuations are excluded.

- **Watch** plays the recorded board. Pause or change speed as usual. Playback
  stops if a decision fails or a wave ends with different results.
- **Challenge ghost** starts a scored run on the same seed with the same rules
  and rival lineup. Compare your results after each wave. Finish a suspended
  run first. Watching and puzzle play leave a suspended run available.
- **Copy replay** on results or in the library copies R1 text. Send the entire
  text to a friend to paste into **Import**. Replays contain the F1 setup,
  timed decisions and per-wave stats. They require compatible rules and data.
  Local bests live in `replays-r1.json` alongside your save.

Scroll down on results for wave-by-wave lives, damage and spending. Each column
uses its own scale. Surviving towers show kills, effective damage, share of run
damage and DPS averaged across all combat time. Damage from consumed towers
still counts toward the total.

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
(skip the title), `FACET3D_WAVE=n` (bot fast-forwards to wave n; `FACET3D_INTO=1` stops mid-wave, `FACET3D_PLACE=n` places n gems; `FACET3D_BOT=s` lets the bot play on in front of you, one decision every s seconds),
`FACET3D_DRAFT=1`, `FACET3D_SEED=9427`, `FACET3D_PIN=0` (zero-based recipe), 
`FACET3D_MUT=highstakes,horde` (turn mutators on), `FACET3D_PLAN=1` (with `FACET3D_WAVE`: this map gets a bot's maze as its plan; `2` also opens the planner), `FACET3D_MAZES=n` (open Longest Mazes, with a bot's maze on the first n maps), `FACET3D_TRIAL=n` (play Maze Trial n, 0 is today's; with `FACET3D_TRIAL_FILL=1` the builder's maze is on it), `FACET3D_BOOK=1`, `FACET3D_TROPHIES=1` (open the Trophies page), `FACET3D_BESTIARY=n` (open the Bestiary on enemy n), `FACET3D_PORTRAITS=folder` (photograph every enemy; `scripts/portraits.py` uses it), `FACET3D_MENU=play|solo|versus|rush|options|code|create` (open that title page), `FACET3D_FOCUS=diff|length|contest` (focus that setup row; use with `FACET3D_MENU=versus FACET3D_PAD=1`), `FACET3D_XMENU=1` (open the controller's X menu),
`FACET3D_RACE=expert,mazer` (race those rivals; `FACET3D_MODE=last|race` for Last One Standing or a timed Race), `FACET3D_TOAST=id,id` (preview achievement notices), `FACET3D_EDITOR=1`, `FACET_ASSETS=path` (assets folder),
`FACET3D_SIZE=1280x800` (window size), `FACET3D_DECK=1` (imitate the Steam Deck: 1280x800 at one pixel per point, windowed, handheld layout), `FACET3D_SELECT=gem|special` (select the strongest built tower of that kind), `FACET3D_SETTINGS=1` (open Settings), `FACET3D_UISCALE=1.3`, `FACET3D_QUALITY=low|medium|high` (graphics quality), `FACET3D_PADLOG=1` (print controller buttons), `FACET3D_FAKE_VERSION=0.0.1` (pretend to be old, to test
updating; `FACET3D_UPDATE=1` also installs without asking), `FACET3D_NOUPDATE=1` (skip the check), `FACET3D_RUNSAVE=1` (debug runs normally leave the saved
run alone; this lets them save and load it), `FACET3D_RESUME=1` (continue the saved run at once), `FACET3D_UPDATE_API=url` (read the release JSON from elsewhere), `FACET3D_PAD=1` (controller hints
without a controller), `FACET3D_NOUI=1` (hide the interface), `FACET3D_SHOT=out.png` (save a
screenshot of the game window after `FACET3D_SHOT_AT` seconds, default 6, then quit), `FACET3D_LINEUP=1`
(with `FACET3D_PLAY`: build every special tower on the board, at levels 1 to 5 in turn; `2` builds two of each, the second with 300 kills; `9` every gem at every quality; `10` to `15` one gem, Ruby to Diamond, at its five qualities; `20` to `25` the same beside the first stretch of road (`26` Rubies and Sapphires); `30` thirty gems and two of each special tower, for timing (`31` with enemies that stand among them and hardly die); `40` and up five of one special tower beside the road (and enemies that hardly die), in the order of `balance.json`), `FACET3D_SPEED=32` (start at that game speed), `FACET3D_MOMENTS=1` (with `FACET3D_PLAY`: play the big moments every two seconds, on the towers and in the middle of the board; `2` only the powers' looks on enemies), `FACET3D_STATES=n` (with `FACET3D_PLAY`, `FACET3D_WAVE` and `FACET3D_INTO`: show enemy n of `balance.json` in every state side by side: slowed, poisoned, shredded, shielded, hidden and so on; `FACET3D_FACING=1` turns them away), `FACET3D_SHOTS=1` (with `FACET3D_PLAY`: hold every tower's shot and hit in place on the board), `FACET3D_FRAMES=1`
(time frames without vsync for six seconds, print the typical one and the slowest 1%, then quit).

## Map editor

Title screen → **Create → Map Editor**. Paint walls (cliffs or water), place and reorder checkpoints, pick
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

Creature models by Quaternius, sound effects cut from recordings by rubberduck, the Versilian
Community Sample Library and others; the orchestral soundtrack was written for the game and is played
by the recorded instruments of VSCO 2 Community Edition (all CC0). The Classic soundtrack was made for
the game with an AI music generator.
Fonts: Cinzel and Liberation Sans (SIL Open Font License). Details in `assets/CREDITS.md`.
