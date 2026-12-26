#!/usr/bin/env python3
"""Paints the creatures' colour sheets and stores each model's resting shape in its points.

    python3 scripts/paint_creatures.py          # all of them
    python3 scripts/paint_creatures.py bat ...  # some looks

Reads the sheets the models came with (CC0, by Quaternius) and writes
`assets/models/skins/<look>.png`, one per enemy look, `<look>_elite.png` for elites. The brush
strokes come from the first sheet; the colours are chosen here, by the part of the body a spot
covers. A sheet's alpha tells `creature.wesl` what a spot is: 255 hide, 128 face (frost and poison
stay off it), 0 glowing, and in between.

Each point of a model gets a colour that is really its place in the resting pose (sideways and
forwards from -2 to 2 heights, up from 0 to 1), so that frost and cracks stay on the body as it moves.
Needs numpy and Pillow.
"""
import json, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from creature_shape import Creature

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "models")
HIDE, FACE, GLOW = 1.0, 0.5, 0.0


def rgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)]) / 255


def ramp(v, lo, hi):
    t = np.clip((v - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


class Sheet:
    """A creature's sheet while it is being painted."""

    def __init__(self, model):
        self.c = Creature(f"{ROOT}/{model}.gltf")
        first = Image.open(f"{ROOT}/{model}_Texture.png").convert("RGB")
        self.size = first.size[0]
        self.first = np.asarray(first) / 255
        self.used, rest, nor, self.bone = self.c.map(self.size)
        self.x, self.y, self.z = np.abs(rest[..., 0]), rest[..., 1], rest[..., 2]
        self.up, self.front = nor[..., 1], nor[..., 2]
        self.light = self.first @ [0.3, 0.59, 0.11]
        r, g, b = np.moveaxis(self.first, -1, 0)
        # What the first sheet painted, told by its colour.
        self.teeth = (self.light > 0.28) & (r > b * 1.2) & (g > b * 1.1) & (r < g * 1.35)
        self.mouth = (r > g * 1.8) & (r > 0.10) & (b > g * 1.2)
        self.white = np.zeros_like(self.used)  # the eyes' glints, see eye_parts
        self.color, self.kind = self.first.copy(), np.full(self.light.shape, HIDE)

    def on(self, *names):
        return np.vectorize(lambda b: any(b.startswith(n) for n in names), otypes=[bool])(self.bone)

    def paint(self, where, color, strokes=0.7, kind=HIDE):
        """Paints a part. `color` is one colour or one per texel; the old brush strokes stay."""
        where = where & self.used
        if not where.any():
            return
        mid = np.median(self.light[where])
        stroke = np.clip((np.maximum(self.light, 0.02) / max(mid, 0.02)) ** strokes, 0.72, 1.3)
        c = np.broadcast_to(color, self.color.shape) * stroke[..., None]
        self.color[where], self.kind[where] = c[where], kind

    def save(self, name):
        # Spread every island's edge outwards, so no seam shows from further away.
        px = np.concatenate([np.clip(self.color, 0, 1), self.kind[..., None]], -1)
        known = self.used.copy()
        for _ in range(12):
            total, n = np.zeros_like(px), np.zeros(known.shape)
            for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
                k = np.roll(known, (dy, dx), (0, 1))
                total += np.roll(px, (dy, dx), (0, 1)) * k[..., None]
                n += k
            new = ~known & (n > 0)
            px[new] = total[new] / n[new][:, None]
            known |= new
        px[~known] = [*np.median(px[self.used][:, :3], 0), 1]
        os.makedirs(f"{ROOT}/skins", exist_ok=True)
        Image.fromarray((px * 255 + 0.5).astype(np.uint8), "RGBA").save(f"{ROOT}/skins/{name}.png", optimize=True)


def blend(a, b, t):
    return a + (b - a) * np.asarray(t)[..., None]


def face(s, eyes):
    """Mouth, teeth and eyes: cleaner and brighter, and marked as face."""
    s.paint(s.mouth, rgb("d8477f"), kind=FACE)
    s.paint(s.teeth, rgb("fff3d6"), 0.4, FACE)
    s.paint(eyes, rgb("1d1a2b"), 0.2, FACE)
    s.color[eyes & s.white] = 1


def bat():
    s = Sheet("Bat")
    wing = s.on("Wing") & (s.x > 0.43)  # (the back hangs on the wings' bones too)
    ear = ~wing & (s.y > 0.80) & (s.x > 0.16)
    eyes = eye_parts(s)
    body = blend(rgb("3f55c8"), rgb("6a84f0"), ramp(s.y, 0.25, 0.95))
    belly = ramp(s.front, 0.25, 0.75) * ramp(0.62 - s.y, 0.0, 0.22) * ramp(0.34 - s.x, 0.0, 0.12)
    s.paint(s.used, blend(body, rgb("e6ecff"), belly))
    s.paint(ear, blend(rgb("4059cc"), rgb("f0a6c4"), ramp(s.front, 0.5, 0.9)))
    s.paint(wing, blend(rgb("7fd0ff"), rgb("d2f3ff"), ramp(s.x, 0.4, 0.8)), 0.1)
    face(s, eyes)
    return s


def eye_parts(s):
    """The eyeballs: dark islands with a bright glint, and all that lies on the same ball."""
    out = np.zeros_like(s.used)
    dark = s.used & (s.light < 0.11)
    at = np.stack([s.x, s.y, s.z], -1)
    for i in np.unique(s.c.island[s.used]):
        here = s.c.island == i
        if np.median(s.light[here]) > 0.10 or s.light[here].max() < 0.45:
            continue
        # The ball that fits the island best.
        q = at[here]
        fit = np.linalg.lstsq(np.c_[2 * q, np.ones(len(q))], (q * q).sum(1), rcond=None)[0]
        mid, r = fit[:3], np.sqrt(fit[3] + (fit[:3] ** 2).sum())
        out |= here | dark & (np.abs(np.linalg.norm(at - mid, axis=-1) - r) < r * 0.12)
        s.white |= here & (s.light > 0.45)
    return out


LOOKS = {"bat": bat}


def store_rest(path):
    """Adds each point's resting place to a model, or brings it up to date."""
    c = Creature(path)
    g = c.g
    blob = bytearray(c.bins[0])
    for p in c.parts:
        r = p["rest"]
        v = np.stack([r[:, 0] / 4 + 0.5, r[:, 1], r[:, 2] / 4 + 0.5, np.ones(len(r))], -1)
        raw = (np.clip(v, 0, 1) * 65535 + 0.5).astype(np.uint16).tobytes()
        at = p["prim"]["attributes"].get("COLOR_0")
        if at is not None:
            v = g["bufferViews"][g["accessors"][at]["bufferView"]]
            blob[v["byteOffset"]:v["byteOffset"] + len(raw)] = raw
            continue
        blob += b"\0" * (-len(blob) % 4)
        g["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": 34962})
        g["accessors"].append({"bufferView": len(g["bufferViews"]) - 1, "componentType": 5123, "normalized": True, "count": len(r), "type": "VEC4"})
        p["prim"]["attributes"]["COLOR_0"] = len(g["accessors"]) - 1
        blob += raw
    g["buffers"][0]["byteLength"] = len(blob)
    open(os.path.join(ROOT, g["buffers"][0]["uri"]), "wb").write(blob)
    json.dump(g, open(path, "w"))


def main():
    asked = sys.argv[1:] or list(LOOKS)
    for look in asked:
        LOOKS[look]().save(look)
    for f in sorted(os.listdir(ROOT)):
        if f.endswith(".gltf"):
            store_rest(f"{ROOT}/{f}")


if __name__ == "__main__":
    main()
