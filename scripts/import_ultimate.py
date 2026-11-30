"""Imports models from Quaternius' "Ultimate Monsters" pack (CC0) into assets/models.

    python3 scripts/import_ultimate.py "<pack>/Ultimate Monsters" assets/models

The pack's glTF files embed their buffers and each carries its own copy of the shared texture
atlas. This writes each chosen model as `UM_<name>.gltf` + `.bin` (atlas removed), one shared
`UM_Atlas.png`, and adds the model's bounds and animation indices to `manifest.json` (the
format `src/creatures.rs` reads). Names are prefixed so they can't clash with the older pack.
"""

import base64
import json
import os
import re
import shutil
import subprocess
import sys

# (pack folder, model) -> name in the game.
MODELS = {
    ("Blob", "GreenSpikyBlob"): "UM_SpikyBlob",
    ("Blob", "GreenBlob"): "UM_Blob",
    ("Blob", "Mushnub"): "UM_Mushnub",
    ("Big", "Orc_Skull"): "UM_OrcSkull",
    ("Big", "Orc"): "UM_Orc",
    ("Big", "Ninja"): "UM_Ninja",
    ("Big", "MushroomKing"): "UM_MushroomKing",
    ("Flying", "Goleling_Evolved"): "UM_Goleling",
    ("Flying", "Ghost_Skull"): "UM_GhostSkull",
    ("Flying", "Dragon"): "UM_Dragon",
    ("Flying", "Dragon_Evolved"): "UM_DragonEvolved",
}

ATLAS = "UM_Atlas.png"


def split_out(src, out_dir, name):
    d = json.load(open(src))
    uri = d["buffers"][0]["uri"]
    data = base64.b64decode(uri.split(",", 1)[1])
    image_views = {img["bufferView"] for img in d.get("images", []) if "bufferView" in img}
    # Rebuild the buffer without the atlas, keeping 4-byte alignment.
    out = bytearray()
    remap = {}
    views = []
    for i, bv in enumerate(d["bufferViews"]):
        if i in image_views:
            continue
        while len(out) % 4:
            out.append(0)
        start = bv.get("byteOffset", 0)
        chunk = data[start : start + bv["byteLength"]]
        nbv = dict(bv)
        nbv["byteOffset"] = len(out)
        out += chunk
        remap[i] = len(views)
        views.append(nbv)
    d["bufferViews"] = views
    for acc in d.get("accessors", []):
        if "bufferView" in acc:
            acc["bufferView"] = remap[acc["bufferView"]]
        for sp in (acc.get("sparse", {}).get("indices"), acc.get("sparse", {}).get("values")):
            if sp:
                sp["bufferView"] = remap[sp["bufferView"]]
    d["images"] = [{"uri": ATLAS, "name": "Atlas_Monsters"}]
    d["samplers"] = [{"magFilter": 9729, "minFilter": 9987}]
    for t in d.get("textures", []):
        t["source"] = 0
        t["sampler"] = 0
    for m in d.get("materials", []):
        pbr = m.setdefault("pbrMetallicRoughness", {})
        pbr["metallicFactor"] = 0.0
        pbr["roughnessFactor"] = 0.75
    d["buffers"] = [{"uri": name + ".bin", "byteLength": len(out)}]
    open(os.path.join(out_dir, name + ".bin"), "wb").write(out)
    path = os.path.join(out_dir, name + ".gltf")
    json.dump(d, open(path, "w"))
    return path, [a.get("name", "") for a in d.get("animations", [])]


def main():
    pack, out_dir = sys.argv[1], sys.argv[2]
    shutil.copy(os.path.join(pack, "Atlas_Monsters.png"), os.path.join(out_dir, ATLAS))
    manifest = {}
    for (folder, model), name in MODELS.items():
        path, anims = split_out(os.path.join(pack, folder, "glTF", model + ".gltf"), out_dir, name)
        info = subprocess.run(["assimp", "info", path], capture_output=True, text=True).stdout
        mn = [float(x) for x in re.search(r"Minimum point\s+\(([^)]+)\)", info).group(1).split()]
        mx = [float(x) for x in re.search(r"Maximum point\s+\(([^)]+)\)", info).group(1).split()]

        def find(*keys):
            for k in keys:
                for i, a in enumerate(anims):
                    if a.split("|")[-1].lower() == k:
                        return i
            return None

        manifest[name] = {
            "min": mn,
            "max": mx,
            "anims": anims,
            "walk": find("walk", "fast_flying", "flying_idle", "idle"),
            "fly": find("fast_flying", "flying_idle", "walk"),
            "death": find("death"),
            "hit": find("hitreact", "hitrecieve"),
        }
        print(name, [round(v, 2) for v in mn], [round(v, 2) for v in mx], [a.split("|")[-1] for a in anims])
    mpath = os.path.join(out_dir, "manifest.json")
    old = json.load(open(mpath)) if os.path.exists(mpath) else {}
    old.update(manifest)
    json.dump(old, open(mpath, "w"), indent=1)


main()
