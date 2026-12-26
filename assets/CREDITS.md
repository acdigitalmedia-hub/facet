# Asset credits

Everything here is CC0 (public domain). No attribution is required, but credit is given gladly.

- **Creature models** – "Cute Animated Monsters" by Quaternius (CC0),
  https://opengameart.org/content/textured-cute-monster-pack. Converted from FBX to glTF with
  assimp (`scripts/convert.py`, `scripts/fixweights.py`), repainted for Facet with
  `scripts/paint_creatures.py` (`models/skins/`).
- **Long-game creature models** (the `UM_` files) – "Ultimate Monsters" by Quaternius (CC0),
  https://quaternius.com/packs/ultimatemonsters.html. Imported with `scripts/import_ultimate.py`
  (shared texture atlas split out of each glTF).
- **Sound effects** – Kenney "Impact Sounds", "Interface Sounds" and "RPG Audio" (CC0),
  https://kenney.nl. License files are in `sfx/`.
- **Ruby and Sapphire sounds (`sfx/cut/`)** – cut and layered with `scripts/cut_sounds.py`, which
  lists the exact piece of each recording, from these CC0 packs on https://opengameart.org/content/:
  - "80 CC0 RPG SFX" (`80-cc0-rpg-sfx`), "75 CC0 breaking / falling / hit sfx"
    (`75-cc0-breaking-falling-hit-sfx`), "100 CC0 SFX" (`100-cc0-sfx`) and "100 CC0 SFX #2"
    (`100-cc0-sfx-2`) by rubberduck
  - "Flare ignition" (`flare-ignition`) by qubodup; "Catching fire" (`catching-fire`) by
    themightyglider, after a recording by qubodup
  - "Ice breaking/shattering" (`ice-breakingshattering`) by IgnasD; "Ice spells" (`ice-spells`) by
    bart, after a recording by Stephan at pdsounds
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
