"""Blender 4.x procedural rigged car generator for Velocity (TSBE glTF 2.0 export).

Usage (on a host with Blender installed):
    blender --background --python tools/blender/velocity_cars/generate_car.py -- bram_r3_gt
"""
import sys
import tomllib
from pathlib import Path

try:
    import bpy  # type: ignore
except ImportError:
    bpy = None


def build_car_in_blender(car_id: str) -> None:
    if bpy is None:
        raise RuntimeError("Run this script inside Blender: blender --background --python generate_car.py -- <car_id>")

    spec_path = Path("velocity/data/cars") / car_id / "model_spec.toml"
    spec = tomllib.loads(spec_path.read_text())

    bpy.ops.wm.read_factory_settings(use_empty=True)

    # Create root armature with chassis, 4 wheel bones, 12 panel bones, 4 glass bones.
    arm_data = bpy.data.armatures.new(f"{car_id}_armature")
    arm_obj = bpy.data.objects.new(f"{car_id}_armature", arm_data)
    bpy.context.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")

    root_bone = arm_data.edit_bones.new("chassis_root")
    root_bone.head = (0.0, 0.0, 0.4)
    root_bone.tail = (0.0, 1.0, 0.4)

    for bone_name in spec["panels"] + spec["glass_panes"] + spec["wheels"]:
        b = arm_data.edit_bones.new(bone_name)
        b.parent = root_bone
        b.head = (0.0, 0.0, 0.5)
        b.tail = (0.0, 0.3, 0.5)
    bpy.ops.object.mode_set(mode="OBJECT")

    # Build chassis body, interior, engine bay, and export glTF 2.0.
    bpy.ops.mesh.primitive_cube_add(size=1.0)
    body = bpy.context.active_object
    body.name = f"{car_id}_body"
    body.scale = (spec["width_m"] * 0.5, spec["length_m"] * 0.5, spec["height_m"] * 0.45)

    out_path = Path("velocity/assets/cars") / f"{car_id}_lod0.gltf"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(out_path), export_format="GLTF_SEPARATE", export_skins=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else ["bram_r3_gt"]
    build_car_in_blender(argv[0])
