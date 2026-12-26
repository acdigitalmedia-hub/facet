#!/usr/bin/env python3
"""Cuts the game's sound effects from free (CC0) recordings.

    python3 scripts/cut_sounds.py RECORDINGS [sound...]

RECORDINGS is a folder outside the project; whatever is missing there is downloaded from the
pages in SOURCES. Every sound has several takes, every take one or more layers. A layer is a piece
of a recording: nothing here is generated. Needs numpy and ffmpeg. Writes assets/sfx/cut/.
"""
import subprocess
import sys
import urllib.parse
import urllib.request
import zipfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True
RATE = 48000
OUT = Path(__file__).resolve().parent.parent / "assets/sfx/cut"
OGA = "https://opengameart.org/sites/default/files/"

# Short name: (page on opengameart.org/content and folder, file to fetch, title, author). All CC0.
SOURCES = {
    "rpg": ("80-cc0-rpg-sfx", "80-CC0-RPG-SFX_0.zip", "80 CC0 RPG SFX", "rubberduck"),
    "fall": ("75-cc0-breaking-falling-hit-sfx", "sfx_breaking_and_falling.zip", "75 CC0 breaking / falling / hit sfx", "rubberduck"),
    "misc": ("100-cc0-sfx", "100-CC0-SFX_0.zip", "100 CC0 SFX", "rubberduck"),
    "misc2": ("100-cc0-sfx-2", "sfx_100_v2.zip", "100 CC0 SFX #2", "rubberduck"),
    "match": ("flare-ignition", "ignition.flac", "Flare ignition", "qubodup"),
    "flame": ("catching-fire", "flame_0.ogg", "Catching fire", "themightyglider"),
    "shatter": ("ice-breakingshattering", "IceShatters_0.zip", "Ice breaking/shattering", "IgnasD"),
    "ice": ("ice-spells", "icespells.zip", "Ice spells", "bart"),
    "tesla": ("electricity-sound-effects-0", "", "Electricity Sound Effects", "BMacZero"),
    "mud": ("25-cc0-mud-sfx", "25-CC0-mud-sfx.zip", "25 CC0 mud sfx", "rubberduck"),
    "wet": ("40-cc0-water-splash-slime-sfx", "water-splash-slime-sfx.zip", "40 CC0 water / splash / slime SFX", "rubberduck"),
    "pop": ("bubbles-pop", "", "bubbles 'pop'", "farfadet46"),
    "bang": ("25-cc0-bang-firework-sfx", "25-CC0-bang-sfx.zip", "25 CC0 bang / firework SFX", "rubberduck"),
    "swish": ("swishes-sound-pack", "swishes.zip", "Swishes Sound Pack", "artisticdude"),
    "beast": ("80-cc0-creature-sfx", "80-CC0-creature-SFX_0.zip", "80 CC0 creature SFX", "rubberduck"),
    "beast2": ("80-cc0-creture-sfx-2", "80-CC0-creature-sfx-2.zip", "80 CC0 creture SFX #2", "rubberduck"),
    "things": ("fantasy-accessory-sfx-library", "accessory.zip", "Fantasy Accessory SFX Library", "Vehicle"),
    # Instruments, by their path in https://github.com/sgossner/VCSL (CC0).
    "vcsl": ("vcsl", "", "Versilian Community Sample Library", "Versilian Studios"),
}
VCSL = "https://raw.githubusercontent.com/sgossner/VCSL/master/"


def layer(source, file, start, secs, db=0.0, pitch=1.0, low=None, high=None, fade=0.5, at=0.0, trim=False):
    """`secs` of a recording from `start`. `low` and `high` cut away what is below and above, in Hz;
    `fade` is how much of it dies away at the end; `at` starts it later; `trim` skips
    silence before the sound."""
    return dict(source=source, file=file, start=start, secs=secs, db=db, pitch=pitch, low=low, high=high, fade=fade, at=at, trim=trim)


def ice(file, start, secs, **more):
    return layer("shatter", f"IceShatters/LedasLuzta{file}.ogg", start, secs, low=300, **more)


def fire(n, start, secs, **more):
    return layer("rpg", f"spell_fire_0{n}.ogg", start, secs, low=160, high=6000, **more)


def body(secs=0.24, pitch=1.0, db=-9.0):
    """The low flutter of a flame."""
    return layer("flame", "flame_0.ogg", 0.06, secs, db=db, pitch=pitch, fade=0.7)


def struck(path, start, secs, **more):
    return layer("vcsl", f"Idiophones/Struck Idiophones/{path}.wav", start, secs, **more)


def drum(path, start, secs, **more):
    return layer("vcsl", f"Membranophones/Struck Membranophones/{path}.wav", start, secs, **more)


def harp(note, secs=0.8, **more):
    return layer("vcsl", f"Chordophones/Composite Chordophones/Folk Harp/EWHarp_Normal_{note}_v3_RR1.wav", 0.0, secs, fade=0.85, **more)


def glasses(n, start, secs, **more):
    """A rubbed wine glass, already singing."""
    file = ["glass1_D#4_Fast_1_main", "glass2_F#4_Fast_1_Main", "glass3_A#4_Fast_1_Main", "glass4_D5_Fast_1_Main"][n - 1]
    return layer("vcsl", f"Idiophones/Friction Idiophones/Wine Glasses/Sustains/Fast/{file}.wav", start, secs, low=250, **more)


def chime(note, secs=0.9, **more):
    return struck(f"Hand Chimes/sus_{note}_r01_main", 0.0, secs, fade=0.9, **more)


def snap(**more):
    """One big spark."""
    return layer("tesla", "spark.wav", 0.137, 0.17, low=500, high=9000, fade=0.8, **more)


def sparks(first, count=1, **more):
    """Some of the six small sparks in a row."""
    return layer("tesla", "continuousspark.wav", 0.036 * first, 0.036 * count, low=500, high=9000, fade=0.3, **more)


def air(start, secs, **more):
    return layer("misc2", "sfx100v2_air_02.ogg", start, secs, **{"low": 300, "high": 4000, "fade": 0.7, **more})


def misc2(name, start, secs, **more):
    return layer("misc2", f"sfx100v2_{name}.ogg", start, secs, **more)


def coins(n, start=0.0, secs=0.4, **more):
    return layer("rpg", f"item_coins_0{n}.ogg", start, secs, low=300, fade=0.5, **more)


def thunder(start, secs, **more):
    return misc2("thunder_01", start, secs, fade=0.8, **more)


def bang(name, start, secs, **more):
    return layer("bang", f"{name}.ogg", start, secs, **{"high": 1800, "fade": 0.8, **more})


def beast(name, secs, start=0.0, **more):
    """An animal or a monster; the second pack goes on counting where the first ends."""
    kind, n = name.rsplit("_", 1) if "_" in name else (name, "0")
    second = kind in ("die", "attack") or int(n) > {"bug": 4, "grunt": 5, "misc": 9, "monster": 7, "alien": 6}.get(kind, 99)
    return layer("beast2" if second else "beast", f"{name}.ogg", start, secs, **{"fade": 0.4, **more})


def thing(name, start, secs, **more):
    return layer("things", f"sfx/{name}.wav", start, secs, **more)


def flap(gap, pitch=1.0, db=0.0):
    """Wings: three quick strokes, dying away."""
    return [layer("swish", f"swishes/swish-{n}.wav", 0.0, 0.12, pitch=pitch * p, db=db - k * 4, at=k * gap, high=5000) for k, (n, p) in enumerate([(4, 1.0), (9, 1.15), (6, 1.05)])]


def thud(file, start, secs, **more):
    return layer("fall", f"bfh1_{file}.ogg", start, secs, **more)


# Every sound: how loud its takes are cut (dB, the loudest 50 ms), then the takes.
SOUNDS = {
    # A match flaring up.
    "ruby_shot": (-14, [
        [fire(2, 0.075, 0.23, fade=0.75), body()],
        [fire(6, 0.0, 0.23, fade=0.8), body(pitch=1.1)],
        [fire(7, 0.12, 0.23, fade=0.6), fire(3, 0.41, 0.25, db=-8, fade=0.8)],
        [fire(1, 0.06, 0.23, fade=0.75), body(pitch=0.92)],
        [layer("match", "ignition.flac", 0.44, 0.23, low=160, high=6000, pitch=1.05, fade=0.7), body(pitch=1.05)],
    ]),
    # A short thump that crackles.
    "ruby_hit": (-12, [
        [layer("fall", "bfh1_hit_06.ogg", 0.0, 0.30, high=2600), fire(3, 0.28, 0.32, db=-8, fade=0.8)],
        [layer("misc", "slam_04.ogg", 0.012, 0.28, high=2600), fire(4, 0.24, 0.32, db=-8, fade=0.8)],
        [layer("fall", "bfh1_hit_08.ogg", 0.0, 0.26, high=2600), fire(1, 0.33, 0.32, db=-8, fade=0.8)],
        [layer("misc", "slam_02.ogg", 0.03, 0.30, high=2600), fire(3, 0.60, 0.32, db=-8, fade=0.8)],
        [layer("misc2", "sfx100v2_hit_02.ogg", 0.02, 0.26, high=2600), fire(6, 0.05, 0.32, db=-8, fade=0.85)],
    ]),
    # A small ice crack, with a glassy ring in it.
    "sapphire_shot": (-14, [
        [ice(2, 0.082, 0.22, fade=0.6), layer("misc2", "sfx100v2_glass_04.ogg", 0.012, 0.18, db=-9, pitch=1.2, fade=0.9)],
        [ice("", 0.0, 0.17, fade=0.6), layer("rpg", "item_gem_02.ogg", 0.0, 0.18, db=-9, pitch=1.25, fade=0.9)],
        [ice(4, 0.28, 0.21, fade=0.6), layer("misc2", "sfx100v2_glass_04.ogg", 0.012, 0.18, db=-9, pitch=1.35, fade=0.9)],
        [ice(33, 0.055, 0.21, pitch=1.12, fade=0.7), layer("rpg", "item_gem_03.ogg", 0.0, 0.2, db=-10, pitch=1.2, fade=0.9)],
        [layer("ice", "coldsnap.wav", 0.0, 0.26, low=300, fade=0.6), layer("misc2", "sfx100v2_glass_04.ogg", 0.012, 0.18, db=-9, pitch=1.1, fade=0.9)],
    ]),
    # Brittle ice breaking.
    "sapphire_hit": (-13, [
        [ice(5, 0.40, 0.36, fade=0.5)],
        [ice(33, 0.055, 0.46, pitch=0.9, fade=0.6)],
        [ice(4, 0.28, 0.46, pitch=0.88, fade=0.6)],
        [layer("ice", "ice.wav", 0.14, 0.42, low=300, pitch=0.9, fade=0.6)],
        [ice("", 0.0, 0.42, pitch=0.85, fade=0.6)],
    ]),
    # A wet plop.
    "emerald_shot": (-14, [
        [layer("mud", "mud_11.ogg", 0.026, 0.10)],
        [layer("misc", "plop_02.ogg", 0.10, 0.14, low=200), layer("pop", "pop.ogg", 0.13, 0.06, db=-5, pitch=0.8)],
        [layer("wet", "bubble_02.ogg", 0.09, 0.17, pitch=1.15), layer("mud", "mud_11.ogg", 0.026, 0.09, db=-7, pitch=1.2)],
        [layer("mud", "mud_25.ogg", 0.026, 0.12, high=5000), layer("mud", "mud_11.ogg", 0.026, 0.09, db=-4, pitch=0.85)],
        [layer("pop", "pop.ogg", 0.13, 0.08, pitch=0.62), layer("wet", "bubble_01.ogg", 0.065, 0.14, db=-5)],
    ]),
    # A fizz, eating in.
    "emerald_hit": (-17, [
        [layer("wet", "slime_14.ogg", 0.135, 0.20, low=400, high=7500, fade=0.7), layer("wet", "loop_bubbles_02.ogg", 0.11, 0.24, db=-3)],
        [layer("misc2", "sfx100v2_air_03.ogg", 0.025, 0.21, low=1200, high=6500, fade=0.8), layer("wet", "bubble_03.ogg", 0.11, 0.24, db=-1, high=7000)],
        [layer("wet", "slime_12.ogg", 0.035, 0.16, low=400, high=7500, fade=0.7), layer("wet", "loop_bubbles_02.ogg", 0.65, 0.24, db=-3, pitch=1.2)],
        [air(0.30, 0.24, low=1500, high=6500, fade=0.9), layer("wet", "bubble_03.ogg", 0.18, 0.26, db=1, pitch=1.2, high=7000)],
        [layer("wet", "slime_14.ogg", 0.15, 0.18, low=400, high=7500, pitch=0.85, fade=0.8), layer("wet", "bubble_01.ogg", 0.18, 0.20, db=-4, pitch=1.3)],
    ]),
    # An electric snap.
    "topaz_shot": (-16, [
        [snap()],
        [sparks(0), sparks(2, 2, db=-5, at=0.034)],
        [snap(pitch=1.2), sparks(1, 2, db=-6, at=0.045)],
        [sparks(3, 2, pitch=0.85), snap(db=-7, pitch=0.9, at=0.02)],
        [snap(pitch=0.85), sparks(5, db=-3)],
    ]),
    "topaz_hit": (-17, [[sparks(0)], [sparks(1, pitch=0.85)], [sparks(3, pitch=1.15)], [sparks(4), sparks(2, db=-6, at=0.02)], [sparks(5, pitch=0.9)]]),
    # Lightning running on from one enemy to the next.
    "leap": (-17, [
        [sparks(1, at=0.03), sparks(3, db=-2, pitch=1.1, at=0.08), sparks(5, db=-5, pitch=1.2, at=0.12)],
        [sparks(0, at=0.03), sparks(4, db=-2, pitch=1.15, at=0.07), sparks(2, db=-4, pitch=1.2, at=0.13)],
        [sparks(2, at=0.03), sparks(5, db=-3, pitch=1.05, at=0.09), sparks(1, db=-6, pitch=1.3, at=0.13)],
        [sparks(4, at=0.03), sparks(0, db=-2, pitch=1.2, at=0.065), sparks(3, db=-5, pitch=1.25, at=0.115)],
    ]),
    # A rubbed wine glass, then air.
    "amethyst_shot": (-16, [
        [glasses(1, 16.4, 0.30, fade=0.8), air(0.05, 0.20, db=-9, at=0.03)],
        [glasses(2, 16.5, 0.30, fade=0.8), air(0.35, 0.20, db=-9, at=0.03)],
        [glasses(3, 12.0, 0.30, fade=0.8, pitch=0.84), air(0.55, 0.20, db=-9, at=0.03)],
        [glasses(1, 12.0, 0.30, fade=0.8, pitch=1.06), air(0.20, 0.20, db=-9, at=0.03)],
        [glasses(2, 9.0, 0.30, fade=0.8, pitch=0.94), air(0.65, 0.20, db=-9, at=0.03)],
    ]),
    # A deep glassy knock.
    "amethyst_hit": (-14, [
        [layer("misc", "glass_02.ogg", 0.012, 0.30, pitch=0.5, high=5000), drum("Bass Drum 1/BDrumNew_hit_v3_rr1_Sum", 0.0, 0.2, pitch=1.8, db=-6)],
        [layer("misc", "glass_04.ogg", 0.098, 0.34, pitch=0.42, high=5000), drum("Bass Drum 1/BDrumNew_hit_v3_rr2_Sum", 0.0, 0.2, pitch=1.7, db=-6)],
        [misc2("glass_01", 0.008, 0.28, pitch=0.42, high=5000), drum("Bass Drum 1/BDrumNew_hit_v2_rr1_Sum", 0.0, 0.2, pitch=1.9, db=-6)],
        [layer("misc", "glass_05.ogg", 0.135, 0.34, pitch=0.4, high=5000), drum("Bass Drum 1/BDrumNew_hit_v2_rr2_Sum", 0.0, 0.2, pitch=1.7, db=-6)],
        [layer("misc", "glass_01.ogg", 0.005, 0.30, pitch=0.45, high=5000), drum("Bass Drum 1/BDrumNew_hit_v5_rr1_Sum", 0.0, 0.2, pitch=1.9, db=-6)],
    ]),
    # A bright struck glass.
    "diamond_shot": (-17, [
        [layer("misc", "glass_05.ogg", 0.135, 0.26, high=9000), chime("C6", 0.26, db=-8)],
        [layer("misc", "glass_04.ogg", 0.098, 0.26, pitch=1.15, high=9000), chime("C6", 0.26, db=-8, pitch=1.12)],
        [misc2("glass_06", 0.012, 0.24, high=9000), chime("G#5", 0.26, db=-8, pitch=1.26)],
        [layer("fall", "bfh1_glass_hit_01.ogg", 0.004, 0.09, high=9000), chime("C6", 0.28, db=-5, pitch=1.06)],
        [misc2("glass_01", 0.008, 0.18, pitch=1.2, high=9000), chime("C6", 0.26, db=-7, pitch=1.19)],
    ]),
    # A hard click.
    "diamond_hit": (-16, [
        [layer("rpg", "item_gem_02.ogg", 0.008, 0.08), layer("rpg", "stones_04.ogg", 0.02, 0.07, db=-4)],
        [layer("rpg", "item_gem_01.ogg", 0.002, 0.12, pitch=1.2), layer("fall", "bfh1_hit_10.ogg", 0.0, 0.06, db=-5, high=8000)],
        [layer("rpg", "item_gem_03.ogg", 0.012, 0.10), layer("fall", "bfh1_hit_05.ogg", 0.005, 0.06, db=-6, high=8000)],
        [misc2("metal_hit_02", 0.003, 0.07, high=8000), layer("rpg", "item_gem_01.ogg", 0.002, 0.10, db=-3, pitch=1.4)],
        [layer("rpg", "item_gem_02.ogg", 0.008, 0.08, pitch=0.85), layer("rpg", "stones_04.ogg", 0.02, 0.06, db=-5, pitch=1.3)],
    ]),
    # A critical hit rings.
    "crit": (-17, [
        [struck("Triangles/Triangle3_HitM_v2_rr1_Mid", 0.004, 0.45, low=600, high=9000, fade=0.9), chime("C6", 0.4, db=-7, pitch=1.5)],
        [struck("Triangles/Triangle3_HitM_v2_rr2_Mid", 0.004, 0.45, low=600, high=9000, fade=0.9), chime("C6", 0.4, db=-7, pitch=1.6)],
        [struck("Triangles/Triangle6_Hit_v2_rr1_Mid", 0.004, 0.40, low=600, high=9000, fade=0.9), chime("G#5", 0.4, db=-7, pitch=1.8)],
        [struck("Triangles/Triangle6_Hit_v2_rr2_Mid", 0.004, 0.40, low=600, high=9000, fade=0.9), chime("C6", 0.4, db=-7, pitch=1.35)],
    ]),

    # The special towers: each one's own sound, played over its gem's shot.
    # Ice quenched in fire: a crack and a gust of steam.
    "frostfire": (-15, [
        [ice(33, 0.055, 0.28, fade=0.7), misc2("air_03", 0.025, 0.22, db=-3, low=700, high=5500, pitch=0.7, fade=0.8)],
        [ice(4, 0.28, 0.28, fade=0.7), misc2("air_03", 0.025, 0.22, db=-3, low=700, high=5500, pitch=0.62, fade=0.8)],
        [ice(5, 0.40, 0.26, fade=0.7), air(0.28, 0.35, db=-3, low=700, high=5000, fade=0.9)],
        [ice(2, 0.082, 0.26, pitch=0.85, fade=0.7), air(0.45, 0.35, db=-3, low=700, high=5000, fade=0.9)],
    ]),
    # A rattlesnake.
    "venom_spire": (-19, [[struck(f"Shaker, Small/Mid_Shaker_Roll_Fast_rr{n}", at, 0.34, low=900, high=8000, pitch=1.3, fade=0.6), layer("wet", "bubble_01.ogg", 0.065, 0.25, db=-3, pitch=0.7)] for n, at in [(1, 1.2), (2, 1.3), (1, 1.6), (2, 2.4)]]),
    # A lance thrown: a quick swish.
    "sky_lance": (-15, [[layer("swish", f"swishes/swish-{n}.wav", 0.0, 0.2, pitch=p, fade=0.4), misc2("air_03", 0.02, 0.16, db=-6, low=600, high=6000, pitch=1.3, fade=0.8)] for n, p in [(4, 1.3), (9, 1.4), (7, 1.5), (8, 1.5), (3, 1.6)]]),
    # Thunder.
    "stormheart": (-13, [
        [thunder(0.85, 0.9, pitch=1.3), snap(db=-6, pitch=0.8)],
        [thunder(1.00, 0.9, pitch=1.5), snap(db=-6, pitch=0.9)],
        [thunder(0.75, 0.9, pitch=1.15), snap(db=-6, pitch=0.7)],
        [thunder(1.75, 0.9, pitch=1.4), snap(db=-6, pitch=0.75)],
    ]),
    # Light split in colors: two notes, one after the other.
    "prism": (-20, [[chime(a, 0.8), chime(b, 0.7, db=-3, pitch=p, at=0.07)] for a, b, p in [("E5", "G#5", 1.19), ("G#5", "C6", 1.18), ("A4", "E5", 1.0), ("D5", "A4", 2.0)]]),
    # A slow gong.
    "obsidian_eye": (-17, [[struck(f"Gong 1/{f}", at, 1.5, pitch=p, fade=0.85), glasses(1, 14.0, 0.6, db=-9, pitch=0.5, fade=0.8)] for f, at, p in [("gong_mf", 0.03, 1.4), ("gong_2_f", 0.02, 1.0), ("gong_f", 0.04, 1.25), ("gong_2_f", 0.02, 0.9)]]),
    # A star bursting: a blast with a shower of chimes.
    "sunshard": (-13, [[bang(f, at, 0.7), struck("Mark Trees/Legacy/windchimes_fastAsc1", wind, 0.8, db=-10, high=9000, fade=0.8)] for f, at, wind in [("bang_02", 0.03, 0.2), ("bang_06", 0.0, 0.5), ("bang_04", 0.0, 0.3), ("bang_09", 0.0, 0.7)]]),
    # Flames taking hold and staying.
    "ember_crown": (-16, [[fire(n, at, 0.55, fade=0.8), body(0.4, pitch=p, db=-5)] for n, at, p in [(3, 0.27, 0.85), (4, 0.24, 0.8), (1, 0.06, 0.9), (3, 0.42, 0.75)]]),
    # A frozen arc: small bells over crackling ice.
    "glacier_arc": (-17, [[struck(f"Hand Bells, Nepalese/HB_{n}", 0.0, 0.6, pitch=p, low=300, fade=0.9), layer("ice", "coldsnap.wav", at, 0.3, db=-4, low=500, fade=0.7)] for n, p, at in [(2, 1.0, 0.0), (1, 1.5, 0.20), (2, 1.12, 0.33), (1, 1.34, 0.0)]]),
    # Coins.
    "gilded_idol": (-17, [[coins(1)], [coins(3)], [coins(2, secs=0.5)], [coins(1, pitch=1.15), coins(3, 0.08, 0.3, db=-5)]]),
    # A furnace door blown open.
    "inferno": (-12, [[bang(f, at, 0.7, pitch=0.8), fire(n, start, 0.6, db=-5, pitch=0.8, fade=0.8), body(0.4, pitch=0.7, db=-4)] for f, at, n, start in [("bang_01", 0.0, 5, 0.3), ("bang_03", 0.07, 2, 0.08), ("bang_10", 0.0, 5, 0.45), ("bang_07", 0.02, 1, 0.06)]]),
    # A gale with thunder in it.
    "tempest": (-13, [[thunder(at, 1.0, pitch=0.95), air(wind, 0.6, db=-10, low=250, high=2500, pitch=0.7, fade=0.9), snap(db=-8, pitch=0.6)] for at, wind in [(0.85, 0.05), (1.00, 0.2), (0.75, 0.3), (1.75, 0.12)]]),
    # Gold made: a soft church bell with coins.
    "philosophers_stone": (-17, [[struck(f"Tubular Bells 1/chimes_{f}", 0.0, 1.1, low=200, pitch=p, fade=0.9), coins(n, secs=0.35, db=-7)] for f, p, n in [("C4_p_rr1", 1.0, 1), ("G#3_p_rr2", 1.5, 3), ("F#3_p_rr1", 1.5, 1), ("C4_p_rr1", 1.12, 3)]]),
    # The great gong.
    "all_seeing_eye": (-15, [[struck(f"Gong 1/{f}", at, 2.0, pitch=p, fade=0.85), glasses(1, 10.0, 0.9, db=-9, pitch=0.42, fade=0.8)] for f, at, p in [("gong_fff", 0.03, 0.8), ("gong_f", 0.04, 0.95), ("gong_fff", 0.03, 0.72), ("gong_2_f", 0.02, 0.7)]]),
    # Harp notes to walk by.
    "wayfinder": (-19, [[harp("D4")], [harp("F#4")], [harp("A#3", pitch=0.944)], [harp("A#4", pitch=0.944)], [harp("D5")]]),
    # A heartbeat.
    "bloodstone": (-13, [[drum(f"Bass Drum 1/BDrumNew_hit_{a}_Sum", 0.0, 0.18, pitch=p, fade=0.7), drum(f"Bass Drum 1/BDrumNew_hit_{b}_Sum", 0.0, 0.25, db=-3, pitch=p * 0.9, fade=0.8, at=0.17)] for a, b, p in [("v5_rr1", "v3_rr1", 1.6), ("v5_rr2", "v3_rr2", 1.5), ("v7_rr1", "v5_rr2", 1.55), ("v7_rr2", "v5_rr1", 1.65)]]),
    # A gust of wind.
    "skyreaver": (-16, [[air(at, 0.45, low=250, high=2200, pitch=p, fade=0.85), layer("swish", f"swishes/swish-{n}.wav", 0.0, 0.2, db=-2, pitch=0.8, fade=0.4)] for at, p, n in [(0.0, 0.8, 9), (0.2, 0.9, 4), (0.35, 0.7, 7), (0.1, 1.0, 8)]]),

    # Enemies going down, by what they are made of. A furry one: a squeak and a soft thump.
    "die_soft": (-15, [[beast(f"cute_{n:02}", secs, at, pitch=p), layer("misc", f"slam_0{t}.ogg", 0.015, 0.2, db=-3, high=1500)] for n, at, secs, p, t in [(1, 0.02, 0.25, 1.1, 4), (7, 0.04, 0.2, 1.15, 2), (6, 0.08, 0.3, 1.0, 4), (8, 0.045, 0.25, 1.2, 3), (3, 0.18, 0.3, 1.05, 2), (10, 0.03, 0.25, 1.2, 4)]]),
    # A shelled one: a crack and a chirp.
    "die_shell": (-15, [[thud(f"hit_{h}", at, 0.12, high=7000), beast(b, 0.24, start, db=-3, high=8000)] for h, at, b, start in [("09", 0.036, "bug_08", 0.0), ("10", 0.0, "bug_10", 0.025), ("05", 0.005, "bug_05", 0.005), ("12", 0.005, "bug_04", 0.05), ("10", 0.0, "bug_13", 0.0)]]),
    "die_slime": (-15, [
        [layer("wet", "slime_04.ogg", 0.012, 0.26), layer("wet", "bubble_01.ogg", 0.065, 0.2, db=-4)],
        [layer("wet", "slime_16.ogg", 0.02, 0.26), layer("mud", "mud_11.ogg", 0.026, 0.09, db=-3)],
        [layer("wet", "slime_13.ogg", 0.01, 0.30), layer("pop", "pop.ogg", 0.13, 0.07, db=-4, pitch=0.7)],
        [layer("wet", "slime_02.ogg", 0.035, 0.22), layer("wet", "bubble_02.ogg", 0.09, 0.17, db=-3)],
        [layer("rpg", "creature_slime_01.ogg", 0.05, 0.34), layer("mud", "mud_25.ogg", 0.026, 0.12, db=-3)],
    ]),
    # Bones falling in a heap.
    "die_bone": (-16, [[thing(f"dice-two-roll-0{n}", 0.0, 0.42, pitch=p, low=250, trim=True), layer("rpg", f"item_wood_0{w}.ogg", 0.0, 0.15, db=-5, trim=True)] for n, p, w in [(1, 0.75, 1), (2, 0.8, 2), (3, 0.7, 3), (4, 0.78, 1), (5, 0.72, 2)]]),
    # Wood snapping.
    "die_wood": (-15, [[thud(f"wood_breaking_0{n}", 0.0, 0.34, high=8000, trim=True), layer("rpg", f"wood_0{w}.ogg", 0.0, 0.18, db=-6, trim=True)] for n, w in [(1, 1), (2, 2), (3, 3), (4, 4)]]),
    "die_wings": (-16, [[*flap(g, p), beast(b, 0.2, at, db=d, pitch=q)] for g, p, b, at, d, q in [(0.07, 0.9, "misc_19", 0.01, -4, 1.3), (0.06, 1.0, "cute_05", 0.03, -7, 1.4), (0.08, 0.85, "misc_20", 0.04, -4, 1.5), (0.065, 0.95, "misc_21", 0.04, -4, 1.3)]]),
    # Armor clattering down.
    "die_armor": (-15, [[thud(f"metal_hit_0{n}", 0.0, 0.3, high=6500, pitch=p, trim=True), layer("misc", f"slam_0{t}.ogg", 0.012, 0.22, db=-2, high=1500)] for n, p, t in [(1, 0.8, 4), (2, 0.85, 2), (4, 0.8, 7), (5, 0.75, 4), (6, 0.85, 3)]]),
    # Under an elite's death: a low bell.
    "elite": (-18, [[struck(f"Tubular Bells 1/chimes_{f}", 0.0, 1.0, pitch=p, fade=0.9)] for f, p in [("G#3_p_rr2", 0.75), ("F#3_p_rr1", 0.84), ("C4_p_rr1", 0.6), ("G#3_p_rr2", 0.8)]]),
    # Bursting into young ones.
    "split": (-14, [
        [layer("wet", "slime_10.ogg", 0.09, 0.32), layer("rpg", "creature_slime_02.ogg", 0.07, 0.35, db=-3, high=6000)],
        [layer("wet", "slime_09.ogg", 0.10, 0.42), layer("mud", "mud_20.ogg", 0.09, 0.25, db=-3)],
        [layer("mud", "mud_17.ogg", 0.30, 0.30), layer("wet", "slime_08.ogg", 0.03, 0.3, db=-3)],
        [layer("mud", "mud_03.ogg", 0.04, 0.40), layer("wet", "slime_05.ogg", 0.03, 0.3, db=-3)],
    ]),
    # A magic shield struck: it rings. And broken: it shatters.
    "shield_hit": (-20, [[chime(n, 0.35, pitch=p), layer("misc", "glass_04.ogg", 0.098, 0.2, db=-8, pitch=0.8)] for n, p in [("C6", 1.0), ("C6", 1.12), ("G#5", 1.12), ("C6", 0.94)]]),
    "shield_break": (-14, [[thud(f"glass_breaking_0{n}", 0.0, 0.5, high=9000, trim=True), chime("G#5", 0.5, db=-7, pitch=p)] for n, p in [(1, 1.0), (2, 0.9), (4, 1.05), (5, 0.95)]]),
    # A hidden one seen.
    "reveal": (-19, [[chime(a, 0.35), chime(b, 0.4, pitch=p, at=0.07)] for a, b, p in [("A4", "D5", 1.0), ("C5", "E5", 1.06), ("D5", "G#5", 0.944), ("E5", "G#5", 1.06)]]),
    "sprint": (-18, [[air(at, 0.30, low=300, high=3000, pitch=p, fade=0.7), layer("swish", f"swishes/swish-{n}.wav", 0.0, 0.15, pitch=1.1)] for at, p, n in [(0.02, 1.1, 1), (0.25, 1.2, 5), (0.4, 1.0, 6), (0.15, 1.3, 2)]]),
    # Gone in a puff of smoke, or there in one.
    "puff": (-18, [[misc2("air_03", 0.02, 0.25, low=200, high=3500, pitch=p, fade=0.8), layer("misc", f"slam_0{t}.ogg", 0.015, 0.15, db=-6, high=900)] for p, t in [(0.55, 4), (0.65, 2), (0.5, 3), (0.6, 4)]]),

    # Bosses: drums and a gong as one comes, then its own call; and its fall.
    "boss_wave": (-12, [[*[drum(f"Bass Drum 2/bassdrum_hit_{f}", at0, 1.0, at=at, db=d, pitch=1.3, fade=0.8) for f, at0, at, d in hits], struck(f"Gong 1/{g}", 0.03, 3.2, at=1.05, db=-3, fade=0.85)] for hits, g in [([("mf1", 0.05, 0.0, -5), ("mf1", 0.05, 0.35, -4), ("f", 0.03, 0.70, -2), ("ff", 0.0, 1.05, 0)], "gong_fff"), ([("mf2", 0.05, 0.0, -5), ("mf2", 0.05, 0.175, -6), ("f", 0.03, 0.70, -2), ("ff", 0.0, 1.05, 0)], "gong_f")]]),
    "boss_fall": (-11, [[drum("Bass Drum 2/bassdrum_hit_ff", 0.0, 1.4, pitch=1.2, fade=0.8), layer("misc", f"slam_0{t}.ogg", 0.01, 0.4, db=-3), layer("rpg", f"stones_0{n}.ogg", at, 0.6, db=-9, at=0.12), struck("Gong 1/gong_2_mp", 0.0, 1.8, db=-7, pitch=p, fade=0.8)] for t, n, at, p in [(6, 3, 0.04, 0.8), (7, 2, 0.16, 0.7)]]),
    # Juggernaut: a yeti's deep roar.
    "boss_golem": (-13, [[beast("monster_07", 0.75, 0.32, pitch=0.85), beast("grunt_07", 0.7, db=-5, pitch=0.8)], [beast("monster_04", 0.95, 0.2, pitch=1.2), beast("monster_07", 0.7, 0.33, db=-3, pitch=0.75)]]),
    # Wraith: a far howl that sings like glass.
    "boss_wraith": (-14, [[beast("howl", 0.5, 0.03, pitch=p, fade=0.6), beast("howl", 0.5, 0.03, pitch=p * 0.75, db=-6, at=0.15, fade=0.7), glasses(g, 12.0, 1.2, db=-7, pitch=0.6, fade=0.8)] for p, g in [(0.55, 1), (0.48, 2)]]),
    # Hydra: several heads, one after the other, hissing.
    "boss_hydra": (-14, [[beast(a, 0.45, 0.05, pitch=0.9), beast(b, 0.5, 0.05, pitch=1.05, at=0.22, db=-2), beast(c, 0.5, 0.05, pitch=0.8, at=0.46, db=-1), beast(h, 0.45, 0.02, db=-10, high=6000, pitch=0.8, at=0.1)] for a, b, c, h in [("grunt_06", "monster_09", "grunt_09", "alien_09"), ("monster_09", "grunt_08", "grunt_06", "alien_10")]]),
    # Leviathan: bubbling up from the deep.
    "boss_leviathan": (-13, [[beast(b, 0.8, at, pitch=0.5, fade=0.5), layer("rpg", "creature_roar_03.ogg", 0.04, 0.65, db=-1, pitch=0.8), layer("wet", "loop_bubbles_02.ogg", 0.0, 1.1, db=-5, pitch=0.6)] for b, at in [("burble_01", 0.1), ("burble_02", 0.06)]]),
    # Mushroom King: a grumpy old troll.
    "boss_mushking": (-14, [[beast("troll_02", 0.4, 0.16, pitch=0.8), beast("burp_01", 0.45, 0.02, db=-4, pitch=0.7, at=0.35)], [beast("troll_01", 0.5, 0.03, pitch=0.85), beast("burp_02", 0.6, 0.06, db=-4, pitch=0.8, at=0.3)]]),
    # Elder Dragon: a roar with fire in it, and great wings.
    "boss_dragon": (-13, [[beast("roar_02", 0.6, 0.08, pitch=p), layer("rpg", "creature_roar_02.ogg", 0.1, 0.6, db=-2, pitch=0.9), fire(5, 0.2, 0.7, db=-7, pitch=0.75, at=0.12, fade=0.8), *flap(0.22, 0.45, db=-6)] for p in (0.9, 0.8)]),
    # Warlord: a war cry over drums.
    "boss_warlord": (-13, [[beast(g, 0.55, at, pitch=0.8), beast("troll_03", 0.35, 0.03, db=-4, pitch=0.7, at=0.1), *[drum("Bass Drum 1/BDrumNew_hit_v7_rr1_Sum", 0.0, 0.3, pitch=1.4, db=-4, at=t) for t in (0.0, 0.18, 0.36, 0.72)]] for g, at in [("grunt_01", 0.08), ("monster_06", 0.08)]]),
}


def get(url, to):
    if not to.exists():
        to.parent.mkdir(parents=True, exist_ok=True)
        ask = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; asset-fetch)"})
        to.write_bytes(urllib.request.urlopen(ask, timeout=90).read())


def fetch(folder, source, wanted):
    """Where a recording is, downloading it the first time: alone, or with its whole pack."""
    page, pack, *_ = SOURCES[source]
    home = folder / page
    if not pack:
        get((VCSL if source == "vcsl" else OGA) + urllib.parse.quote(wanted), home / wanted)
        return home / wanted
    get(OGA + pack, home / pack)
    if not pack.endswith(".zip"):
        return home / wanted
    if not (home / "x").exists():
        with zipfile.ZipFile(home / pack) as z:
            z.extractall(home / "x")
    return home / "x" / wanted


def read(path, cache={}):
    if path not in cache:
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
        cache[path] = np.frombuffer(raw, np.float32).astype(float)
    return cache[path]


def loudest(x, secs=0.05):
    n = max(1, int(RATE * secs))
    x = np.concatenate([x, np.zeros(n)])
    return float(np.sqrt(np.convolve(x**2, np.ones(n) / n, "same").max()))


def cut(folder, p):
    x = read(fetch(folder, p["source"], p["file"]))
    a = int(p["start"] * RATE)
    if p["trim"]:
        a += max(0, int(np.argmax(np.abs(x[a:]) > np.abs(x[a:]).max() * 0.15)) - int(0.001 * RATE))
    x = x[a : a + int(p["secs"] * p["pitch"] * RATE)]
    # Faster is higher, slower is lower.
    x = np.interp(np.arange(0, len(x) - 1, p["pitch"]), np.arange(len(x)), x)
    if p["low"] or p["high"]:
        f = np.fft.rfftfreq(len(x) * 2, 1 / RATE)
        keep = np.ones_like(f)
        if p["low"]:
            keep *= 1 / np.sqrt(1 + (p["low"] / np.maximum(f, 1e-3)) ** 4)
        if p["high"]:
            keep *= 1 / np.sqrt(1 + (f / p["high"]) ** 4)
        x = np.fft.irfft(np.fft.rfft(x, len(x) * 2) * keep)[: len(x)]
    out = int(len(x) * p["fade"])
    x[len(x) - out :] *= np.cos(np.linspace(0, np.pi / 2, out)) ** 2
    into = min(len(x), int(0.002 * RATE))
    x[:into] *= np.linspace(0, 1, into)
    return x / loudest(x) * 10 ** (p["db"] / 20)


def make(folder, name):
    level, takes = SOUNDS[name]
    for n, layers in enumerate(takes, 1):
        parts = [(int(p["at"] * RATE), cut(folder, p)) for p in layers]
        x = np.zeros(max(at + len(c) for at, c in parts))
        for at, c in parts:
            x[at : at + len(c)] += c
        # Starts at once: the loud part no later than 2 ms in.
        x = x[max(0, int(np.argmax(np.abs(x) > np.abs(x).max() * 0.1)) - int(0.002 * RATE)) :]
        x *= 10 ** (level / 20) / loudest(x)
        peak = np.abs(x).max()
        if peak > 0.84:
            # Rounds off the few points above, rather than turning it all down.
            x = np.where(np.abs(x) > 0.6, np.sign(x) * (0.6 + 0.24 * np.tanh((np.abs(x) - 0.6) / 0.24)), x)
        path = OUT / f"{name}_{n}.ogg"
        ff = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", "-bitexact", str(path)]
        subprocess.run(ff, input=x.astype(np.float32).tobytes(), check=True)
        start = np.argmax(np.abs(x) > np.abs(x).max() * 0.1) / RATE * 1000
        print(f"{path.name:24} {len(x) / RATE:5.2f} s  peak {20 * np.log10(np.abs(x).max()):6.1f}  loudest {20 * np.log10(loudest(x)):6.1f} dB  starts after {start:3.0f} ms")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    folder, names = Path(sys.argv[1]), sys.argv[2:] or list(SOUNDS)
    # Downloads one after the other, then cuts side by side.
    for name in names:
        for p in sum(SOUNDS[name][1], []):
            fetch(folder, p["source"], p["file"])
    with ProcessPoolExecutor(6) as pool:
        list(pool.map(make, [folder] * len(names), names))
