# Menus: pick how to play first, then only the settings that matter

Status: approved on 2026-12-26 and built. Waits for a playtest.

## Why

Facet grew many modes, maps, bots and mutators. The menus list them side by side, so it isn't clear what
everything is, least of all to a new player. Checked on 2026-12-26 at PC and Steam Deck size:

- The title screen has up to 10 equal entries mixing modes, tools and settings. Expedition and
  Puzzles & Replays say nothing about themselves.
- New Run asks for map, difficulty, length, rivals, contest, mutators, Draft and seed on one page.
- Race and Last One Standing can't be picked until a rival is added. Draft is a button beside Back.
- The chosen map is forgotten: every session starts on Crossroads.

## Goals

1. A new player can tell what each mode is, and starts a sensible first game with two presses.
2. Each page shows only what applies to the mode picked.
3. Replaying the last setup stays quick: Play, the mode, Start.

Not goals: new modes, new rules, balance, a tutorial, changes to the in-game screens.
It fails if any combination possible today can't be started any more, or if records, saved runs or codes break.

## Approaches

1. **Mode first, then its settings (picked).** One more step than today, but each step is one clear question.
2. **One page with the rare settings folded away.** Smallest change, but modes stay hidden as settings.
3. **A step-by-step wizard.** Clearest once, tedious on every run after that.

## The pages

**Title.** Continue (with a saved run), Play, Trophies, Create, Settings, How to Play, Quit. Play, Trophies
and Create each have a line saying what is inside.

**Play.** A card per mode with one sentence on what it is and a line on where you stand:

| Card | What it says | Pressing it |
|---|---|---|
| Solo | Clear every wave on your own | setup, with your last solo choices |
| Versus | Compete against bots on the same map and gems | setup, with your last versus choices |
| Expedition | Four maps in a row, keeping lives, gold and relics | the Expedition page, as today |
| Daily Challenge | One fixed challenge a day, the same for everyone | starts today's challenge |
| Puzzles | One wave, a set hand of gems. Stop every enemy | the puzzles |

- **Start here:** until a run is on record, a wide card on top starts Crossroads, Normal, 20 waves with
  no extras straight away. It has the controller focus.
- **Enter a code:** opens the seed and challenge window. A challenge opens Solo or Versus, whichever it
  is for, filled in. A plain number opens Solo with that seed.
- With a saved run, a line says that starting something else ends it. Puzzles don't end it.

**Setup.** Titled Solo or Versus. Both: map, difficulty, length. Versus adds How to Win (Showdown, Last
One Standing, Race, one sentence each) and Rivals, one to five. Then More Options, the summary, the record
for exactly these choices, Back and Start. Start has the controller focus.

**More Options.** Closed by default. Its row lists what is on ("2 on: Draft, Horde"), or "None on". It
opens a window with Draft, the six mutators and the seed, each with its explanation always visible (a
controller can't hover), and a button that turns everything off.

**Create.** Map Editor and Puzzle Editor, a line on each.

**Trophies.** As today plus a Replays button. Back from replays returns to Trophies.

Back (`Esc`, controller `B`) always goes up one page, never straight to the title from two pages down.

## Memory

- Solo and Versus each remember map, difficulty, length, Draft, mutators, and Versus its rivals and how to win.
- Old saves: today's single setup fills both. Solo drops the rivals. Versus gets one Amateur if there were none.
- Maps are remembered by name. If a custom map is gone, the setup opens on the first map.
- A seed lasts for one visit: going back to Play clears it.

## Constraints

Mouse, keyboard and controller. Fits 1280x800 at the Deck's menu size (up to 130%) without scrolling.
Same style as today's menus. Records keys, F1 / P1 / R1 codes and saved runs unchanged. English only.

## My calls (not discussed)

- "Finished a run" means any run on record. Leaving one early after its first wave counts.
- A new Versus setup starts with one Amateur.
- Fixed seed, Draft and each mutator count as one extra each.
- Puzzle and replay codes can still be pasted on the pages for puzzles, the puzzle editor and replays.
