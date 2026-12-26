# Special towers (part 2 of 5): a look of its own for each of the 17

Status: approved and built on 2026-12-26 (tower pictures as icons included). Still to do: Deck timing and a playtest.

## Why

All 17 special towers are the same crystal in 17 colours, and the five ascended ones add a halo.
They are the goal of every run and should look it: you should be able to tell which tower it is, and
roughly what it does, at a glance from the normal play distance.

## Rules every tower follows

- **Outline first.** The camera looks down, so each tower needs its own shape from above, not only
  from the side. The colour it has today stays its main colour.
- **Special or ascended is clear at once.** The 12 specials stand on a round stone plinth. The 5
  ascended stand on a taller, gold-edged one and have a large part floating free above it.
- **Stays on its cell.** At most 0.95 of a cell wide; the bulk of it at most 1.4 high (ascended
  2.0), like today's, so it doesn't hide the tower behind. Only thin rods and tips may reach 1.7
  (ascended 2.2).
- **Something moves, and it reacts to firing.** Moving parts turn towards the last enemy hit, or
  swell, beat or spark.
- **Level shows.** One lit stone in the plinth per level, 1 to 5. Mastery (levels 4 and 5) also turns
  the plinth's trim to gold. This replaces the orbiting shards.
- **Calm where asked.** With reduced effects on, sparks, flames and drips stay still or are left out.

## The 12 specials

| Tower | Look | What moves |
|---|---|---|
| Frostfire | One crystal split down the middle: jagged ice on one side, licking flame on the other, a pink seam between | The halves part a little on each shot and the seam flares |
| Venom Spire | A thorned, twisted green spire with a stone snake coiled round it | Venom drips from the fangs; the thorns glow in a wave upwards |
| Sky Lance | A slim silver-blue lance on a swivel, with two blade fins | Swings to its target and kicks back |
| Stormheart | The one from the test corner: a storm crystal in a copper cage with a lightning rod | Sparks jump to the cage |
| Prism | A clear three-sided glass prism held by three thin arms | Fans thin rainbow rays towards the towers it is boosting |
| Obsidian Eye | A claw of black volcanic glass holding a violet eye with a slit pupil | The eye looks at its target; the pupil narrows on a shot |
| Sunshard | A jagged splinter of a star over a broken ring of gold rays | The ring turns; the shard blazes on a shot |
| Ember Crown | A black iron crown full of embers | Flames rise between the points |
| Glacier Arc | Two curved ice horns, tips almost touching | Lightning jumps between the tips |
| Gilded Idol | A squat golden idol with gem eyes, coins at its feet | Eyes flash on a shot; the coin pile grows in steps with its kills |
| Wayfinder | A jade compass bowl with a floating needle and small milestones round the rim | The needle swings to the nearest stretch of road; more milestones light up the more road is in range |
| Bloodstone | A dark red, heart-like stone gripped by thorny roots | Beats like a heart; it swells and its veins brighten with kills, up to its +150% limit |

## The 5 ascended

Each one is visibly made from its two parents.

| Tower | From | Look | What moves |
|---|---|---|---|
| Inferno | Frostfire, Ember Crown | A cracked bowl of black rock and lava with a column of fire above, ice shards circling it | The column whirls and leaps on a shot |
| Tempest | Stormheart, Glacier Arc | Three ice-and-copper pylons under a dark, slowly turning storm cloud | Lightning runs from cloud to pylons |
| Philosopher's Stone | Prism, Gilded Idol | An ivory stone inside three nested gold rings | The rings turn on different axes and line up on a shot |
| All-Seeing Eye | Obsidian Eye, Sky Lance | A great violet eye floating where the top of a gold-edged violet pyramid would be, its capstone above, three small eyes round it (an open frame looked like a water tower) | The great eye follows its target, the small ones look about |
| Skyreaver | Sky Lance, Glacier Arc | A bird of prey made of crystal blades, wings spread, above a tall perch | Turns to its target; the wings beat on a shot |

## Approaches considered

- **A. One model each, built in code from shared tools (recommended).** The tools are the closed
  solids from part 1 and the test corner's tubes, hoops and sparks. Free, consistent with the rest,
  and as unique as we want. The most work of the three.
- **B. A kit of bases, crystals and toppers, mixed 17 ways.** Quicker, but they would still look like
  variations of one tower, which is today's complaint.
- **C. Free CC0 models.** Quickest, but no set covers these 17, so the styles would clash.

## Must not change

- Rules, balance, recipes, saves, replays and bots. The models only read what the game already knows
  (last target, kills, level, road in range, towers being boosted).
- Range rings, the coloured disc under each tower, selection and the pink "ready to forge" ring.
- Normal gems (part 3), shots and their effects (part 3), sounds (part 5).

## Speed

- Limit at 5120×1440, High, wave 16, with 34 special towers on the board (two of each): the typical
  frame at most 0.5 ms above the same board with today's towers, slowest 1% under 16.7 ms.
- At most 4,000 triangles and 6 moving parts per tower. Flames and sparks are small meshes, not
  particles.
- The Deck uses the same models. It still has to be timed there.

## Order

1. A line-up view for checking (debug only), and the shared plinths with their level stones.
2. A first five that cover every technique: Stormheart, Obsidian Eye, Ember Crown, Wayfinder and
   Skyreaver. **Austin sees pictures of these before the other twelve are built.**
3. The other twelve.

## Done when

- Pictures of all 17 from close up and from the normal play distance, next to the old ones; each can
  be told apart in both.
- Automatic checks: every solid is closed, every tower stays within its cell and height, triangle and
  part limits hold, and a special added to the data later without a model still gets today's crystal.
- Existing tests pass and the speed limit holds.
- Austin has played with them on the PC and the Deck.

## Left to the builder

Exact shapes, colours of the smaller parts, animation timing and how the code is split up.

## Question for Austin

The recipe book and the side panel draw one shared crystal icon for every special. Small pictures of
the new towers could replace it. Included in this part unless Austin says no; it changes only the
icons.
