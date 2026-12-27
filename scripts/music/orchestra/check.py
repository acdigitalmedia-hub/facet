"""Checks what an ear would catch first: tuning and timing of every instrument, clashes in the score, the loop's seam."""
import sys
import numpy as np
import players
import perform as P
from perform import *
from concurrent.futures import ProcessPoolExecutor

def tune(who):
    if P.LIB is None: P.LIB = tuned(players.library())
    kind, files = P.LIB[who]
    lo, hi = min(m["pitch"] for _, m in files), max(m["pitch"] for _, m in files)
    names = ["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"]
    ns = [n for n in range(int(np.ceil(lo)), int(hi) + 1, 3)]
    p = Part(who, 0, " ".join(f"{names[n%12]}{n//12-1}:2" for n in ns), .6)
    pc = Piece("t", len(ns) * 2 + 4, 60)
    secs = clock(pc)
    x = play(p, secs, int(secs(pc.beats) * SR), np.random.default_rng(1)).mean(1)
    bad, late = [], []
    for i, n in enumerate(ns):
        a = int(2 * i * SR)
        seg = x[a + 5000: a + (60000 if kind == "sus" else 22000)]
        s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 19)); hz = SR / (1 << 19)
        f = 440 * 2 ** ((n - 69) / 12)
        c = []
        for h in (1, 2, 3):
            l, u = int(f*h*.96/hz), int(f*h*1.04/hz)
            k = l + s[l:u].argmax(); c.append((s[k], 1200 * np.log2(k * hz / h / f)))
        cents = max(c)[1]
        # An octave too low or a fifth off would leave strong energy between harmonics.
        l, u = int(f*.47/hz), int(f*.53/hz)
        if abs(cents) > 14 or s[l:u].max() > 1.0 * max(c)[0]: bad.append(f"{names[n%12]}{n//12-1}:{cents:+.0f}{'(low octave?)' if s[l:u].max() > max(c)[0] else ''}")
        e = np.sqrt(np.convolve(x[max(0, a - 8000): a + 30000] ** 2, np.ones(600) / 600, "same"))
        base = e[:300].mean()
        late.append((np.argmax(e > base + (e.max() - base) * .5) - min(a, 8000)) / SR * 1000)
    return f"{who:14s} {len(ns):2d} notes, onset {np.median(late[1:]):+4.0f} ms (worst {max(late[1:], key=abs):+.0f}); off: {' '.join(bad) or 'none'}"

def look(piece):
    """Mistakes on paper: bars that don't add up, notes out of reach, semitone clashes, a tune off its chord."""
    rows, faults = {}, 0
    P.LIB = P.LIB or tuned(players.library())
    for p in piece.parts:
        if isinstance(p, Hit):
            if not 0 <= p.at < piece.beats: print("   hit outside the piece", p.file, p.at); faults += 1
            continue
        for k, bar in enumerate(p.text.split("|")):
            n = sum(beats(t.split(":")[1]) for t in bar.split())
            if piece.loop and abs(n / piece.bar - round(n / piece.bar)) > 1e-6: print(f"   {p.who} from beat {p.at}: bar {k + 1} has {n:g} beats: {bar}"); faults += 1
        b = p.at
        reach = [m["pitch"] for _, m in P.LIB[p.who][1]]
        for tok in p.text.replace("|", " ").split():
            ns, d = tok.split(":"); d = beats(d)
            if not ns.startswith("r"):
                for n in ns.rstrip("!").split("+"):
                    m = midi(n) + p.shift
                    if m < min(reach) - 2.6 or m > max(reach) + 3.6: print(f"   {p.who} cannot play {n} (beat {b:g})"); faults += 1
                    if p.who.startswith(("timpani", "harp", "glock", "marimba")) or p.who.endswith(("spic", "pizz", "stac")): continue
                    for q in np.arange(b, b + d - 1e-6, .5): rows.setdefault(round(q % piece.beats * 2) / 2, []).append((m, p.who, n, d))
            b += d
        if b > piece.beats + 1e-6: print(f"   {p.who} from beat {p.at} runs past the end ({b:g})"); faults += 1
    last = {}
    for q in sorted(rows):
        r = rows[q]
        for i, x in enumerate(r):
            for y in r[i + 1:]:
                if abs(x[0] - y[0]) in (1, 13) and x[3] >= 1 and y[3] >= 1: last.setdefault(f"{x[1]} {x[2]} / {y[1]} {y[2]}", []).append(q)
    for t, qs in sorted(last.items(), key=lambda k: k[1][0]):
        if len(qs) >= 2: print(f"   clash, bar {int(qs[0] // piece.bar) + 1} beat {qs[0] % piece.bar + 1:g} for {len(qs) * .5:g} beats: {t}")
    return faults


def listen(piece, path):
    x = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"], capture_output=True).stdout
    x = np.frombuffer(x, np.float32).reshape(-1, 2)
    db = lambda v: round(float(10 * np.log10((v ** 2).mean() + 1e-12)), 1)
    d = np.abs(np.diff(np.concatenate([x[-SR:], x[:SR]]), axis=0)).max(1)
    seam = f"seam {d[SR - 3: SR + 3].max():.3f} (usual {np.percentile(d, 99):.3f}), {db(x[-SR // 2:])} to {db(x[:SR // 2])} dB" if piece.loop else f"ends at {db(x[-SR // 10:])} dB"
    s = np.abs(np.fft.rfft(x.mean(1))) ** 2; f = np.fft.rfftfreq(len(x), 1 / SR)
    tone = " ".join(f"{10 * np.log10(s[(f >= a) & (f < b)].sum() / s.sum()):.0f}" for a, b in ((0, 120), (120, 400), (400, 1000), (1000, 3000), (3000, 8000), (8000, 20000)))
    print(f"  {seam}; left {db(x[:, 0])} right {db(x[:, 1])}; mono loses {db(x) - db(x.mean(1)):.1f}; low to high {tone}")
    print("  level, every eighth:", " ".join(str(round(db(v))) for v in np.array_split(x, 8)))


if __name__ == "__main__":
    lib = players.library()
    with ProcessPoolExecutor(10) as ex:
        for r in ex.map(tune, [w for w in lib if not w.startswith("timpani")]): print(r)
