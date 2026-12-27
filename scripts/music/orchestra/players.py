"""The orchestra: loads the VSCO 2 Community Edition recordings (CC0) and plays single notes.

Every recording is measured once (real pitch, where the sound starts, how loud it is), because
the file names are an octave off and the players were never perfectly in tune or even."""
import json, os, re, wave
from concurrent.futures import ProcessPoolExecutor
import numpy as np

SR = 44100
ROOT = os.path.expanduser(os.environ.get("VSCO", "~/.cache/facet-orchestra/vsco"))
CACHE = os.path.join(os.path.dirname(ROOT), "work", "measured.json")
PC = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}

# name: (folder, pattern a file must match, kind, layers soft to loud)
SETS = {
    "violins": ("Strings/Violin Section/susVib", "", "sus"),
    "violins_trem": ("Strings/Violin Section/Trem", "", "sus"),
    "violins_spic": ("Strings/Violin Section/Spic", "", "hit"),
    "violins_pizz": ("Strings/Violin Section/Pizz", "", "hit"),
    "violin": ("Strings/Solo Violin/Arco Vib", "", "sus"),
    "violas": ("Strings/Viola Section/susvib", "", "sus"),
    "violas_trem": ("Strings/Viola Section/trem", "", "sus"),
    "violas_spic": ("Strings/Viola Section/spic", "", "hit"),
    "violas_pizz": ("Strings/Viola Section/pizz", "", "hit"),
    "cellos": ("Strings/Cello Section/susvib", "", "sus"),
    "cellos_trem": ("Strings/Cello Section/trem", "", "sus"),
    "cellos_spic": ("Strings/Cello Section/spic", "", "hit"),
    "cellos_pizz": ("Strings/Cello Section/pizzT", "", "hit"),
    "bass": ("Strings/Solo Contrabass/SusVib", "", "sus"),
    "bass_trem": ("Strings/Solo Contrabass/Trem", "", "sus"),
    "bass_spic": ("Strings/Solo Contrabass/Spic", "", "hit"),
    "bass_pizz": ("Strings/Solo Contrabass/Pizz", "", "hit"),
    "harp": ("Strings/Harp", "", "ring"),
    "flute": ("Woodwinds/Flute/susvib", "", "sus"),
    "flute_exp": ("Woodwinds/Flute/expvib", "", "sus"),
    "flute_stac": ("Woodwinds/Flute/stac", "", "hit"),
    "piccolo": ("Woodwinds/Piccolo/Sus", "", "sus"),
    "oboe": ("Woodwinds/Oboe/Vib", "", "sus"),
    "oboe_stac": ("Woodwinds/Oboe/Stacc", "", "hit"),
    "clarinet": ("Woodwinds/Clarinet/susLong", "", "sus"),
    "clarinet_stac": ("Woodwinds/Clarinet/stac", "", "hit"),
    "bassoon": ("Woodwinds/Bassoon/vib", "", "sus"),
    "bassoon_stac": ("Woodwinds/Bassoon/stac", "", "hit"),
    "horn": ("Brass/F Horn/sus", "", "sus"),
    "horn_stac": ("Brass/F Horn/stac", "", "hit"),
    "trumpet": ("Brass/Trumpet/susvib", "", "sus"),
    "trumpet_plain": ("Brass/Trumpet/sus", "", "sus"),
    "trumpet_stac": ("Brass/Trumpet/stac", "", "hit"),
    "trombone": ("Brass/Tenor Trombone/sus", "", "sus"),
    "trombone_stac": ("Brass/Tenor Trombone/stac", "", "hit"),
    "tuba": ("Brass/Tuba/sus", "", "sus"),
    "tuba_stac": ("Brass/Tuba/stac", "", "hit"),
    "glock": ("Percussion/Glock", "", "ring"),
    "marimba": ("Percussion/Marimba", "", "ring"),
    "xylo": ("Percussion/Xylo", "", "ring"),
    "timpani": ("Percussion/Timpani", "", "ring"),
    "timpani_roll": ("Percussion/Timpani/Rolls", "", "sus"),
}


def read(path):
    """A WAV file as float32 stereo at 44.1 kHz."""
    with wave.open(path) as w:
        n, ch, width, sr = w.getnframes(), w.getnchannels(), w.getsampwidth(), w.getframerate()
        b = np.frombuffer(w.readframes(n), np.uint8)
    if width == 2:
        x = b.view("<i2").astype(np.float32) / 32768
    else:
        b = b.reshape(-1, 3)
        x = (b[:, 0].astype(np.int32) << 8 | b[:, 1].astype(np.int32) << 16 | b[:, 2].astype(np.int32) << 24).astype(np.float32) / 2147483648
    x = x.reshape(-1, ch)
    x = np.repeat(x, 2, 1) if ch == 1 else x[:, :2]
    if sr != SR:
        t = np.arange(int(len(x) * SR / sr)) * sr / SR
        x = np.stack([np.interp(t, np.arange(len(x)), x[:, c]) for c in (0, 1)], 1).astype(np.float32)
    return x


def named(path):
    """The note in a file name, as if C3 were middle C (how this library counts)."""
    m = re.findall(r"_([A-G])(#?)(\d)(?=[_.])", os.path.basename(path)) or re.findall(r"(?:^|_)([A-G])(#?)(\d)(?=[_.])", os.path.basename(path))
    if not m:
        return None
    n, s, o = m[-1]
    return 12 * (int(o) + 2) + PC[n] + (1 if s else 0)


def pitch(x, guess):
    """The sounding pitch as a fractional MIDI note, near `guess` or an octave from it."""
    n = 1 << 16
    seg = x[: n].mean(1)
    seg = np.pad(seg, (0, n - len(seg))) * np.hanning(n)
    spec = np.abs(np.fft.rfft(seg, 4 * n))
    hz = SR / (4 * n)
    best = (-1, guess)
    for octave in (-12, 0, 12):
        for cents in range(-70, 71, 5):
            f = 440 * 2 ** ((guess + octave + cents / 100 - 69) / 12)
            # Harmonics present, less what sits halfway between them (an octave too low).
            s = 0.0
            for h in range(1, 9):
                k = f * h / hz
                if k + 3 > len(spec):
                    break
                w = max(1, int(k * 0.0012))
                s += (np.log1p(spec[int(k) - w: int(k) + w + 2].max()) - 0.8 * np.log1p(spec[int(k - f / hz / 2) - w: int(k - f / hz / 2) + w + 2].max())) / h ** 0.5
            if s > best[0]:
                best = (s, guess + octave + cents / 100)
    # Fine: the strongest of the first harmonics, by its exact peak.
    f = 440 * 2 ** ((best[1] - 69) / 12)
    num = den = 0.0
    for h in range(1, 7):
        lo, hi = int(f * h * 0.985 / hz), int(f * h * 1.015 / hz) + 2
        if hi >= len(spec):
            break
        k = lo + int(spec[lo:hi].argmax())
        a, b, c = spec[k - 1: k + 2]
        k += 0.5 * (a - c) / (a - 2 * b + c + 1e-12)
        w = b * h ** 0.5
        num += w * 12 * np.log2(k * hz / h / 440)
        den += w
    return 69 + num / max(den, 1e-12)


def measure(job):
    path, kind, tuned = job
    x = read(path)
    hop = 220
    env = np.sqrt(np.add.reduceat((x ** 2).mean(1), np.arange(0, len(x), hop)) / hop)
    smooth = np.convolve(env, np.ones(5) / 5, "same")
    top = float(np.percentile(smooth, 95)) if kind == "sus" else float(smooth.max())
    start = int(np.argmax(smooth > top * 0.03)) * hop
    ready = int(np.argmax(smooth > top * 0.6)) * hop
    loud = np.nonzero(smooth > top * (0.35 if kind == "sus" else 0.02))[0]
    end = int(loud[-1]) * hop if len(loud) else len(x)
    body = x[ready: max(end, ready + 4000)] if kind == "sus" else x[start: start + int(0.35 * SR)]
    rms = float(np.sqrt((body ** 2).mean()))
    note = named(path)
    p = pitch(x[ready + 1500:], note) if note is not None and tuned else note
    return path, {"start": start, "ready": ready, "end": end, "rms": rms, "named": note, "pitch": p, "len": len(x)}


def layer_of(path):
    b = os.path.basename(path)
    m = re.search(r"_v(\d)", b)
    if m:
        return int(m[1])
    m = re.search(r"_(ppp|pp|p|mp|mf|f|ff|fff)(?=[_.])", b)
    return {"ppp": 0, "pp": 1, "p": 2, "mp": 3, "mf": 4, "f": 5, "ff": 6, "fff": 7}[m[1]] if m else 1


def library():
    """All measured recordings, by instrument."""
    try:
        known = json.load(open(CACHE))
    except OSError:
        known = {}
    jobs, sets = [], {}
    for name, (folder, pat, kind) in SETS.items():
        d = os.path.join(ROOT, folder)
        files = sorted(os.path.join(d, f) for f in os.listdir(d) if f.lower().endswith(".wav") and pat in f)
        sets[name] = (kind, files)
        jobs += [(f, kind, not name.startswith("timpani")) for f in files if f not in known]
    if jobs:
        with ProcessPoolExecutor(10) as ex:
            known.update(ex.map(measure, jobs, chunksize=8))
        json.dump(known, open(CACHE, "w"))
    return {n: (k, [(f, known[f]) for f in fs]) for n, (k, fs) in sets.items()}


if __name__ == "__main__":
    lib = library()
    for n, (k, fs) in lib.items():
        rows = [(m["named"], m["pitch"] - m["named"]) for _, m in fs if m["named"] is not None]
        if not rows:
            print(f"{n:15s} {len(fs)} files, no notes"); continue
        off = np.array([r[1] for r in rows]); octs = np.round(off / 12) * 12
        c = (off - octs) * 100
        odd = [f"{os.path.basename(f)}:{m['pitch'] - m['named']:+.2f}" for f, m in fs if m["named"] is not None and abs((m["pitch"] - m["named"]) - np.median(octs)) > 0.45]
        att = np.array([m["ready"] - m["start"] for _, m in fs]) / SR * 1000
        dur = np.array([m["end"] - m["ready"] for _, m in fs]) / SR
        print(f"{n:15s} {min(r[0] for r in rows):3d}-{max(r[0] for r in rows):3d} octave {np.median(octs):+.0f} cents {np.median(c):+4.0f} ±{c.std():3.0f}  attack {np.median(att):4.0f} ms  long {np.median(dur):4.1f}s layers {sorted({layer_of(f) for f, _ in fs})} odd {odd[:5]}{len(odd) if len(odd) > 5 else ''}")
