# Asset credits

Everything here is CC0 (public domain). No attribution is required, but credit is given gladly.

- **Creature models** – "Cute Animated Monsters" by Quaternius (CC0),
  https://opengameart.org/content/textured-cute-monster-pack. Converted from FBX to glTF with
  assimp (`scripts/convert.py`, `scripts/fixweights.py`), repainted for Facet with
  `scripts/paint_creatures.py` (`models/skins/`).
- **Long-game creature models** (the `UM_` files) – "Ultimate Monsters" by Quaternius (CC0),
  https://quaternius.com/packs/ultimatemonsters.html. Imported with `scripts/import_ultimate.py`
  (shared texture atlas split out of each glTF).
- **Sound effects (`sfx/cut/`)** – cut and layered with `scripts/cut_sounds.py`, which lists the exact
  piece of each recording, from these CC0 sources:
  - on https://opengameart.org/content/, by rubberduck: "80 CC0 RPG SFX" (`80-cc0-rpg-sfx`), "75 CC0
    breaking / falling / hit sfx" (`75-cc0-breaking-falling-hit-sfx`), "100 CC0 SFX" (`100-cc0-sfx`),
    "100 CC0 SFX #2" (`100-cc0-sfx-2`), "25 CC0 mud sfx" (`25-cc0-mud-sfx`), "40 CC0 water / splash /
    slime SFX" (`40-cc0-water-splash-slime-sfx`), "25 CC0 bang / firework SFX"
    (`25-cc0-bang-firework-sfx`), "80 CC0 creature SFX" (`80-cc0-creature-sfx`), "80 CC0 creture SFX
    #2" (`80-cc0-creture-sfx-2`)
  - there too: "Flare ignition" (`flare-ignition`) by qubodup; "Catching fire" (`catching-fire`) by
    themightyglider, after a recording by qubodup; "Ice breaking/shattering"
    (`ice-breakingshattering`) by IgnasD; "Ice spells" (`ice-spells`) by bart, after a recording by
    Stephan at pdsounds; "Electricity Sound Effects" (`electricity-sound-effects-0`) by BMacZero;
    "bubbles 'pop'" (`bubbles-pop`) by farfadet46; "Swishes Sound Pack" (`swishes-sound-pack`) by
    artisticdude; "Fantasy Accessory SFX Library" (`fantasy-accessory-sfx-library`) by Vehicle
  - the instruments (gong, drums, harp, chimes, bells, triangles, shaker, wood, anvil, cymbal, wine glasses): Versilian
    Community Sample Library, https://github.com/sgossner/VCSL
- **Surroundings (`sfx/world/` and `sfx/cut/world_*`)** – cut with the same script from these CC0
  sources on https://opengameart.org/content/: "Park ambiences" by Thimras (`park-ambiences`), "Storm
  Arwen 2022" by Tsorthan Grove (`storm-arwen-2022`), "CC0 Nature, Rain & Water Ambiences" by yorgen
  (`cc0-nature-rain-water-ambiences-11-long-field-recordings`), "Ambient Bird Sounds" by isaiah658
  (`ambient-bird-sounds`), "Bird chirping sounds" by syncopika (`bird-chirping-sounds`), "20 Rustles of
  dry leaves" by qubodup (`20-rustles-dry-leaves`), "Tree Creaking" by AntumDeluge (`tree-creaking`),
  "Fireplace Sound loop" by PagDev (`fireplace-sound-loop`), "Fire Crackling" by AntumDeluge
  (`fire-crackling`), and rubberduck's packs and "Ice breaking/shattering" named above.
- **Music (new soundtrack, `music/new/`)** – made for Facet with an AI music generator from prompts
  written for the game, then cut into seamless loops and short stings with `scripts/music/`.
- **Music (classic soundtrack, Settings → Soundtrack → Classic)** – Juhani Junkala (SubspaceAudio), CC0,
  https://opengameart.org/users/subspaceaudio:
  - `title.ogg` – JRPG Theme [Loop Ready]
  - `build_meadow.ogg` – Grasslands; `build_marsh.ogg` – Prairie Nights (JRPG Pack #1 Exploration)
  - `build_autumn.ogg` – A Place I Call Home; `build_snow.ogg` – Innocence (JRPG Pack #4 Calm)
  - `build_ash.ogg` – Catacombs; `boss.ogg` – Apocalypse (JRPG Pack #3 Evil)
  - `wave1.ogg` – Army Approaching; `wave2.ogg` – Preparing For Battle (JRPG Pack #5 Action)
- **Fonts** – Cinzel and Liberation Sans (SIL OFL), see `fonts/`.
