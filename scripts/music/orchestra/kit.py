"""What the scores share: chords, accompaniment figures, percussion."""
import re
from perform import Part, Hit, Piece, midi, beats, PC

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
QUALITY = {"": (0, 4, 7), "m": (0, 3, 7), "7": (0, 4, 7, 10), "maj7": (0, 4, 7, 11), "m7": (0, 3, 7, 10), "sus4": (0, 5, 7), "sus2": (0, 2, 7), "add9": (0, 2, 4, 7), "dim": (0, 3, 6), "5": (0, 7)}
CYM = "VSCO 1 Percussion/varMetal/Cymbals/"
CLASH, CLASH_SOFT = CYM + "clash/crash_hit_ff_loose.wav", CYM + "clash/crash_hit_mp_loose.wav"
SWELL_SOFT, SWELL_LOUD = CYM + "susp/susp_hit_softmall_mp.wav", CYM + "susp/susp_hit_softmall_f.wav"
BD = "VSCO 1 Percussion/drums/bass/"
BIG, MID_DRUM, SOFT = [BD + "bdrum_f_1.wav", BD + "bdrum_f_2.wav"], [BD + "bdrum_mp_1.wav", BD + "bdrum_mp_2.wav"], [BD + "bdrum2_pp_1.wav", BD + "bdrum2_pp_2.wav"]
TEN = "VSCO 1 Percussion/drums/tenor/tenor_lower/"
TOM = [TEN + f"tenor_mf_{k}.wav" for k in (1, 2, 3, 4)]
TOM_LOUD = [TEN + f"tenor_{k}.wav" for k in ("ff_1", "f_1", "ff_2", "f_2")]
SN = "VSCO 1 Percussion/drums/snare/drum1/"
SNARE, SNARE_LOUD = [SN + "snare1_mp_1.wav", SN + "snare1_mp_2.wav"], [SN + "snare1_f_1.wav", SN + "snare1_f_2.wav", SN + "snare1_f_3.wav"]
TRI = ["VSCO 1 Percussion/varMetal/triangle/1/triangle1_hit_mp.wav", "VSCO 1 Percussion/varMetal/triangle/1/triangle1_hit_pp.wav"]


def name(m):
    return f"{NAMES[m % 12]}{m // 12 - 1}"


def prog(text, each=4):
    """"Dm A/C#:2 ..." -> [(root, bass, tones from the root, beats)]"""
    out = []
    for tok in text.replace("|", " ").split():
        c, _, d = tok.partition(":")
        c, _, b = c.partition("/")
        r, q = re.fullmatch(r"([A-G][#b]?)(.*)", c).groups()
        root = midi(r + "0") % 12
        out.append((root, midi(b + "0") % 12 if b else root, [(root + i) % 12 for i in QUALITY[q]], beats(d) if d else each))
    return out


def up(pc, low):
    """The first note of this pitch class at or above `low`."""
    low = midi(low) if isinstance(low, str) else low
    return low + (pc - low) % 12


def fig(ch, low, pattern, span=4):
    """A figure over each chord. Tokens are numbers counting chord tones up from the root at or
    above `low` (b is the bass note there), e.g. "0!:.5 2:.5 3:1 0+1+2:2"; it lasts `span` beats
    and repeats for as long as the chord does."""
    out = []
    for root, bass, tones, d in ch:
        base = up(root, low)
        ladder = sorted({m for m in range(base, base + 60) if m % 12 in tones})
        toks, left = pattern.split(), d
        k = 0
        while left > 1e-6:
            t = toks[k % len(toks)]
            k += 1
            n, _, l = t.partition(":")
            bang = "!" if n.endswith("!") else ""
            if n != "r":
                n = "+".join(name(up(bass, low) if i == "b" else ladder[int(i)]) for i in n.rstrip("!").split("+")) + bang
            out.append(f"{n}:{l}")
            left -= beats(l)
    return " ".join(out)


def voices(ch, centre, n=3):
    """Each chord as n notes near `centre`, moving as little as it can from the one before."""
    prev, out = None, []
    c = midi(centre)
    for root, bass, tones, d in ch:
        use = [t for t in tones if len(tones) <= n or t != root] if len(tones) > n else tones
        ladder = [m for m in range(c - 14, c + 15) if m % 12 in use]
        opts = [ladder[i: i + n] for i in range(len(ladder) - n + 1)]
        cost = lambda v: (sum(abs(a - b) for a, b in zip(v, prev)) if prev else 0) + 0.8 * abs(sum(v) / n - c)
        prev = min(opts, key=cost)
        out.append((prev, d))
    return out


def voice(vs, k, hold=8):
    """One line out of the voices; a note that stays is held rather than struck again."""
    out = []
    for v, d in vs:
        if out and out[-1][0] == v[k] and out[-1][1] + d <= hold:
            out[-1][1] += d
        else:
            out.append([v[k], d])
    return " ".join(f"{name(m)}:{d:g}" for m, d in out)


def block(vs):
    return " ".join("+".join(name(m) for m in v) + f":{d:g}" for v, d in vs)


def strings(at, ch, dyn, centre="A3", gain=0, attack=.28, bass="E1", release=.4, top=True):
    """Quiet held strings: violins, violas, cellos from the voices, and the bass."""
    vs = voices(ch, centre, 3)
    out = [
        Part("violas", at, voice(vs, 1), dyn, gain=gain, attack=attack, release=release),
        Part("cellos", at, voice(vs, 0), dyn, gain=gain, attack=attack, release=release),
        Part("bass", at, fig(ch, bass, "b:4", 4) if all(c[3] == 4 for c in ch) else " ".join(f"{name(up(c[1], bass))}:{c[3]:g}" for c in ch), dyn, gain=gain, attack=attack * .8, release=release),
    ]
    if top:
        out.append(Part("violins", at, voice(vs, 2), dyn, gain=gain - 1, attack=attack, release=release))
    return out


def drum(files, at, pattern, bars, bar=4, step=.5, gain=0.0, pan=0.0, back=.8):
    """"X..x.o.." for one bar: X loud, x plain, o soft."""
    out, n = [], 0
    for b in range(bars):
        for k, c in enumerate(pattern):
            if c != ".":
                out.append(Hit(files[n % len(files)], at + b * bar + k * step, gain + {"X": 0, "x": -4, "o": -9}[c], pan, back))
                n += 1
    return out
