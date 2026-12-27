"""Performs a score with the recorded orchestra and writes a seamless loop.

A score is a list of Part and Hit. Notes are written "D5:2 A5:1.5 r:1 G3+B3+D4:4" (note or
chord, colon, beats; C4 is middle C). Everything is laid on a circle as long as the piece, so
what rings past the end is heard at the start and the loop has no seam."""
import os, re, subprocess, zlib
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, field
import numpy as np
import players
from players import SR, ROOT, PC

# Where each player sits (-1 left, 1 right), how far back (0 to 1), and level in the mix (dB).
SEAT = {
    "violins": (-0.55, 0.35, 0), "violin": (-0.25, 0.2, -1), "violas": (0.25, 0.4, -2), "cellos": (0.4, 0.35, 0), "bass": (0.25, 0.45, -1),
    "harp": (0.35, 0.45, 0), "flute": (-0.15, 0.5, -2), "piccolo": (-0.2, 0.5, -8), "oboe": (0.12, 0.5, -4), "clarinet": (-0.12, 0.55, -3), "bassoon": (0.18, 0.55, -3),
    "horn": (-0.4, 0.75, -1), "trumpet": (0.35, 0.8, -4), "trombone": (0.3, 0.8, -3), "tuba": (0.2, 0.8, -4),
    "timpani": (0.05, 0.85, 0), "glock": (-0.45, 0.7, -11), "marimba": (-0.4, 0.7, -5), "xylo": (-0.35, 0.7, -12),
}


def midi(n):
    m = re.fullmatch(r"([A-G])([#b]?)(-?\d)", n)
    return 12 * (int(m[3]) + 1) + PC[m[1]] + {"#": 1, "b": -1, "": 0}[m[2]]


def beats(d):
    """"1.5" or "2/3"."""
    a, _, b = d.partition("/")
    return float(a) / float(b or 1)


@dataclass
class Part:
    who: str
    at: float                 # beat the text starts on
    text: str
    dyn: object = 0.6         # 0 to 1, or [(beat from the part's start, level), ...]
    gain: float = 0.0
    attack: float = 0.09      # seconds a bowed or blown note takes to speak
    release: float = 0.22
    desks: int = 1            # 2 or 3: more players, each on a different recording
    legato: bool = True
    swell: float = 0.0        # each long note grows, then falls back, by this much
    shift: int = 0
    roll: float = 0.0         # seconds between the notes of a chord
    lead: bool = False        # carries the tune (only for the balance report)


@dataclass
class Hit:
    file: str
    at: float
    gain: float = 0.0
    pan: float = 0.0
    back: float = 0.8
    peak: bool = False        # line up the loudest moment (a cymbal swell), not the start
    cut: float = 0.0          # seconds after which it is damped


@dataclass
class Piece:
    name: str
    beats: float
    tempo: object             # one number, or [(beat, bpm), ...] held from each beat on
    parts: list = field(default_factory=list)
    lufs: float = -16.0
    hall: float = 1.0
    bar: float = 4
    loop: bool = True         # a sting plays once, and fades at its end
    ride: float = 0.35        # how much of the distance between quiet and loud passages is evened out


def clock(piece):
    """Beat -> seconds."""
    t = piece.tempo if isinstance(piece.tempo, list) else [(0, piece.tempo)]
    grid = np.arange(0, piece.beats + 0.25, 0.25)
    bpm = np.interp(grid, [b for b, _ in t], [v for _, v in t])
    secs = np.concatenate([[0], np.cumsum(0.25 * 60 / ((bpm[1:] + bpm[:-1]) / 2))])
    return lambda b: float(np.interp(b, grid, secs))


LIB = None
AUDIO = {}


def audio(path):
    if path not in AUDIO:
        AUDIO[path] = players.read(path)
    return AUDIO[path]


def choose(who, note, dyn, turn, desk):
    """A recording for this note: near in pitch, right in loudness, not the one just used."""
    files = LIB[who][1]
    if who.startswith("timpani"):
        return min(files, key=lambda f: (abs(f[1]["pitch"] - note), abs(players.layer_of(f[0]) - (1 + 3 * dyn)), (zlib.crc32(f[0].encode()) + turn) % 2))
    layers = sorted({players.layer_of(f) for f, _ in files})
    want = layers[min(len(layers) - 1, int(dyn * len(layers)))]
    names = sorted({m["pitch"].__round__() for _, m in files}, key=lambda p: (abs(p - note), p))
    near = names[min(desk, len(names) - 1)] if abs(names[min(desk, len(names) - 1)] - note) <= 5 else names[0]
    at = [f for f in files if round(f[1]["pitch"]) == near]
    best = min(abs(players.layer_of(f[0]) - want) for f in at)
    at = [f for f in at if abs(players.layer_of(f[0]) - want) == best]
    return at[turn % len(at)]


def resample(x, pos):
    """x at fractional positions (four-point Hermite)."""
    i = np.clip(pos.astype(np.int64), 1, len(x) - 3)
    f = (pos - i).astype(np.float32)[:, None]
    a, b, c, d = x[i - 1], x[i], x[i + 1], x[i + 2]
    return ((((d - a) * 0.5 + (b - c) * 1.5) * f + (a - 2.5 * b + 2 * c - 0.5 * d)) * f + (c - a) * 0.5) * f + b


def lengthen(x, a, b, need):
    """Repeat x[a:b] with crossfades until the sound is `need` samples long."""
    k = min(int(0.5 * SR), (b - a) // 3)
    up = np.sin(np.linspace(0, np.pi / 2, k, dtype=np.float32))[:, None]
    out = x[:b].copy()
    while len(out) < need:
        nxt = x[a:b]
        out = np.concatenate([out[:-k], out[-k:] * up[::-1] + nxt[:k] * up, nxt[k:]])
    return out


def level(d):
    """Loudness of a dynamic, in linear gain (0.1 is a whisper, 1 is all they have)."""
    return 10 ** ((-24 + 24 * min(1.0, max(0.0, d)) ** 0.75) / 20)


def play(part, secs, total, rng):
    kind = LIB[part.who][0]
    out = np.zeros((total, 2), np.float32)
    curve = part.dyn if isinstance(part.dyn, list) else [(0, part.dyn)]
    dyn = lambda b: float(np.interp(b - part.at, [p for p, _ in curve], [v for _, v in curve]))
    notes, b = [], part.at
    for tok in part.text.replace("|", " ").split():
        names, d = tok.split(":")
        accent = names.endswith("!")
        names = names.rstrip("!")
        if names != "r":
            notes.append((b, beats(d), [midi(n) + part.shift for n in names.split("+")], accent))
        b += beats(d)
    for turn, (b, d, chord, accent) in enumerate(notes):
        follows = turn + 1 < len(notes) and abs(notes[turn + 1][0] - b - d) < 1e-6
        for v, note in enumerate(chord):
            for desk in range(part.desks):
                level_now = dyn(b) + (0.18 if accent else 0)
                f, m = choose(part.who, note, min(0.999, level_now), turn + v + desk, desk)
                x = audio(f)
                ratio = 2 ** ((note - m["pitch"] + rng.normal(0, 0.025) + (0.05 * (-1) ** desk if desk else 0)) / 12)
                late = float(np.clip(rng.normal(0, 0.008), -0.02, 0.02)) + desk * 0.011 + v * part.roll
                start, stop = secs(b) + late, secs(min(b + d, b + d)) + late
                if kind == "sus":
                    # Come in just before the note speaks, so slow bows still land on the beat.
                    lead = int(part.attack * SR * ratio)
                    a = max(m["start"], m["ready"] - lead)
                    start -= part.attack * 0.55
                    hold = stop - start + (0.05 if follows and part.legato else -0.04 if not part.legato else 0)
                    n = int((hold + part.release) * SR)
                    need = int(n * ratio) + a + 8
                    if need > m["end"]:
                        lo = min(m["ready"] + int(0.4 * SR), m["end"] - SR)
                        x = lengthen(x, max(lo, 1), m["end"], need)
                else:
                    a = max(0, m["start"] - 60)
                    start -= min(0.05, (m["ready"] - m["start"]) / SR * 0.6)
                    n = int((len(x) - a - 8) / ratio)
                    if kind == "ring" and part.who.startswith("harp"):
                        n = min(n, int((stop - start + 2.5) * SR))
                if n < 64:
                    continue
                y = resample(x, a + np.arange(n) * ratio)
                env = np.ones(n, np.float32)
                k = min(n, max(32, int((part.attack if kind == "sus" else 0.001) * SR)))
                env[:k] = np.sin(np.linspace(0, np.pi / 2, k)) ** (1.0 if kind == "sus" else 2)
                k = min(n, int((part.release if kind == "sus" else 0.08) * SR))
                env[-k:] *= np.cos(np.linspace(0, np.pi / 2, k)) ** 2
                t = np.linspace(0, 1, n)
                if kind == "sus":
                    span = np.linspace(b, b + d, 9)
                    lv = np.array([level(dyn(q) + (0.18 if accent else 0)) for q in span])
                    env *= np.interp(t, np.linspace(0, 1, 9), lv).astype(np.float32)
                    if part.swell and d >= 2:
                        env *= (1 + part.swell * (np.sin(np.pi * t ** 0.8) - 0.5)).astype(np.float32)
                else:
                    env *= level(level_now)
                g = 0.09 / (m["rms"] + 1e-6) * 10 ** (rng.normal(0, 0.4) / 20) / part.desks ** 0.5
                at = int(start * SR)
                add(out, y * (env * g)[:, None], at)
    return out


def add(out, y, at):
    """Add y onto the circle."""
    n = len(out)
    at %= n
    while len(y):
        k = min(len(y), n - at)
        out[at: at + k] += y[:k]
        y, at = y[k:], 0


def seat(x, pan, width=0.55):
    mid, side = x.mean(1), (x[:, 0] - x[:, 1]) * 0.5 * width
    a = (pan * 0.8 + 1) * np.pi / 4
    return np.stack([mid * np.cos(a) * 1.414 + side, mid * np.sin(a) * 1.414 - side], 1).astype(np.float32)


def hall(seconds=2.3, seed=5):
    """An impulse response: early reflections, then a tail whose highs die first."""
    rng = np.random.default_rng(seed)
    n = int(SR * (seconds + 0.7))
    t = np.arange(n) / SR
    f = np.fft.rfftfreq(n, 1 / SR)
    ir = np.zeros((n, 2))
    for lo, hi, rt in [(90, 250, 1.1), (250, 700, 1.08), (700, 2000, 1.0), (2000, 5000, 0.72), (5000, 11000, 0.42)]:
        for c in (0, 1):
            s = np.fft.rfft(rng.normal(size=n))
            band = 1 / (1 + (lo / np.maximum(f, 1)) ** 6) / (1 + (f / hi) ** 6)
            ir[:, c] += np.fft.irfft(s * band, n) * 10 ** (-3 * t / (seconds * rt)) * (1 - np.exp(-t / 0.03))
    ir = np.roll(ir, int(0.022 * SR), 0)
    ir[: int(0.022 * SR)] = 0
    ir /= np.sqrt((ir ** 2).sum(0)).mean()
    early = np.zeros((n, 2))
    for ms, g, p in [(13, .5, -.6), (19, .45, .7), (27, .4, .2), (34, .33, -.8), (43, .3, .5), (56, .24, -.3), (71, .18, .8)]:
        early[int(ms / 1000 * SR)] += g * np.array([1 - p, 1 + p]) / 2
    return early, ir


def circular(x, h):
    n = len(x)
    if len(h) > n:
        h = h[:n]
    return np.stack([np.fft.irfft(np.fft.rfft(x[:, c]) * np.fft.rfft(h[:, c], n), n) for c in (0, 1)], 1)


def shape(x, bands):
    """A gentle equaliser: [(Hz, dB, octaves wide)], and nothing below 32 Hz."""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    lf = np.log2(np.maximum(f, 1))
    db = sum(g * np.exp(-0.5 * ((lf - np.log2(hz)) / w) ** 2) for hz, g, w in bands)
    h = 10 ** (db / 20) / np.sqrt(1 + (32 / np.maximum(f, 1)) ** 8)
    return np.stack([np.fft.irfft(np.fft.rfft(x[:, c]) * h, len(x)) for c in (0, 1)], 1)


def ride(x, much):
    """Bring quiet passages up and loud ones down, slowly, as a hand on the fader would."""
    hop = SR // 10
    p = np.array([(s ** 2).mean() for s in np.array_split(x, len(x) // hop)])
    n = len(p)
    k = np.hanning(61); k /= k.sum()
    p = np.convolve(np.concatenate([p[-30:], p, p[:30]]), k, "valid")
    db = -much * 10 * np.log10(np.maximum(p, p.max() * 1e-4) / p.max())
    return x * 10 ** (np.interp(np.arange(len(x)) / len(x) * n, np.arange(n) + 0.5, db, period=n) / 20)[:, None]


def limit(x, top=0.84):
    """Turn down what would go over, 5 ms ahead and slowly back (around the loop)."""
    hop = 64
    n = len(x) // hop + 1
    pk = np.abs(np.pad(x, ((0, n * hop - len(x)), (0, 0)))).max(1).reshape(n, hop).max(1)
    need = np.minimum(1, top / np.maximum(pk, 1e-9))
    w = 7
    need = np.min([np.roll(need, s) for s in range(-w, w + 1)], 0)
    g, cur = np.ones(n), 1.0
    for _ in range(2):
        for i in range(n):
            cur = min(need[i], cur + (1 - cur) * 0.006)
            g[i] = cur
    k = np.hanning(2 * w + 3); k /= k.sum()
    g = np.convolve(np.concatenate([g[-w - 1:], g, g[: w + 1]]), k, "valid")
    return x * np.interp(np.arange(len(x)), np.arange(n) * hop + hop / 2, g, period=n * hop)[:, None], float(20 * np.log10(g.min()))


def loudness(path_or_audio):
    cmd = ["ffmpeg", "-hide_banner", "-nostats"]
    if isinstance(path_or_audio, str):
        r = subprocess.run(cmd + ["-i", path_or_audio, "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True)
        e = r.stderr
    else:
        r = subprocess.run(cmd + ["-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-af", "ebur128=peak=true", "-f", "null", "-"], input=path_or_audio.astype(np.float32).tobytes(), capture_output=True)
        e = r.stderr.decode()
    e = e[e.rindex("Summary"):]
    return tuple(float(re.search(k + r":\s+(-?[\d.]+|-inf)", e)[1]) for k in ("I", "LRA", "Peak"))


def one(job):
    global LIB
    part, tempo_piece, total, seed = job
    if LIB is None:
        LIB = tuned(players.library())
    secs = clock(tempo_piece)
    rng = np.random.default_rng(seed)
    if isinstance(part, list):
        out = np.zeros((total, 2), np.float32)
        for h in part:
            x = audio(os.path.join(ROOT, h.file))
            e = np.sqrt(np.convolve((x ** 2).mean(1), np.ones(441) / 441, "same"))
            a = int(np.argmax(e > e.max() * 0.02))
            lead = int(e.argmax()) if h.peak else a
            x = x[a:] * (0.3 / np.abs(x).max()) * 10 ** ((h.gain + rng.normal(0, 0.5)) / 20)
            if h.cut:
                n = min(len(x), int((h.cut + 0.4) * SR))
                x = x[:n] * np.clip((n - np.arange(n)) / (0.4 * SR), 0, 1)[:, None] ** 2
            add(out, x.astype(np.float32), int((secs(h.at) + rng.normal(0, 0.004)) * SR) - (lead - a))
        return seat(out, part[0].pan, 0.9), part[0].back
    pan, back, db = SEAT[re.sub(r"_.*", "", part.who)]
    return seat(play(part, secs, total, rng), pan) * 10 ** ((db + part.gain) / 20), back


def tuned(lib):
    """Measured pitches, with octave slips put right; the timpani have none in their names."""
    out = {}
    for who, (kind, files) in lib.items():
        if who.startswith("timpani"):
            fixed = []
            for f, m in files:
                x = players.read(f)[m["ready"] + 2000:][: 2 * SR].mean(1)
                s = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 19))
                hz = SR / (1 << 19)
                lo, hi = int(70 / hz), int(200 / hz)
                fixed.append((f, {**m, "pitch": 69 + 12 * np.log2((lo + s[lo:hi].argmax()) * hz / 440)}))
            out[who] = (kind, fixed)
            continue
        octave = np.median([round((m["pitch"] - m["named"]) / 12) * 12 for _, m in files])
        fixed = []
        for f, m in files:
            c = m["pitch"] - m["named"] - octave
            c -= round(c / 12) * 12
            fixed.append((f, {**m, "pitch": m["named"] + octave + (c if abs(c) < 0.45 else 0.0)}))
        out[who] = (kind, fixed)
    return out


def perform(piece, out, workers=8):
    total = int(round(clock(piece)(piece.beats) * SR))
    dry, wet = np.zeros((total, 2)), np.zeros((total, 2))
    groups = {}
    for h in piece.parts:
        if isinstance(h, Hit):
            groups.setdefault((h.pan, h.back), []).append(h)
    parts = [p for p in piece.parts if isinstance(p, Part)] + list(groups.values())
    jobs = [(p, Piece(piece.name, piece.beats, piece.tempo), total, 100 + i) for i, p in enumerate(parts)]
    tune, rest = np.zeros(total), np.zeros(total)
    with ProcessPoolExecutor(workers) as ex:
        for p, (x, back) in zip(parts, ex.map(one, jobs)):
            dry += x * (1 - 0.45 * back)
            wet += x * (0.35 + 0.65 * back)
            if isinstance(p, Part) and p.lead:
                tune += x.mean(1)
            else:
                rest += x.mean(1)
    early, tail = hall()
    y = dry + circular(wet, early) * 0.35 + circular(wet, tail) * 0.42 * piece.hall
    y = shape(y, [(260, -1.5, 0.8), (3500, 1.0, 1.0), (9000, 2.5, 1.0)])
    if piece.loop:
        y = ride(y, piece.ride)
    else:
        k = int(1.2 * SR)
        y[-k:] *= np.cos(np.linspace(0, np.pi / 2, k))[:, None] ** 2
        y[:64] *= np.linspace(0, 1, 64)[:, None]
    cuts = 0
    for _ in range(3):
        y *= 10 ** ((piece.lufs - loudness(y)[0]) / 20)
        y, cut = limit(y)
        cuts += cut
    enc = ["-c:a", "libvorbis", "-q:a", "5"] if out.endswith(".ogg") else []
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", *enc, out], input=y.astype(np.float32).tobytes(), check=True)
    i, lra, pk = loudness(out)
    # How far the tune stands above the rest where the ear listens for it (500 Hz to 4 kHz).
    f = np.fft.rfftfreq(total, 1 / SR)
    band = (f > 500) & (f < 4000)
    tune, rest = (np.fft.irfft(np.fft.rfft(x) * band, total) for x in (tune, rest))
    secs = clock(piece)
    db = lambda x: 10 * np.log10((x ** 2).mean() + 1e-9)
    edges = [int(secs(b) * SR) for b in np.arange(0, piece.beats + 0.01, 2 * piece.bar)]
    print(f"{piece.name}: {total / SR:.2f} s, {i:.1f} LUFS, range {lra:.1f}, peak {pk:.1f} dB, limiter {cuts:.1f} dB")
    print("  tune over the rest, every two bars:", " ".join(f"{db(tune[a:b]) - db(rest[a:b]):+.0f}" for a, b in zip(edges, edges[1:])), flush=True)
    return y
