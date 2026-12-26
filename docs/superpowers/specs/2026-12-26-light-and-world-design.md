# Light and world: design

Part 1 of 5 of the visual and sound upgrade (then: special towers, gems and effects, enemies, sound).
Status: approved and built on 2026-12-26; awaiting Austin's playtest on PC and Deck.

## Why

Austin wants Facet to look better and move past its plain low-poly look, without becoming a different
game and without paid assets. Problems seen on the eight built-in maps (2026-12-26):

- The sun is behind the board on every theme, so the camera sees the shaded side of everything and
  enemies look nearly black. The ash maps are worst.
- The land stops 16 units past the board. On a 5120×1440 screen, flat colour fills the rest.
- The marsh mist shows as see-through discs with hard edges.
- The board is a large plain surface, and lakes are flat blue squares.

## Style (chosen by Austin from a test corner)

Polished low-poly: broad facets with soft, slightly brighter edges; brush-painted grass, dirt and stone;
worn roads with ragged edges. Gems stay the sharpest, most colourful things on the board.

## What changes

1. **Sun and brightness, all five themes.** The sun comes from the side and slightly towards the
   camera. Each theme keeps its mood. Ash gets a brighter cool fill so enemies read against dark
   ground. The slow shift to evening stays, but the last wave must be as readable as the first.
2. **Ground.** Painted textures for each theme: grass, leaf litter, cracked ash, mud, snow. The
   contrast is stronger than in the test corner, because the ground still looked plain from normal
   play distance. Grass, flowers and pebbles grow in drifts (embers on ash, drifts on snow).
3. **Rocks, cliffs, trees and bushes** in the new style, including the rocks of the maze.
4. **Edge of the world.** Land continues as hills that fade into mist, so no camera angle the game
   allows shows an edge, at 16:10, 16:9 or 32:9. Far land is cheap: no small props or shadows.
5. **Mist.** Soft-edged drifting banks replace the marsh discs, thin enough to see enemies through.
6. **Water.** Rounded banks, shallow-to-deep colour, a pale shoreline and slow ripples. Only the look
   is rounded: which cells block building does not change.
7. **Soft shading where objects meet the ground**, at a cheaper setting than in the test (see Speed).

The test corner's new gem facets, Stormheart and enemy colours are not in this part. They come in
parts 2 to 4.

## Must not change

- Rules, balance, map layouts, routes, saves, replays, bots and music.
- Readability: the build grid, path dots, range rings and tower colour discs stay as clear as now.
- Custom maps (15 to 51 cells a side) and the map editor get the same look with no edits needed.

## Speed

Measured at 5120×1440 on Austin's PC (RTX 5070 Laptop), High, wave 16 on Crossroads, one run each:

| | Typical frame | Slowest 1% |
|---|---|---|
| Old look | 3.9 ms | 5.4 ms |
| Test corner's look | 5.7 ms | 7.3 ms |
| Same, without soft shading | 4.2 ms | 6.4 ms |

An emptier close-up corner view had slowest frames of 17 ms with the new look (15 ms with the old).
Find out why and fix it.

- Limit at 5120×1440, on every map in wave 16: slowest 1% under 16.7 ms, and a typical frame at most
  1 ms above the old look. Whatever goes over is made cheaper or taken out.
- High has everything. Medium drops the soft shading. Low also drops the small ground plants.
- Handheld mode leaves the soft shading out, even on High, until it has been timed on the Deck.

### Result (2026-12-26)

Virtual 5120×1440 screen on the same PC (the ultrawide was not connected), High, wave 16, one run
each, typical frame / slowest 1% in ms:

| Map | Old | New |
|---|---|---|
| Crossroads | 5.37 / 8.63 | 6.12 / 10.34 |
| The Coil | 5.35 / 8.85 | 6.17 / 10.24 |
| Hourglass | 5.23 / 8.45 | 5.57 / 9.25 |
| Shattered Lakes | 5.49 / 8.82 | 6.11 / 10.27 |
| Serpent Pass | 5.61 / 9.17 | 6.28 / 10.42 |
| Riverbend | 5.41 / 8.66 | 6.34 / 10.36 |
| The Crucible | 5.29 / 8.54 | 5.62 / 9.39 |
| Frozen Crossing | 5.35 / 8.45 | 5.65 / 9.34 |

- **Soft shading was taken out.** It cost 1.3 ms and broke the limit; its lightest setting saved only
  0.1 ms. Soft dark patches under rocks and towers replace it, at every quality level and on the
  Deck. So Medium now differs from High only in edge smoothing and weather, as before.
- High on a desktop smooths edges with SMAA instead of 4× multisampling (0.4 ms cheaper). A handheld
  keeps multisampling.
- The 17 ms frames of the corner view did not show up in the real game (slowest 1%: 9.9 ms).
- The nearest far trees do cast shadows; without them they seemed to float. It cost nothing measurable.
- Not measured: the Steam Deck.

## Approaches considered

- **A. Polished low-poly, built in code (chosen).** Free, consistent, and light enough for the Deck.
- **B. Fully painted fantasy style.** Needs sculpted models. Without them it would be a mix of styles.
- **Realistic.** Clashes with the cartoon monsters and is heavy on the Deck.

## How we'll know it's done

- Before and after pictures of all eight maps from the same cameras, plus an ultrawide and a
  Deck-sized one, checked for holes, floating props, visible edges and unreadable enemies.
- An automatic check that every generated solid is closed. The test corner's gems had a missing facet,
  and this check catches that.
- All existing tests pass, and the frame limit above holds.
- Austin plays it on the PC and the Deck.

## Left to the builder

Exact colours, texture sizes, plant density, the mist and water techniques, and file layout. The test
corner is saved beside this file as `2026-12-26-test-corner.patch`, for reference only: it is throwaway
code, not something to merge.
