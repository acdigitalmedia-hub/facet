# Enemies (part 4 of 5): creatures that stand out, and show what is happening to them

Status: approved on 2026-12-26. Flyers first, with pictures.

## Why

Checked on 2026-12-26 with all 33 enemies in a row on five kinds of map, and in fights:

- **Too dark.** The creatures' colour sheets were painted for a brighter light than ours. Flyers and
  Ninjas are nearly black, Runners and Menders dark brown, Armored a dull red. From behind and above,
  which is how you mostly see them, many are one dark lump.
- **Lost against the ground.** The green ones (Brutes, Warded, Slimes, Leviathan) sink into grass and
  marsh, the bats into ash, the grey and pale ones into rock and snow.
- **Elites look like ordinary enemies.** An Ironclad is the Armored crab, slightly larger, in the same
  colours; only a thin ring and a few cubes tell you. Same for the other four.
- **Status is hard to read.** Slowed, poisoned, warded and healing enemies all get thin rings at their
  feet, told apart by colour alone, plus small cubes and balls. Shields are a barely visible ball, and
  a hidden enemy is a grey egg. These are the last plain balls and cubes in a fight.

## Goals

1. You see every enemy at once, on every map, from the play distance and from behind.
2. You can tell what is happening to an enemy by looking at its body, without relying on colour alone.
3. An elite is a surprise, not a slightly bigger copy.
4. The gems stay the brightest things on the board.

## New colours

Each creature keeps its shape, face and character. Its colour sheet is repainted by a script: brighter
and richer, lighter on top and deeper at the foot, brush strokes kept. Those that were nearly black or
sink into the ground also change colour:

| Enemy | Today | New |
|---|---|---|
| Flyers | near-black bat | dusk-blue bat, pale belly, sky-blue wings |
| Ninjas | black | indigo with a bright red scarf and belt |
| Runners | dark brown | warm fox-orange, cream chest |
| Menders | dark brown tree | light bark with glowing leaf-green buds |
| Brutes | green | turquoise with ivory horns |
| Warded | dark green cactus | mint green with gold spines |
| Slimes, Slimelets | dark green | bright lime with a lighter crown |
| Leviathan | dark green | deep-sea blue with amber eyes |
| Shades, Phantoms | bone / black | pale lilac bone with violet glowing eyes |
| All others | their colour today | the same colour, brighter and cleaner |

A thin rim of light along the edge lifts each one off the ground. Bosses get a slightly stronger one.
The death cloud and other effects use the creature's real colour from now on.

## Elites

The same creatures in armour of their own: dark metal and glowing markings, painted on a second sheet.

| Elite | Look |
|---|---|
| Dread Guardians | black and gold, golden eyes |
| Hellions | charred black with glowing lava cracks |
| Archmenders | silver bark, bright green light in the hollows |
| Ironclads | polished steel plates with ice-blue seams |
| Elder Shades | violet glass skull, burning violet eyes |

The slowly turning crown at their feet stays, drawn with the soft shapes; the cubes go.

## What is happening to it

Shown on the body, each with its own place and shape so it reads without colour:

| State | On the creature | Around it |
|---|---|---|
| Slowed | White frost creeps down from the top | A few snowflakes; frost under its feet (replaces the ring) |
| Poisoned | Wet green creeps up from the feet | Bubbles rise |
| Armour shredded | Glowing orange cracks in the middle | A chip flies off now and then |
| Hit | The whole body flashes lighter for an instant (with today's squash) | the hit itself (part 3) |
| Shielded | | A clear bubble, bright at its edge; it cracks as it weakens and bursts when it breaks |
| Hidden | | Its own outline, faint and rippling, instead of the grey egg |
| Revealed | Its colours, a little see-through | |
| Warded | | Three small golden shields that circle it |
| Healing others | | A soft green ring that spreads to its real reach |
| Rallying | | The same in orange |
| Sprinting | | Streaks of wind behind it |

Several at once must stay readable: frost, poison and cracks each have their own third of the body.

## Rules

- Nothing round an enemy hides its face or its health bar. Health bars stay as they are.
- A hidden enemy shows no more than it does today: where it is, not how healthy it is.
- With "Fewer particles", on Low, or at 4× speed and faster: the marks on the body, the shield and the
  rings that show a reach stay; snowflakes, bubbles, chips and streaks go.

## Approaches considered

- **A. Only repaint the sheets.** Fixes the darkness at no cost, but status would still need rings.
- **B. Repaint the sheets, and one small creature shader (recommended).** The shader adds the rim, the
  frost, poison, cracks and flash on the body, and the elites' glow. All enemies of a kind share one
  material, as the gems do, so it costs little. It is tried on one creature first; if it is too slow on
  some machine, that machine gets A with today's rings in the new soft shapes.
- **C. New models.** Dozens of animated creatures without paid tools would take far longer and would
  likely look worse than these.

## Must not change

- Rules, balance, saves, replays, bots: speed, size, health, what is hidden from whom and when.
- The models, their size and their animations; health bars; enemy names and order of waves.
- Sounds (part 5).

## Speed

- At 5120×1440, High, wave 16 with 64 towers firing: typical frame at most 0.5 ms above today, slowest
  1% under 16.7 ms, at normal speed and at 32×. Also timed with a wave of 24 enemies, all of them
  slowed, poisoned and shredded.
- The Deck still has to be timed.

## Order

1. **Flyers** in their new colours with the rim, and every state above shown on them. **Austin sees
   pictures beside today's before the rest is built.**
2. The other enemies, on all five kinds of map.
3. The five elites.
4. The bubble, hidden enemies, rings and streaks, with real waves.

## Done when

- Pictures beside today's: all 33 enemies, front and back, on five kinds of map; each state alone and
  three at once.
- Measured on every kind of map, seen from behind as well: each body differs clearly from the ground
  and the road (a colour difference of at least 25; a Warded on grass has about 9 today, a Flyer on
  ash about 15). Where the ground is almost the same colour, the rim must reach it instead.
- Automatic checks: every enemy has its sheet, no elite shares one with its ordinary kind, and every
  state the game reports has a look.
- Existing tests pass and the speed limits hold.
- Austin has played with it.

## Left to the builder

Exact shades, how frost and cracks are drawn, timing, and how the code is split up.
