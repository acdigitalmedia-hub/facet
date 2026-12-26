#!/usr/bin/env python3
"""Cuts the game's sound effects from free (CC0) recordings.

    python3 scripts/cut_sounds.py RECORDINGS [sound...]

RECORDINGS is a folder outside the project; whatever is missing there is downloaded from the
pages in SOURCES. Every sound has several takes, every take one or more layers. A layer is a piece
of a recording: nothing here is generated. Needs numpy and ffmpeg. Writes assets/sfx/cut/.
"""
import subprocess
import sys
import urllib.request
import zipfile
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
}


def layer(source, file, start, secs, db=0.0, pitch=1.0, low=None, high=None, fade=0.5, at=0.0):
    """`secs` of a recording from `start`. `low` and `high` cut away what is below and above, in Hz;
    `fade` is how much of it dies away at the end; `at` starts it later."""
    return dict(source=source, file=file, start=start, secs=secs, db=db, pitch=pitch, low=low, high=high, fade=fade, at=at)


def ice(file, start, secs, **more):
    return layer("shatter", f"IceShatters/LedasLuzta{file}.ogg", start, secs, low=300, **more)


def fire(n, start, secs, **more):
    return layer("rpg", f"spell_fire_0{n}.ogg", start, secs, low=160, high=6000, **more)


def body(secs=0.24, pitch=1.0, db=-9.0):
    """The low flutter of a flame."""
    return layer("flame", "flame_0.ogg", 0.06, secs, db=db, pitch=pitch, fade=0.7)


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
}


def fetch(folder, source):
    """Where a recording's files are, downloading them the first time."""
    page, file, *_ = SOURCES[source]
    home = folder / page
    home.mkdir(parents=True, exist_ok=True)
    got = home / file
    if not got.exists():
        ask = urllib.request.Request(OGA + file, headers={"User-Agent": "Mozilla/5.0 (compatible; asset-fetch)"})
        got.write_bytes(urllib.request.urlopen(ask, timeout=90).read())
    if got.suffix != ".zip":
        return home
    if not (home / "x").exists():
        with zipfile.ZipFile(got) as z:
            z.extractall(home / "x")
    return home / "x"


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
    x = read(fetch(folder, p["source"]) / p["file"])
    a = int(p["start"] * RATE)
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
    for name in sys.argv[2:] or SOUNDS:
        make(Path(sys.argv[1]), name)
