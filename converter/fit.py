"""Fit a humanoid mesh onto NDIV's 65-bone pilot skeleton.

Joint positions of the model being fitted are keyed by the NDIV bone each one corresponds to."""
import bpy
from mathutils import Vector, Matrix

SPINE_SPLIT = ("spine_02", "spine_03")

# bone -> the next joint along it. None: the part keeps its shape and only moves.
FIT = {"pelvis": "spine_01", "spine_01": "spine_02", "spine_02": "neck_01", "neck_01": None, "Head": None}
for s in "lr":
    FIT.update({
        f"clavicle_{s}": f"upperarm_{s}", f"upperarm_{s}": f"lowerarm_{s}", f"lowerarm_{s}": f"hand_{s}",
        f"hand_{s}": f"middle_01_{s}", f"thigh_{s}": f"calf_{s}", f"calf_{s}": f"foot_{s}",
        f"foot_{s}": None, f"ball_{s}": None,
    })
    for finger in ("thumb", "index", "middle", "ring", "pinky"):
        for i in (1, 2):
            FIT[f"{finger}_{i:02}_{s}"] = f"{finger}_{i + 1:02}_{s}"
        FIT[f"{finger}_03_{s}"] = f"{finger}_04_leaf_{s}"


def body_scale(src, tgt):
    """Model units -> metres, from leg length."""
    return (tgt["pelvis"].z - tgt["foot_l"].z) / (src["pelvis"].z - src["foot_l"].z)


def move_joints(arm, src, scale):
    """Give the skeleton the model's proportions, so the mesh is not squeezed onto the game's.
    Each bone keeps its direction and roll, so the game's clips still apply. Torso and legs take
    the model's own joint positions. The arms take its lengths along the game's lowered-arm pose."""
    old = {b.name: arm.matrix_world @ b.head_local for b in arm.data.bones}
    own = {bone: (src[bone] - src["pelvis"]) * scale + old["pelvis"] for bone in FIT}
    own["spine_03"] = own["spine_02"].lerp(own["neck_01"],
        (old["spine_03"].z - old["spine_02"].z) / (old["neck_01"].z - old["spine_02"].z))
    new = {}
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    to_local = arm.matrix_world.inverted()
    for bone in arm.data.edit_bones:        # parents come before their children
        name, parent = bone.name, bone.parent and bone.parent.name
        if parent is None:
            new[name] = old[name]
        elif name.startswith(("lowerarm_", "hand_", "thumb_", "index_", "middle_", "ring_", "pinky_")):
            step = old[name] - old[parent]
            if name in own and parent in own:
                step = step.normalized() * (own[name] - own[parent]).length
            new[name] = new[parent] + step
        else:
            new[name] = own.get(name, new[parent] + old[name] - old[parent])
        delta = to_local.to_3x3() @ (new[name] - old[name])
        bone.use_connect = False
        bone.head, bone.tail = bone.head + delta, bone.tail + delta
    bpy.ops.object.mode_set(mode="OBJECT")
    return new


def bone_fits(src, tgt, scale):
    """{bone: matrix} taking model-space points onto the target skeleton."""
    def fit(bone):
        child = FIT[bone]
        a, b = src[bone], tgt[bone]
        linear = Matrix.Scale(scale, 4)
        if child:
            d_src, d_tgt = src[child] - a, tgt[child] - b
            axis = d_src.normalized()
            stretch = d_tgt.length / d_src.length
            linear = (d_src.rotation_difference(d_tgt).to_matrix().to_4x4()
                      @ Matrix.Scale(stretch / scale, 4, axis) @ linear)
        return Matrix.Translation(b) @ linear @ Matrix.Translation(-a)

    return {bone: fit(bone) for bone in FIT}


def blend(points, weights, fits):
    moved = []
    for p, w in zip(points, weights):
        q = Vector()
        for bone, x in w.items():
            q += (fits[bone] @ p) * x
        moved.append(q)
    return moved


def split_spine(weights, moved, tgt):
    """A model has one upper spine bone, the target two: share it out by height."""
    low, high = (tgt[b].z for b in SPINE_SPLIT)
    for w, q in zip(weights, moved):
        if "spine_02" in w:
            t = min(max((q.z - low) / (high - low), 0), 1)
            x = w.pop("spine_02")
            w["spine_02"], w["spine_03"] = x * (1 - t), x * t


def stand(moved, weights):
    """Put the soles on the floor. -> how far they moved"""
    lift = -min(q.z for q in moved)
    for w, q in zip(weights, moved):
        q.z += lift * min(1, sum(x for b, x in w.items() if b.startswith(("foot_", "ball_", "calf_"))))
    return lift


def assign(obj, weights):
    obj.vertex_groups.clear()
    made = {}
    for i, w in enumerate(weights):
        for bone, x in w.items():
            if x > 0:
                if bone not in made:
                    made[bone] = obj.vertex_groups.new(name=bone)
                made[bone].add([i], x, "REPLACE")
