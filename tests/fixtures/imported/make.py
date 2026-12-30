"""Writes `model.zip` beside itself: a mod holding only Godot's imported copy of a small model,
and `model.glb`, the model it was imported from. Usage: python make.py <godot console exe>"""

import json
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib
from pathlib import Path

HERE = Path(__file__).parent


def png(size, pixel):
    raw = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(size)) for y in range(size))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def sub(a, b):
    return [a[i] - b[i] for i in range(3)]


def normal(a, b, c):
    u, v = sub(b, a), sub(c, a)
    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    length = sum(x * x for x in n) ** 0.5
    return [x / length for x in n]


def glb():
    # A lopsided pyramid, flat shaded, so a wrong axis, winding or normal shows.
    apex, base = [0.2, 1.5, 0.1], [[-1, 0, -0.5], [1, 0, -0.5], [0.7, 0, 0.9], [-0.8, 0, 0.6]]
    faces = [[base[(i + 1) % 4], base[i], apex] for i in range(4)]
    faces += [[base[0], base[1], base[2]], [base[0], base[2], base[3]]]
    positions = [p for f in faces for p in f]
    normals = [normal(*f) for f in faces for _ in f]
    uvs = [uv for _ in faces for uv in ([0.0, 0.0], [1.0, 0.25], [0.5, 1.0])]
    indices = list(range(len(positions)))

    image = png(4, lambda x, y: (x * 80, y * 80, 200, 255))
    views, blob = [], b""
    for data in [
        b"".join(struct.pack("<3f", *p) for p in positions),
        b"".join(struct.pack("<3f", *n) for n in normals),
        b"".join(struct.pack("<2f", *t) for t in uvs),
        b"".join(struct.pack("<H", i) for i in indices),
        image,
    ]:
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data + b"\0" * (-len(data) % 4)

    count = len(positions)
    doc = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": [
            {"name": "body", "mesh": 0, "translation": [0, 0.5, -1], "rotation": [0, 0.3826834, 0, 0.9238795]},
            {"name": "Missile1", "mesh": 0, "translation": [3, 0, 0], "scale": [0.5, 0.5, 0.5]},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}],
        "images": [{"bufferView": 4, "mimeType": "image/png", "name": "paint"}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3",
             "min": [min(p[i] for p in positions) for i in range(3)],
             "max": [max(p[i] for p in positions) for i in range(3)]},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(doc).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(blob)
    return (struct.pack("<4sII", b"glTF", 2, total) + struct.pack("<I4s", len(text), b"JSON") + text
            + struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def main(godot):
    with tempfile.TemporaryDirectory() as tmp:
        project = Path(tmp)
        assets = project / "assets/mods/fix"
        assets.mkdir(parents=True)
        (project / "project.godot").write_text("config_version=5\n")
        (assets / "model.glb").write_bytes(glb())
        subprocess.run([godot, "--headless", "--path", str(project), "--import"], check=True)
        (HERE / "model.glb").write_bytes(glb())
        with zipfile.ZipFile(HERE / "model.zip", "w", zipfile.ZIP_DEFLATED) as out:
            keep = [p for p in assets.iterdir() if p.suffix == ".import"]
            keep += [p for p in (project / ".godot/imported").iterdir() if p.suffix in (".scn", ".ctex")]
            for path in sorted(keep):
                out.writestr(zipfile.ZipInfo(path.relative_to(project).as_posix()), path.read_bytes())


main(sys.argv[1])
