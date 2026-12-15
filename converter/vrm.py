"""Turn a VRM 0.x avatar (a VRChat avatar exported with UniVRM) into an NDIV custom pilot model.

    blender -b --factory-startup -t 1 --python-exit-code 1 --python vrm.py -- <model.vrm> <base.glb> <out.glb>

base.glb is the modding kit's bald pilot body, which brings the skeleton and the grip clips.
The same three inputs and Blender version give the same output bytes.
Lines starting with @@ are for the mod manager."""
import json, pathlib, re, struct, sys, traceback
sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import bpy
from mathutils import Matrix, Quaternion, Vector
import fit

TURN = Matrix.Rotation(3.141592653589793, 4, "Z")      # VRM 0.x faces backwards
FINGERS = (("Thumb", "thumb"), ("Index", "index"), ("Middle", "middle"), ("Ring", "ring"), ("Little", "pinky"))
SEGMENTS = ("Proximal", "Intermediate", "Distal")
SIDES = (("left", "l"), ("right", "r"))


class Refused(Exception):
    """The avatar can't be converted; the message says what to change."""


def human_bones():
    """VRM humanoid bone -> the NDIV bone it corresponds to."""
    out = {"hips": "pelvis", "spine": "spine_01", "chest": "spine_02", "neck": "neck_01", "head": "Head"}
    for side, s in SIDES:
        for vrm, name in (("Shoulder", "clavicle"), ("UpperArm", "upperarm"), ("LowerArm", "lowerarm"),
                          ("Hand", "hand"), ("UpperLeg", "thigh"), ("LowerLeg", "calf"), ("Foot", "foot"),
                          ("Toes", "ball")):
            out[side + vrm] = f"{name}_{s}"
        for vrm, bone in FINGERS:
            for i, segment in enumerate(SEGMENTS, 1):
                out[side + vrm + segment] = f"{bone}_{i:02}_{s}"
    return out


class Vrm:
    """The avatar's node tree and humanoid map, from the file's JSON."""
    def __init__(self, path):
        with open(path, "rb") as f:
            magic = f.read(4)
            f.seek(12)
            head = f.read(8)
            if magic != b"glTF" or len(head) < 8:
                raise Refused("this is not a VRM file")
            doc = json.loads(f.read(struct.unpack("<I", head[:4])[0]))
        extensions = doc.get("extensions", {})
        if "VRM" not in extensions:
            raise Refused("only VRM 0.x is supported: in Unity, export with UniVRM as VRM 0.x")
        self.nodes = doc["nodes"]
        # Bones and meshes are looked up by name. Other objects may repeat one (VRChat's PhysBone
        # holders often do).
        joints = {j for skin in doc.get("skins", []) for j in skin["joints"]}
        self.used = sorted(joints | {i for i, n in enumerate(self.nodes) if "mesh" in n})
        names = [self.nodes[i].get("name", "") for i in self.used]
        repeated = sorted({n for n in names if names.count(n) > 1})
        if repeated:
            raise Refused(f"several bones or meshes share a name ({', '.join(repeated[:5])}): rename them in Unity")
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        self.humanoid = {h["bone"]: h["node"] for h in extensions["VRM"]["humanoid"]["humanBones"]}
        self.mesh_nodes = [n["name"] for n in self.nodes if "mesh" in n]
        # shoulders and toes are optional in VRM and are placed from their neighbours
        needed = [b for b in human_bones() if not b.endswith(("Shoulder", "Toes"))]
        missing = [b for b in needed if b not in self.humanoid]
        if missing:
            raise Refused("the humanoid rig lacks " + ", ".join(missing[:6])
                          + (" and more" if len(missing) > 6 else "") + ": map them in Unity's Avatar Configuration")

    def position(self, node):
        """In Blender's axes, facing the way NDIV's body does."""
        m = Matrix.Identity(4)
        i = node
        while i is not None:
            n = self.nodes[i]
            x, y, z, w = n.get("rotation", (0, 0, 0, 1))
            m = Matrix.LocRotScale(Vector(n.get("translation", (0, 0, 0))), Quaternion((w, x, y, z)),
                                   Vector(n.get("scale", (1, 1, 1)))) @ m
            i = self.parent.get(i)
        p = m.translation
        return TURN @ Vector((p.x, -p.z, p.y))

    def weight_targets(self):
        """Node name -> the NDIV bone its vertices follow, or "Skirt".

        Clothes and hair that were never merged carry their own copy of the body's bones, told apart
        by a number suffix (Hips_2), so a copy follows the body bone of the same name. Anything else
        follows the nearest such bone above it."""
        bare = lambda i: re.sub(r"_\d+$", "", self.nodes[i].get("name", ""))
        known = dict(human_bones(), upperChest="spine_02", jaw="Head", leftEye="Head", rightEye="Head")
        body = {bare(i): known[bone] for bone, i in self.humanoid.items() if bone in known}
        out = {}
        for node in self.used:
            i, skirt = node, False
            while i is not None and bare(i) not in body:
                skirt = skirt or "skirt" in bare(i).lower() or "スカート" in bare(i)
                i = self.parent.get(i)
            out[self.nodes[node].get("name", "")] = (
                "Skirt" if skirt else body[bare(i)] if i is not None else "pelvis")
        return out

    def joints(self):
        """NDIV bone -> this avatar's joint position, with a tip past the last joint of each finger."""
        src = {bone: self.position(self.humanoid[vrm]) for vrm, bone in human_bones().items() if vrm in self.humanoid}
        for side, s in SIDES:
            if f"clavicle_{s}" not in src:
                src[f"clavicle_{s}"] = src["neck_01"].lerp(src[f"upperarm_{s}"], 0.25)
            if f"ball_{s}" not in src:
                foot = src[f"foot_{s}"]
                src[f"ball_{s}"] = Vector((foot.x, foot.y - foot.z, foot.z * 0.25))
            for vrm, bone in FINGERS:
                end = self.nodes[self.humanoid[f"{side}{vrm}Distal"]].get("children")
                src[f"{bone}_04_leaf_{s}"] = (self.position(end[0]) if end
                                              else 2 * src[f"{bone}_03_{s}"] - src[f"{bone}_02_{s}"])
        return src


def import_new(**kw):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(**kw)
    return [o for o in bpy.data.objects if o not in before]


def avatar_meshes(vrm, imported):
    """Every mesh the file has. One with no skin (an accessory parented to a bone) gets a single
    group named after its node, so it follows the bone it hangs from."""
    meshes = {o.name: o for o in imported if o.type == "MESH"}
    lost = [n for n in vrm.mesh_nodes if n not in meshes]
    if lost:
        raise Refused(f"Blender did not import these meshes: {', '.join(lost[:5])}")
    out = [meshes[n] for n in vrm.mesh_nodes]
    for obj in out:
        if not obj.vertex_groups:
            obj.vertex_groups.new(name=obj.name).add(range(len(obj.data.vertices)), 1.0, "REPLACE")
    return out


def bake_shape(obj):
    """Keep the shape the face and body are showing, and drop the blendshapes."""
    if obj.data.shape_keys:
        shown = [k.co.copy() for k in obj.shape_key_add(from_mix=True).data]
        obj.shape_key_clear()
        for v, co in zip(obj.data.vertices, shown):
            v.co = co


def bone_weights(obj, follows):
    """-> ([{bone: share}] summing to 1, [the part of each that is skirt])"""
    groups = [follows[g.name] for g in obj.vertex_groups]
    weights, skirt = [], []
    for v in obj.data.vertices:
        w = {}
        for g in v.groups:
            if g.weight > 0:
                w[groups[g.group]] = w.get(groups[g.group], 0) + g.weight
        total = sum(w.values())
        w = {k: x / total for k, x in w.items()} if total else {"pelvis": 1.0}
        share = w.pop("Skirt", 0)
        if share:
            w["pelvis"] = w.get("pelvis", 0) + share
        weights.append(w)
        skirt.append(share)
    return weights, skirt


def hang_skirt(weights, skirt, moved, tgt):
    """Skirt vertices start on the pelvis. Below the hip joints hand them to the thighs, up to half
    at the hem, so the waist stays closed when the pilot sits."""
    hips = tgt["thigh_l"].z
    hem = min((q.z for share, q in zip(skirt, moved) if share), default=hips)
    for w, share, q in zip(weights, skirt, moved):
        x = 0.5 * share * min(max((hips - q.z) / max(hips - hem, 1e-6), 0), 1)
        if x:
            left = min(max(0.5 + q.x / 0.16, 0), 1)      # no seam down the middle
            w["pelvis"] -= x
            for bone, part in (("thigh_l", left), ("thigh_r", 1 - left)):
                w[bone] = w.get(bone, 0) + x * part


def check(glb):
    """Read the exported file back and check what the game relies on. -> (triangles, height)"""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    objs = import_new(filepath=str(glb))
    arm = next(o for o in objs if o.type == "ARMATURE")
    clips = [a.name for a in bpy.data.actions if a.name.startswith("Grip_")]
    if len(arm.data.bones) != 65 or len(clips) != 7:
        raise Refused(f"the game's pilot body gave {len(arm.data.bones)} bones and {len(clips)} grip clips, "
                      "not 65 and 7")
    # skinned meshes only: the importer adds a shape of its own to draw bones with
    meshes = [o for o in objs if o.type == "MESH" and any(m.type == "ARMATURE" for m in o.modifiers)]
    bad = sum(abs(sum(g.weight for g in v.groups) - 1) > 0.01 for o in meshes for v in o.data.vertices)
    if bad:
        raise Refused(f"{bad} vertices came out not fully weighted")
    z = [(o.matrix_world @ v.co).z for o in meshes for v in o.data.vertices]
    return sum(len(p.vertices) - 2 for o in meshes for p in o.data.polygons), max(z) - min(z)


def convert(path, base_glb, out):
    vrm = Vrm(path)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    base = import_new(filepath=str(base_glb))
    arm = next(o for o in base if o.type == "ARMATURE")
    tgt = {b.name: arm.matrix_world @ b.head_local for b in arm.data.bones}

    src = vrm.joints()
    scale = fit.body_scale(src, tgt)
    tgt = fit.move_joints(arm, src, scale)
    fits = fit.bone_fits(src, tgt, scale)

    # the avatar's own normals belong to its old pose, so leave them out and shade it smooth
    meshes = avatar_meshes(vrm, import_new(filepath=str(path), merge_vertices=True, import_shading="SMOOTH"))
    bpy.context.view_layer.update()
    follows = vrm.weight_targets()
    weights, skirt, moved, counts = [], [], [], []
    for obj in meshes:
        bake_shape(obj)
        points = [TURN @ (obj.matrix_world @ v.co) for v in obj.data.vertices]
        own, share = bone_weights(obj, follows)
        weights += own
        skirt += share
        moved += fit.blend(points, own, fits)
        counts.append(len(own))

    hang_skirt(weights, skirt, moved, tgt)
    fit.split_spine(weights, moved, tgt)
    fit.stand(moved, weights)

    start = 0
    for obj, count in zip(meshes, counts):
        obj.parent = None
        obj.matrix_world = Matrix.Identity(4)
        for v, q in zip(obj.data.vertices, moved[start:start + count]):
            v.co = q
        fit.assign(obj, weights[start:start + count])
        start += count
        obj.parent = arm
        obj.matrix_parent_inverse = arm.matrix_world.inverted()
        for m in list(obj.modifiers):
            obj.modifiers.remove(m)
        obj.modifiers.new("Armature", "ARMATURE").object = arm
    for o in list(bpy.data.objects):
        if o is not arm and o not in meshes:
            bpy.data.objects.remove(o, do_unlink=True)
    arm.name = "Armature"

    for o in bpy.data.objects:
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=out.as_posix(), export_format="GLB", use_selection=True,
                              export_apply=False, export_animations=True)
    return check(out)


def main(path, base_glb, out):
    try:
        triangles, height = convert(pathlib.Path(path), pathlib.Path(base_glb), pathlib.Path(out))
    except Exception as error:
        if not isinstance(error, Refused):
            traceback.print_exc()
        print(f"@@ error {error}", flush=True)
        sys.exit(1)
    print(f"@@ ok {triangles} {height:.2f} {bpy.app.version_string}", flush=True)


main(*sys.argv[sys.argv.index("--") + 1:])
