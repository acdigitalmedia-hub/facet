# Sound (part 5 of 5): gems you can hear, threats you can't miss

Status: approved on 2026-12-26. All five steps are built; the surroundings and the final balance wait for Austin to listen.

## Why

Checked on 2026-12-26 by reading how every sound is made and measuring every file:

- **Mostly computer-made.** 25 of the 40 kinds of sound are beeps and noise calculated at startup: all
  tower shots, boss waves and boss deaths, the forge, the powers, warnings, achievements, race sounds.
- **Shots are nearly buried.** A shot peaks at about the average level of the wave music, and lasts
  under a tenth of a second. All 17 special towers share those same seven sounds with the plain gems.
- **Hits are silent.** So are a breaking shield, a sprint, healing, and a hidden enemy being revealed.
- **Everything dies alike**, with one of four soft thuds, from a bee to an Ironclad.
- **No place.** Everything comes from the middle, equally loud wherever it is and however far you zoom.
- **No world.** Under the music there is no wind, water or bird on any map.
- **Repetition.** No sound varies in pitch, and many have a single take.
- **Uneven music.** The new soundtrack is even. The classic one jumps by up to 11 dB between tracks.

## Goals

1. With your eyes shut you can tell which gems are firing.
2. A leak, a boss or a blocked gate is always heard, whatever else is going on.
3. Nothing gets tiresome in an hour of play, or at 32× speed.
4. Each kind of map sounds like a place.
5. Every sound effect is a real recording, free to use (CC0), with its source written down.

## The palette

Gems are glass and stone, magic is struck glass and chimes, enemies are small and a little funny,
bosses are drums and deep growls. No voices, no alarms, no arcade beeps.

### Gems: a shot and a hit each

| Gem | Shot | Hit |
|---|---|---|
| Ruby | a match flaring up | a short crackling thump |
| Sapphire | a small ice crack | brittle ice breaking |
| Emerald | a wet plop | a fizz |
| Topaz | an electric snap | a spark that jumps on per target |
| Amethyst | a rubbed wine glass, then air | a deep glassy knock |
| Diamond | a bright struck glass | a hard click; a ring on a critical hit |

Better quality sounds a little fuller and lower. Each special tower gets one sound of its own over its
gem's sound: thunder for Stormheart, coins for the Gilded Idol, a slow gong for the Obsidian Eye, wind
for the Skyreaver, a heartbeat drum for the Bloodstone, and so on.

### Enemies

- **Deaths by body:** soft, shell and claw, slime, bone, wood, wings, armour. Elites add a low bell.
- **States:** a shield rings when hit and shatters when it breaks; a revealed enemy gives a short chime;
  a sprint is a gust; splitting is a squelch. Healing, slowing and poison stay silent: they go on for
  too long, and you can see them.
- **Bosses:** drums and a gong when the wave starts, a call of its own for each of the seven, and a
  heavy fall at the end.

### You

- **Building:** gem on stone for placing, a clear glass tone for keeping, two tones becoming one for
  combining, hammer, harp and chimes for forging, real coins, falling rock.
- **Powers:** Starfall falls and hits, Frost freezes over, Revealing Light is a harp and chimes,
  Skyhook a chain and a gust.
- **Warnings:** a leak is a low bell with a crack, a blocked gate two wooden knocks.
- **Menus, race, achievements:** soft wood, glass and harp from the same family.

### The world

A quiet bed under the music, about a minute long and seamless, with single sounds at odd moments:

| Map | Bed | Now and then |
|---|---|---|
| Meadow | light wind, distant birds | a bird nearby |
| Autumn | wind in dry leaves | leaves tumbling |
| Ash | a low rumble | embers, stones sliding |
| Marsh | water, frogs and insects | one frog |
| Snow | thin wind | ice creaking |

It sinks further during a wave.

## The mix

In this order, and the first always wins: **warnings, what you do, bosses, the fight, the world**. Music
stays where it is, but dips by about 4 dB for a second or two under a warning, a boss or a forging.

- Sounds sit left or right as on screen, and get softer when you zoom out or look elsewhere. Warnings
  and your own actions are always clear.
- Every frequent sound has at least four takes, never the same twice running, with slightly varied
  pitch and level.
- At most about 24 sounds at once; the least important make way. When many towers fire, you hear a
  spread of them, not all.
- At 4× and faster the fight thins out. At 16× and 32× only bosses, warnings and what you do are left.
- The classic tracks play at one loudness. Only their volume changes, not the files.

Settings: a third slider, **Surroundings**, for the world. Music and sound effects stay as they are, and
so do the `M` and `N` keys.

## Approaches considered

- **A. Turn things up and swap the beeps for more from today's sound pack.** Quick, but that pack has no
  fire, ice, electricity, creatures or nature, so the gems would still sound alike.
- **B. New recordings and a small mixer in the game's own code (recommended).** The game already has its
  own code for looping music; placing, varying and ducking sounds fits beside it. No new dependencies.
- **C. A professional sound engine (FMOD, Wwise).** More power than this game needs, and licences and
  separate libraries to ship on Windows, Linux and the Deck.

## Where the recordings come from

All CC0, seen on their own pages: the packs by rubberduck and others on OpenGameArt (glass, stones,
creatures, fire, ice, thunder), the Versilian Community Sample Library (wine glasses, chimes, harp,
gongs, timpani, cymbals), and today's Kenney packs. CC0 nature recordings are on Freesound; its originals need
a free account, so if the openly available versions are not good enough I will ask Austin to fetch
a few. Cutting, layering, pitch, filtering and echo are fine; generating sound is not. The script that
cuts them is kept, and `assets/CREDITS.md` lists every file with title, author, page and licence.

## Must not change

- Both soundtracks and when each track plays; rules, balance, saves, replays, bots.
- Random choices for sound never touch the game's own random numbers.
- The download grows by at most 8 MB (sound effects are 0.5 MB today, music 41 MB).
- Frame time: typical at most 0.2 ms above today with 64 towers firing, at 1× and 32×.

## Order

1. **Ruby and Sapphire**, shot and hit, in the new mix. **Austin gets a recording of the same fight
   before and after, and listens before the rest is made.**
2. The other gems and the 17 special towers.
3. Enemies: deaths, states and the seven bosses.
4. Building, powers, warnings, menus, race and achievements.
5. The five surroundings, the slider, and the final balance.

## Done when

- No sound effect is calculated any more, and that code is gone.
- Automatic checks: every gem, special tower, boss, power and kind of map has its sound; frequent ones
  have at least four takes; nothing clips or starts late; every file is in the credits.
- Measured from recordings of the game itself, on every kind of map and at 1×, 4× and 32×: warnings
  stand out from everything else, also with the low notes taken away as on the Deck's small speakers.
- Existing tests pass and the speed limits hold.
- **Austin has listened**, on headphones and on speakers. Claude can measure sound but not hear it, so
  whether it sounds right, and stays pleasant, is Austin's call at every step.

## Left to the builder

Which takes, exact levels, how the mixer is written, and which sound each special tower gets.
