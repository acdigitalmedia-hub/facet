# Gems and effects (part 3 of 5): cut stones that sparkle, and shots you can read

Status: approved on 2026-12-26 (gem pictures included). Ruby first, with pictures.

## Why

The game is about gems, and they are now the plainest thing on the board. Checked on 2026-12-26 with
all six gems at all five qualities side by side, and in a fight:

- Gems look like matte plastic. Their facets are there but barely differ in brightness, so from the
  play distance each is one flat blob of colour.
- Quality hardly shows. Rough to Radiant is the same stone, larger.
- Effects are made of plain balls and cubes with hard edges. Kill smoke is a grey disc that hides the
  enemies, a muzzle flash is a flat disc wider than the tower's base, and a sparkle is two white sticks.
- Shots are hard to follow from the play distance, and special towers fire from the middle of their
  base whatever they look like.

## Goals

1. Gems are the sharpest, brightest things on the board, and glitter as they turn.
2. You can tell a gem's kind by its shape and its quality by its cut, not only by colour and size.
3. You can see what each shot does (burn, chill, poison, chain, pierce, crit) without reading.
4. Effects never hide an enemy.

## Gems

**Look.** Each facet catches the light separately: some nearly white, some mid, some deep and dark,
changing as the stone turns. Deep, rich body colour, darker at the edges, with a glimpse of the far
facets through the front ones. Diamond adds small flashes of rainbow.

**Kind (the outline, kept as today):** Ruby cushion, Sapphire oval, Emerald long step cut, Topaz pear,
Amethyst crystal cluster, Diamond round brilliant.

**Quality (new).** The size steps and the coloured metal rims stay as they are.

| Quality | Cut |
|---|---|
| Rough | An uncut stone: lumpy, frosted, a crust of grey rock at the foot, one polished window |
| Cut | The outline appears, with a few large facets |
| Faceted | The full outline and about twice the facets |
| Brilliant | The full cut, crisp and glittering, held by four small metal claws |
| Radiant | The full cut with a light burning inside and three tiny gems circling it (replaces the dashed ring) |

An Amethyst grows instead: one dull point, then two, three, five, and five round a lit heart.

**Sparkles** become small soft four-pointed stars on a facet, a little more often with quality.

**Small pictures.** The side panel, Recipe Book and choosing screen draw every gem as the same
six-sided icon, told apart only by colour. They get pictures of the real stones, made the way the
tower pictures are. This also helps anyone who can't easily tell the colours apart.

## Shots and hits

Balls and cubes are replaced by soft painted shapes that face the camera (flame, puff, spark, star,
droplet, splinter), drawn in code like the ground textures.

| Trait | Shot | Hit |
|---|---|---|
| Splash, burn (Ruby) | A glowing ember with a flame tail | A burst of flame the size of the real splash, then a scorch mark that fades |
| Slow (Sapphire) | An ice splinter trailing frost | Splinters fly and frost spreads on the ground for a moment |
| Poison (Emerald) | A wobbling green drop | It splats; bubbles rise |
| Chain (Topaz) | A crackling spark | Forked lightning from enemy to enemy, thick then thin, with a flash at each |
| Pierce (Amethyst) | A long, thin violet lance | A flash that runs on through the target |
| Crit (Diamond) | A spinning bright splinter | A small star; on a critical hit a large one |

- Special towers use the same set by their strongest trait, in their own colour. Shots leave from the
  part that fires: the Sky Lance's tip, the Obsidian Eye's pupil, Tempest's cloud, the Skyreaver's beak.
- Five get a touch of their own: Frostfire and Inferno (fire and ice together), Gilded Idol and
  Philosopher's Stone (coins jump from the hit), Prism (a rainbow shot).
- **Burning ground** becomes low flames and glowing cracks instead of a flat disc.

## Moments

- **Kill:** a small see-through puff and a few round gold coins.
- **Keep, combine, upgrade:** light runs up the gem and the new cut appears in a ring of sparkles.
- **Forge a special:** the ingredients' colours spiral in, a flash, and the tower stands there.
- **Boss kill, Starfall and the other powers:** same ideas as today, redrawn with the new shapes.

## Rules

- A hit is at most 0.6 of a cell wide (a splash: its true radius) and gone in 0.4 seconds. Nothing
  drawn over an enemy covers it by more than a third.
- No full-screen flashes.
- With "Fewer particles", on Low, or at 4× speed and faster (as today): the shot and one small hit shape only.

## Approaches considered (the gem look)

- **A. Follow light through each stone, pixel by pixel.** The truest gems, but the most work for the
  graphics chip, and it leans realistic, which we ruled out.
- **B. Paint light and dark facets onto the stones.** Nearly free, but the pattern is fixed: nothing
  glitters as the gem turns.
- **C. A small gem shader of our own (recommended).** Each facet looks up a painted "jeweller's light
  box", once for its surface and once for the facets behind. It glitters as the stone turns, stays in
  the painted style and costs little. It is the project's first shader, so it is tried first; if it
  fails on some machine or costs too much, B is the fallback. Low quality uses B anyway.

## Must not change

- Rules, balance, saves, replays, bots. Effects only read what the game already reports; when a shot
  lands and whom it hits stay exactly as they are.
- Colours of the gems and qualities, range rings, selection, the coloured disc under towers.
- The special towers' models (part 2). How poisoned, slowed or shielded enemies look is part 4. Sounds
  are part 5.

## Speed

- At 5120×1440, High, wave 16, with 34 special towers and 30 gems firing: typical frame at most 0.5 ms
  above the same board today, slowest 1% under 16.7 ms. Same limits at 32× speed.
- At most 1,500 triangles per gem and 600 effect shapes alive at once; past that, new ones are skipped.
- The Deck still has to be timed.

## Order

1. The gem shader and one kind, Ruby, in all five cuts, plus its shot and hit. **Austin sees pictures of
   this, next to today's, before the rest is built.**
2. The other five gems and the small pictures.
3. The other shots and hits, burning ground, the special towers' firing points.
4. The moments.

## Done when

- Pictures beside today's: all 30 gems close and at play distance, each kind of shot and hit, the moments.
- Automatic checks: every stone is closed (no see-through holes), stays on its cell and under the
  triangle limit; no two gems share a picture; the limit on effect shapes holds.
- Existing tests pass and the speed limits hold.
- Austin has played with it.

## Left to the builder

Exact facet layouts, colours of the light box, timing of effects, and how the code is split up.
