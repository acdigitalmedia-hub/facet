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
forwards from -2 to 2 heights, up from 0 to 1; its alpha is 0 where it glows), so that frost and cracks stay on the body as it moves.
Needs numpy and Pillow.
"""
import json, os, sys
sys.dont_write_bytecode = True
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


def recolor(model, keys, eyes="1d1a2b"):
    """Paints a sheet by its old colours: each spot gets the new colour of the old one it is
    nearest to. A key is (old, new) or (old, new, kind); `new` may be two colours, foot and top."""
    s = Sheet(model)
    look = lambda c: np.stack([c @ [0.3, 0.59, 0.11], (c[..., 0] - c[..., 1]) * 2.2, (c[..., 1] - c[..., 2]) * 2.2], -1)
    olds = np.array([look(rgb(k[0])) for k in keys])
    nearest = ((look(s.first)[..., None, :] - olds) ** 2).sum(-1).argmin(-1)
    ball = eye_parts(s) if eyes else np.zeros_like(s.used)
    s.old = {}
    for i, k in enumerate(keys):
        here = (nearest == i) & ~ball
        new = [rgb(c) for c in k[1].split()]
        s.paint(here, blend(new[0], new[-1], ramp(s.y, 0.15, 0.85)), 0.6, k[2] if len(k) > 2 else HIDE)
        s.old[k[0]] = here & s.used
    if eyes:
        s.paint(ball, rgb(eyes), 0.2, FACE)
        s.color[ball & s.white] = 1
    return s


TEETH, MOUTH = ("827c58", "fff3d6", FACE), ("42112f", "d8477f", FACE)


def belly(s, where, color, wide=0.30, high=0.55):
    """A lighter front."""
    t = ramp(s.front, 0.25, 0.75) * ramp(high - s.y, 0.0, 0.2) * ramp(wide - s.x, 0.0, 0.12) * where
    s.color = blend(s.color, rgb(color), t)
    return s


def beetle():
    s = recolor("Cyclops", [("7d6440", "e23c58 ff7c78"), ("7d7751", "ffe2b8"), ("1c1b1a", "6b2436"), MOUTH])
    return belly(s, s.old["7d6440"], "ffc4a0")


def runner():
    s = recolor("Deer", [("443327", "ff7a14 ffb04c"), ("2e180a", "a8401a"), ("6a6348", "ffefcf"), ("1f1f1f", "53303a"), MOUTH])
    return belly(s, s.old["443327"], "fff0d2", 0.26, 0.6)


def brute():
    s = recolor("GreenDemon", [("1f603f", "12a6a8 38d6cc"), ("787444", "fff0cc"), ("141c18", "0c5a68"), ("3f153f", "d8477f", FACE)])
    return belly(s, s.old["1f603f"], "b4f4e4")


def armored():
    s = recolor("Crab", [("541e1e", "c81f3c ee4a4e"), ("351111", "9c1836 cc2c48"), TEETH, ("381130", "d8477f", FACE), ("0d0707", "4a1230")])
    return belly(s, s.old["541e1e"], "ffb48c", 0.3, 0.45)


def swarm():
    return recolor("Bee", [("665a18", "ffcc14 ffee58"), ("181818", "2e1c34"), ("175b60", "9cf0ff d4fbff"), ("82825d", "fff3d6", FACE), ("510d49", "d8477f", FACE)])


def golem():
    return recolor("Yeti", [("839299", "5c9cf0 d8ecff"), ("316276", "2f9be0 5cc4f8"), ("1c4757", "1b6cc0 3a94e0"), ("0b0b0b", "123a78"), ("380f45", "8a4ae0", FACE), ("827e52", "fff3d6", FACE)])


def wraith():
    return recolor("Ghost", [("7e7e7e", "10a4d0 a8f0ff"), ("1c1c1c", "1c3a5c", FACE), ("908d6e", "fff3d6", FACE), ("61284a", "d8477f", FACE)])


def hydra():
    s = recolor("YellowDragon", [("645324", "ffbc10 fff070"), ("857550", "fff0cc"), ("2c280e", "d0481c f07030"), ("42112f", "d8477f", FACE), ("0b0a08", "8a3a18")])
    return belly(s, s.old["645324"], "fff0b0")


def hydraling():
    s = recolor("Alien", [("401a53", "8a34e0 b466ff"), ("6d6647", "fff3d6", FACE), ("2d0d36", "6420b8"), ("070607", "2c1450")])
    return belly(s, s.old["401a53"], "e6c0ff")


def leviathan():
    s = recolor("Cthulhu", [("2b412c", "1c48b4 3a78e0"), ("3d5a3f", "2c9cd0 6cd4f4"), ("816f0d", "ffb41c", FACE), ("1f2d19", "14307c"), ("e0e0d0", "ffffff", FACE)], eyes=None)
    pupil = s.old["816f0d"] & (s.light < 0.2)
    s.paint(pupil, rgb("2c1810"), 0.2, FACE)
    return s


def shade(new="8a68e0 cdb8ff", socket="4a1c9c"):
    s = recolor("Skull", [("7b7652", new), ("353629", socket)], eyes=None)
    # Light burns in the sockets: where the first sheet is dark, smoothed.
    dark = np.where(s.used, np.clip((0.40 - s.light) / 0.22, 0, 1), 0)
    for _ in range(10):
        dark = (dark + sum(np.roll(dark, d, a) for d in (2, -2) for a in (0, 1))) / 5
    dark = ramp(dark, 0.25, 0.75) * s.used
    s.color = blend(s.color, rgb(socket), dark)
    s.kind = np.where(s.used, 1 - dark, s.kind)
    return s


def mender():
    s = recolor("Tree", [("3d2d1b", "d4c0a0 fff4dc"), ("23160c", "6c4428"), ("0d0c0c", "40281c"), ("574b21", "fff3d6", FACE), ("4a1a22", "d8477f", FACE)])
    bud = s.used & ((s.y > 0.78) | (s.x > 0.36))
    s.paint(bud, blend(rgb("8ed050"), rgb("c8ff70"), ramp(np.maximum(s.y - 0.42, s.x), 0.4, 0.55)), 0.4)
    s.kind[bud] = (1 - 0.75 * ramp(np.maximum(s.y - 0.42, s.x), 0.38, 0.52))[bud]
    return s


def guardian():
    s = recolor("Panda", [("707070", "b8c8f4 f4f8ff"), ("545453", "b8c4e4 e4ecff"), ("201f20", "2c2c58 46468a"), ("3e1a39", "d8477f", FACE), ("85825f", "fff3d6", FACE)])
    # The dark band over a panda's shoulders, which also shows it on snow.
    wave = 0.03 * np.sin(s.x * 24)
    band = ramp(s.y + wave, 0.30, 0.35) * (1 - ramp(s.y + wave, 0.60, 0.65)) * (1 - ramp(s.front, 0.0, 0.35))
    s.color = blend(s.color, rgb("3a3a76"), band * (s.kind == HIDE) * (s.old["707070"] | s.old["545453"]))
    return s


def imp():
    s = recolor("Demon", [("561a1b", "f03a18 ff6a2c"), ("32100f", "a81c1c"), ("756d53", "fff0cc"), ("443f2e", "9c5a3c"), ("161413", "501428"), MOUTH])
    return belly(s, s.old["561a1b"], "ffc070")


def brood():
    s = recolor("Alien_Tall", [("356468", "1c88e4 58bcff"), ("45034f", "d23cc8 ff7ce4"), ("132325", "1c5c90"), ("100027", "6c1c98"), ("827341", "fff3d6", FACE)])
    return belly(s, s.old["356468"], "e0f8ff")


def warded():
    return recolor("Cactus", [("234617", "44d49c 9cf8cc"), ("5d1d65", "ff5cb0 ff9cd4"), ("6f6a44", "ffc42c"), ("271b05", "1c6c5c"), ("450d2c", "d8477f", FACE), ("0d0d0d", "1c4c4c")])


def seams(s, across, seed, tall=1.0):
    """How far each spot is from the nearest seam between random plates (0 on it), and each
    plate's own number, 0 to 1. `across` is how many plates fit in the creature's height,
    `tall` how much taller than wide they are."""
    at = np.stack([s.x, s.y / tall, s.z], -1)[s.used] * across
    rng = np.random.default_rng(seed)
    n = int(across * 2 + 6)
    lattice = np.stack(np.meshgrid(*[np.arange(-2, n)] * 3, indexing="ij"), -1).reshape(-1, 3)
    points = lattice + [0, 0, -n / 2] + rng.random(lattice.shape)
    best, next_, which = np.full(len(at), 9.0), np.full(len(at), 9.0), np.zeros(len(at), int)
    lo, hi = at.min(0) - 1.5, at.max(0) + 1.5
    for i in np.nonzero(((points > lo) & (points < hi)).all(1))[0]:
        d = np.linalg.norm(at - points[i], axis=1)
        closer = d < best
        next_ = np.where(closer, best, np.minimum(next_, d))
        which[closer] = i
        best = np.minimum(best, d)
    gap, plate = np.full(s.used.shape, 9.0), np.zeros(s.used.shape)
    gap[s.used], plate[s.used] = next_ - best, rng.random(len(points))[which]
    return gap, plate


def light_up(s, amount, color):
    """Makes spots glow, 0 to 1, in the look's own light (`glow_of` in creatures.rs)."""
    amount = np.clip(amount, 0, 1) * s.used
    s.color = blend(s.color, rgb(color), amount)
    s.kind = np.where(amount > 0.02, np.minimum(s.kind, 1 - amount), s.kind)
    return s


def dread_guardian():
    """Black and gold, with golden eyes."""
    s = recolor("Panda", [("707070", "17141f 2e2a3c"), ("545453", "14111c 292536"), ("201f20", "e89c14 ffd050"), ("3e1a39", "ff9c30", FACE), ("85825f", "fff0c0", FACE)], eyes="ffc020")
    wave = 0.035 * np.abs(((s.x * 9) % 2) - 1)
    for low in (0.33, 0.60):
        band = ramp(s.y + wave, low, low + 0.012) * (1 - ramp(s.y + wave, low + 0.035, low + 0.047)) * (1 - ramp(s.front, 0.1, 0.4))
        s.color = blend(s.color, rgb("ffc438"), band * (s.kind == HIDE))
        light_up(s, band * (s.kind == HIDE) * 0.8, "ffb020")
    ball = eye_parts(s)
    return light_up(s, ball * 0.75 * ~s.white, "ffc020")


def hellion():
    """Charred, with lava showing through the cracks."""
    s = recolor("Demon", [("561a1b", "2a171b 432428"), ("32100f", "26141a"), ("756d53", "ff9c2c ffe080"), ("443f2e", "6c2c20"), ("161413", "1c1014"), MOUTH], eyes="ffb020")
    gap, plate = seams(s, 5.0, 4)
    hide = s.old["561a1b"] | s.old["32100f"]
    s.color = np.where(hide[..., None], s.color * (0.75 + 0.5 * plate)[..., None], s.color)
    light_up(s, hide * (0.45 * (1 - ramp(gap, 0.05, 0.30)) * ramp(0.95 - s.y, 0, 0.5)), "c02c08")
    light_up(s, hide * (1 - ramp(gap, 0.03, 0.11)), "ff7a18")
    return light_up(s, eye_parts(s) * 0.8 * ~s.white, "ffb020")


def archmender():
    """Silver bark, with green light in its hollows."""
    s = recolor("Tree", [("3d2d1b", "7c90a8 d8e8f4"), ("23160c", "44586c"), ("0d0c0c", "20303c"), ("574b21", "f4fff0", FACE), ("4a1a22", "3cff8c", FACE)], eyes="0c4c34")
    # The grain of the bark is its hollows: light runs along the darkest strokes.
    grain = np.clip((0.150 - s.light) / 0.045, 0, 1) * s.old["3d2d1b"]
    light_up(s, ramp(grain, 0.2, 0.9) * 0.9, "58ff9c")
    gap, plate = seams(s, 4.2, 5, 3.0)
    split = s.old["3d2d1b"] * ramp(plate, 0.25, 0.5) * (1 - ramp(np.abs(s.y - 0.38), 0.18, 0.30))
    light_up(s, split * (1 - ramp(gap, 0.04, 0.13)), "58ff9c")
    light_up(s, s.old["23160c"] * 0.55, "2cd47c")
    bud = s.used & ((s.y > 0.78) | (s.x > 0.36))
    return light_up(s, bud * ramp(np.maximum(s.y - 0.42, s.x), 0.36, 0.48), "8cffb8")


def ironclad():
    """Steel plates with ice-blue light in the seams."""
    s = recolor("Crab", [("541e1e", "5c6c84 a8b8cc"), ("351111", "4c5a70 8c9cb4"), TEETH, ("381130", "4cc4ff", FACE), ("0d0707", "28344c")], eyes="0c3c64")
    gap, plate = seams(s, 3.2, 11)
    hide = s.old["541e1e"] | s.old["351111"]
    s.color = np.where(hide[..., None], s.color * (0.70 + 0.55 * plate)[..., None], s.color)
    # A bright edge on every plate, then the seam.
    s.color = blend(s.color, rgb("f4faff"), hide * 0.75 * (1 - ramp(np.abs(gap - 0.085), 0.01, 0.035)))
    return light_up(s, hide * (1 - ramp(gap, 0.02, 0.06)), "58d0ff")


def elder_shade():
    """A skull of violet glass with burning eyes."""
    s = shade("260c78 7c34e8", "ff48f0")
    gap, plate = seams(s, 4.0, 7)
    s.color = np.where((s.kind > 0.9)[..., None], s.color * (0.72 + 0.62 * plate)[..., None], s.color)
    s.color = blend(s.color, rgb("b884ff"), (s.kind > 0.9) * 0.6 * (1 - ramp(gap, 0.02, 0.09)))
    return s


def flat(cells):
    """A sheet for one of the "Ultimate" models: these point at plain squares of a shared sheet.
    `cells` gives the squares (column, row) their new colours."""
    px = np.zeros((256, 256, 4))
    px[..., :3], px[..., 3] = (np.asarray(Image.open(f"{ROOT}/UM_Atlas.png").convert("RGB").resize((256, 256), Image.BOX)) / 255) ** 0.8, HIDE
    for (x, y), new in cells.items():
        color, kind = new if isinstance(new, tuple) else (new, HIDE)
        px[y * 8:y * 8 + 8, x * 8:x * 8 + 8] = [*rgb(color), kind]

    class Done:
        def save(self, name):
            Image.fromarray((np.clip(px, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(f"{ROOT}/skins/{name}.png", optimize=True)
    return Done()


EYE = ("ffffff", FACE)

LOOKS = {
    "guardian_elite": dread_guardian, "imp_elite": hellion, "mender_elite": archmender,
    "armored_elite": ironclad, "shade_elite": elder_shade,
    "beetle": beetle, "runner": runner, "brute": brute, "armored": armored, "swarm": swarm, "bat": bat,
    "golem": golem, "wraith": wraith, "hydra": hydra, "hydraling": hydraling, "leviathan": leviathan,
    "shade": shade, "mender": mender, "guardian": guardian, "imp": imp, "brood": brood, "warded": warded,
    "slime": lambda: flat({(2, 15): "c0f418", (1, 15): "fbffd8"}),
    "slimelet": lambda: flat({(2, 15): "ccf83c", (1, 15): "ffffff"}),
    "sporeling": lambda: flat({(2, 10): "fff6e8", (5, 10): "ff6c1c", (1, 10): EYE}),
    "revenant": lambda: flat({(2, 12): "50b0d4", (3, 12): "2c6c9c", (11, 12): "fff0d0", (4, 12): "7c4c38", (5, 12): "f03c78", (10, 12): "e4ecf8", (9, 12): "b87c48"}),
    "ninja": lambda: flat({(2, 11): "4446b8", (3, 11): "f8d0a0", (6, 11): "e4ecf8", (4, 11): "f02c3c", (1, 11): EYE, (5, 11): "ff4c3c"}),
    "gremlin": lambda: flat({(2, 27): "b4e030", (3, 27): "9c48b8", (6, 27): "ffc42c", (1, 27): EYE, (4, 27): "ffe0b8"}),
    "phantom": lambda: flat({(2, 25): "6c44c8", (3, 25): "f0e8ff"}),
    "mushking": lambda: flat({(2, 10): "fff8f0", (3, 10): "1c98ec", (1, 10): EYE, (4, 10): "94c83c"}),
    "drake": lambda: flat({(2, 24): "ffd428", (3, 24): "d04c30", (1, 24): EYE, (4, 24): "fff0d0"}),
    "dragon": lambda: flat({(2, 24): "ff5c1c", (3, 24): "b02850", (1, 24): EYE, (4, 24): "fff0d0"}),
    "warlord": lambda: flat({(2, 12): "9cd830", (3, 12): "4c9c3c", (8, 12): "2c8cf0", (10, 12): "e4ecf8", (9, 12): "b87c48", (4, 12): "8c5838", (1, 12): EYE, (6, 12): "8c2c5c", (5, 12): "f05c8c", (7, 12): "ffc42c"}),
}


# Eye sockets that the sheet has no spot of its own for: how far to the side, how high, how wide,
# and from how far back to how far forward. Their points glow.
SOCKETS = {"UM_GhostSkull": (0.103, 0.532, 0.070, -0.10, 0.14)}


def store_rest(path):
    """Adds each point's resting place to a model, or brings it up to date."""
    c = Creature(path)
    g = c.g
    blob = bytearray(c.bins[0])
    for p in c.parts:
        r = p["rest"]
        v = np.stack([r[:, 0] / 4 + 0.5, r[:, 1], r[:, 2] / 4 + 0.5, np.ones(len(r))], -1)
        if at := SOCKETS.get(os.path.basename(path)[:-5]):
            near = np.hypot(np.abs(r[:, 0]) - at[0], r[:, 1] - at[1]) < at[2]
            v[near & (r[:, 2] > at[3]) & (r[:, 2] < at[4]), 3] = 0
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
