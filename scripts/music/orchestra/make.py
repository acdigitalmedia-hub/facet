"""Performs the soundtrack: python3 make.py OUT_FOLDER [piece ...]. Needs numpy, ffmpeg and the
VSCO 2 Community Edition recordings (VSCO=<folder>); fetch.py downloads them."""
import importlib, os, sys, re
from concurrent.futures import ThreadPoolExecutor
import subprocess


def pieces():
    out = {}
    for m in ("title", "calm", "battle", "endings"):
        if os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), m + ".py")):
            for f in importlib.import_module(m).PIECES:
                p = f()
                out[p.name] = p
    return out


if __name__ == "__main__":
    out, names = sys.argv[1], sys.argv[2:]
    if len(names) == 1:
        from check import look, listen
        from perform import perform
        p = pieces()[names[0]]
        faults = look(p)
        path = f"{out}/{p.name}.ogg"
        perform(p, path, 5)
        listen(p, path)
        sys.exit(1 if faults else 0)
    # Three at a time, each in its own process.
    run = lambda n: subprocess.run([sys.executable, __file__, out, n], capture_output=True, text=True)
    with ThreadPoolExecutor(3) as ex:
        for r in ex.map(run, names or list(pieces())):
            print(r.stdout + r.stderr[-1500:], flush=True)
