"""Reads a creature's glTF: its resting shape, and what part of it each texel of its sheet covers."""
import base64, json, os
import numpy as np

TYPES = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Creature:
    def __init__(self, path):
        self.path = path
        self.g = g = json.load(open(path))
        self.bins = []
        for b in g["buffers"]:
            uri = b["uri"]
            if uri.startswith("data:"):
                self.bins.append(base64.b64decode(uri.split(",", 1)[1]))
            else:
                self.bins.append(open(os.path.join(os.path.dirname(path), uri), "rb").read())
        parent = {c: i for i, n in enumerate(g["nodes"]) for c in n.get("children", [])}

        def local(n):
            if "matrix" in n:
                return np.array(n["matrix"], float).reshape(4, 4).T
            x, y, z, w = n.get("rotation", [0, 0, 0, 1])
            m = np.eye(4)
            m[:3, :3] = np.array([
                [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
            ]) * np.array(n.get("scale", [1, 1, 1]))
            m[:3, 3] = n.get("translation", [0, 0, 0])
            return m

        def world(i):
            m = local(g["nodes"][i])
            while i in parent:
                i = parent[i]
                m = local(g["nodes"][i]) @ m
            return m

        # One entry per drawn part: resting points, normals, sheet coordinates, main bone, triangles.
        self.parts = []
        for i, n in enumerate(g["nodes"]):
            if "mesh" not in n:
                continue
            for p in g["meshes"][n["mesh"]]["primitives"]:
                a = p["attributes"]
                pos, nor = self.read(a["POSITION"]).astype(float), self.read(a["NORMAL"]).astype(float)
                bone = np.zeros(len(pos), int)
                names = [g["nodes"][i].get("name", "")]
                if "skin" in n:
                    skin = g["skins"][n["skin"]]
                    inv = self.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
                    mats = np.array([world(j) @ inv[k] for k, j in enumerate(skin["joints"])])
                    names = [g["nodes"][j].get("name", "") for j in skin["joints"]]
                    js, ws = self.read(a["JOINTS_0"]).astype(int), self.read(a["WEIGHTS_0"]).astype(float)
                    if self.g["accessors"][a["WEIGHTS_0"]].get("normalized"):
                        ws = ws / ws.sum(1, keepdims=True)
                    m = np.einsum("vk,vkab->vab", ws, mats[js])
                    bone = js[np.arange(len(js)), ws.argmax(1)]
                else:
                    m = np.repeat(world(i)[None], len(pos), 0)
                pos = np.einsum("vab,vb->va", m[:, :3, :3], pos) + m[:, :3, 3]
                nor = np.einsum("vab,vb->va", m[:, :3, :3], nor)
                nor /= np.maximum(np.linalg.norm(nor, axis=1, keepdims=True), 1e-9)
                self.parts.append(dict(prim=p, pos=pos, nor=nor, uv=self.read(a["TEXCOORD_0"]).astype(float), bone=bone,
                                       names=names, tri=self.read(p["indices"]).reshape(-1, 3).astype(int)))
        every = np.concatenate([p["pos"] for p in self.parts])
        self.low, self.high = every.min(0), every.max(0)
        self.tall = self.high[1] - self.low[1]
        for p in self.parts:
            # Heights run 0 to 1; sideways and forwards use the same measure, from the middle.
            p["rest"] = (p["pos"] - [0, self.low[1], 0]) / self.tall

    def read(self, i):
        a = self.g["accessors"][i]
        v = self.g["bufferViews"][a["bufferView"]]
        t, w = np.dtype(TYPES[a["componentType"]]), WIDTH[a["type"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = v.get("byteStride", 0) or t.itemsize * w
        raw = np.frombuffer(self.bins[v["buffer"]], np.uint8)
        at = start + np.arange(a["count"])[:, None] * step + np.arange(t.itemsize * w)
        return raw[at].copy().view(t).reshape(a["count"], w) if w > 1 else raw[at].copy().view(t).reshape(-1)

    def map(self, size):
        """For every texel: is it used, its resting place, its normal, the bone it hangs on."""
        used = np.zeros((size, size), bool)
        rest, nor = np.zeros((size, size, 3)), np.zeros((size, size, 3))
        bone = np.full((size, size), "", dtype=object)
        self.island = np.full((size, size), -1)
        for p in self.parts:
            uv = p["uv"] * size - 0.5
            # Triangles that touch on the sheet make one island.
            _, same = np.unique(np.round(uv, 1), axis=0, return_inverse=True)
            island = np.arange(same.max() + 1)
            for _ in range(200):
                low = island[same.reshape(-1)[p["tri"]]].min(1)
                was = island.copy()
                np.minimum.at(island, same.reshape(-1)[p["tri"]], low[:, None])
                if (was == island).all():
                    break
            first = self.island.max() + 1
            for t in p["tri"]:
                q = uv[t]
                lo = np.clip(np.floor(q.min(0)).astype(int), 0, size - 1)
                hi = np.clip(np.ceil(q.max(0)).astype(int), 0, size - 1)
                xs, ys = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
                e1, e2 = q[1] - q[0], q[2] - q[0]
                d = e1[0] * e2[1] - e1[1] * e2[0]
                if abs(d) < 1e-9:
                    continue
                dx, dy = xs - q[0][0], ys - q[0][1]
                b, c = (dx * e2[1] - dy * e2[0]) / d, (e1[0] * dy - e1[1] * dx) / d
                s = 0.02 + 0.7 / max(np.sqrt(abs(d)), 1.0)
                inside = (b >= -s) & (c >= -s) & (b + c <= 1 + s)
                y, x = ys[inside], xs[inside]
                w = np.stack([1 - b - c, b, c], -1)[inside]
                used[y, x] = True
                self.island[y, x] = first + island[same.reshape(-1)[t[0]]]
                rest[y, x], nor[y, x] = w @ p["rest"][t], w @ p["nor"][t]
                bone[y, x] = p["names"][p["bone"][t[0]]]
        return used, rest, nor, bone
