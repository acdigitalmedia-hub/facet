"""Pictures of the enemies for the Bestiary, taken by the game: assets/bestiary/*.png.

Run from the project folder after building the game (needs Pillow):
    python3 scripts/portraits.py [path of the game]
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

SIZE = 224
game = sys.argv[1] if len(sys.argv) > 1 else "target/release/facet"
out = Path("assets/bestiary")
out.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, FACET3D_PORTRAITS=tmp, FACET3D_PLAY="0", FACET3D_MAP="0", FACET3D_NOUPDATE="1", FACET3D_QUALITY="high")
    subprocess.run([game], env=env, check=True, timeout=120, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    shots = sorted(Path(tmp).glob("*.png"))
    for f in shots:
        im = Image.open(f).convert("RGBA")
        box = im.getbbox()
        if not box:
            sys.exit(f"{f.name} is empty")
        im = im.crop(box)
        side = round(max(im.size) * 1.04)
        square = Image.new("RGBA", (side, side))
        # Standing on the ground of the picture, in the middle.
        square.paste(im, ((side - im.width) // 2, side - im.height - round(side * 0.02)))
        # Shrunk with its colours weighed by how solid they are, or the edges would go dark.
        square.convert("RGBa").resize((SIZE, SIZE), Image.LANCZOS).convert("RGBA").save(out / f.name, optimize=True)
print(len(shots), "pictures")
