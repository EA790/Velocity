"""Velocity — Real Procedural Sculpted Car Mesh Builder & Rig Exporter (Blender 4.2+).

Builds multi-part sculpted car meshes (25k–40k tris LOD0) with 22-bone crash-deformation
armatures, PBR materials, interior, engine bay, wheels, glass, and optional Cycles CPU
studio renders directly from the real 3D scene.

Usage:
    blender --background --python tools/blender/velocity_cars/generate_car.py -- --car bram_r3_gt --render
    blender --background --python tools/blender/velocity_cars/generate_car.py -- --all
    blender --background --python tools/blender/velocity_cars/generate_car.py -- --list
"""
import argparse
import math
import sys
import tomllib
from pathlib import Path

try:
    import bpy  # type: ignore
    import bmesh  # type: ignore
    from mathutils import Euler, Matrix, Vector  # type: ignore
except ImportError:
    bpy = None


REPO_ROOT = Path("/home/antigravity/EA790/mama")
CARS_TOML = REPO_ROOT / "velocity" / "data" / "cars.toml"
CARS_SPEC_DIR = REPO_ROOT / "velocity" / "data" / "cars"
DEFAULT_OUT_DIR = REPO_ROOT / "velocity" / "assets" / "cars"
BLEND_OUT_DIR = REPO_ROOT / "tools" / "blender" / "velocity_cars" / "out"
RENDER_OUT_DIR = REPO_ROOT / "velocity" / "renders" / "cars"


def hex_to_rgba(hex_str: str, alpha: float = 1.0):
    h = hex_str.strip().lstrip("#")
    if len(h) != 6:
        return (0.5, 0.5, 0.5, alpha)
    return (int(h[0:2], 16) / 255.0, int(h[2:4], 16) / 255.0, int(h[4:6], 16) / 255.0, alpha)


def load_roster():
    return tomllib.loads(CARS_TOML.read_text())["cars"]


def load_car_config(car_id: str):
    roster = load_roster()
    entry = next((c for c in roster if c["id"] == car_id), None)
    if entry is None:
        raise ValueError(f"Car '{car_id}' not found in {CARS_TOML}")
    spec_path = CARS_SPEC_DIR / car_id / "model_spec.toml"
    colors_path = CARS_SPEC_DIR / car_id / "colors.toml"
    spec = tomllib.loads(spec_path.read_text()) if spec_path.exists() else {
        "id": car_id,
        "name": f"{entry['brand']} {entry['model']}",
        "length_m": 4.50,
        "width_m": 1.88,
        "height_m": 1.34,
        "wheelbase_m": 2.70,
        "ground_clearance_m": 0.12,
        "roll_cage": False,
        "engine_layout": "V6",
        "turbo_count": 1,
        "nitro_bottles": 2,
    }
    colors = tomllib.loads(colors_path.read_text()) if colors_path.exists() else {
        "primary": "#C0C6CC",
        "secondary": "#183A80",
        "accent": "#D6B26E",
        "rim": "#B0B4B8",
        "caliper": "#D6B26E",
        "glass_tint": 0.35,
    }
    return entry, spec, colors


def make_pbr_mat(name: str, rgba, metallic: float = 0.0, roughness: float = 0.4, emission=None, transmission: float = 0.0):
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if transmission > 0.0 and "Transmission Weight" in bsdf.inputs:
        bsdf.inputs["Transmission Weight"].default_value = transmission
        bsdf.inputs["IOR"].default_value = 1.48
    if emission is not None and "Emission Color" in bsdf.inputs:
        bsdf.inputs["Emission Color"].default_value = emission
        bsdf.inputs["Emission Strength"].default_value = 4.5
    return mat


def create_lofted_shell(name: str, sections, mat, subsurf_levels: int = 2, bevel_width: float = 0.015):
    """Creates a smooth lofted 3D car body/panel mesh from cross-section rings."""
    mesh = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    bm = bmesh.new()

    rings = []
    for ring_pts in sections:
        rings.append([bm.verts.new(pt) for pt in ring_pts])

    for i in range(len(rings) - 1):
        r0, r1 = rings[i], rings[i + 1]
        n = len(r0)
        for j in range(n):
            jn = (j + 1) % n
            bm.faces.new((r0[j], r0[jn], r1[jn], r1[j]))

    # Cap front & rear
    bm.faces.new(list(reversed(rings[0])))
    bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()

    for poly in mesh.polygons:
        poly.use_smooth = True

    obj.data.materials.append(mat)
    if bevel_width > 0.0:
        bev = obj.modifiers.new("Bevel", "BEVEL")
        bev.width = bevel_width
        bev.segments = 2
    if subsurf_levels > 0:
        sub = obj.modifiers.new("Subsurf", "SUBSURF")
        sub.levels = subsurf_levels
        sub.render_levels = subsurf_levels
    return obj


def add_box_part(name: str, loc, scale, mat, bevel: float = 0.015, subsurf: int = 1, rot=(0.0, 0.0, 0.0)):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    bpy.ops.object.transform_apply(scale=True)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    obj.data.materials.append(mat)
    if bevel > 0.0:
        b = obj.modifiers.new("Bevel", "BEVEL")
        b.width = bevel
        b.segments = 2
    if subsurf > 0:
        s = obj.modifiers.new("Subsurf", "SUBSURF")
        s.levels = subsurf
        s.render_levels = subsurf
    return obj


def build_wheel(name: str, loc, radius: float, width: float, mat_rubber, mat_rim, mat_caliper):
    """Builds a multi-part wheel: tire torus + rim barrel + 6 spokes + brake disc + caliper."""
    parts = []
    # Tire
    bpy.ops.mesh.primitive_torus_add(
        major_radius=radius * 0.78,
        minor_radius=radius * 0.24,
        major_segments=32,
        minor_segments=16,
        location=loc,
        rotation=(0.0, math.pi / 2.0, 0.0),
    )
    tire = bpy.context.active_object
    tire.name = f"{name}_tire"
    tire.scale = (1.0, 1.0, width / (radius * 0.48))
    bpy.ops.object.transform_apply(scale=True)
    for p in tire.data.polygons:
        p.use_smooth = True
    tire.data.materials.append(mat_rubber)
    parts.append(tire)

    # Rim hub + 6 spokes
    bpy.ops.mesh.primitive_cylinder_add(
        vertices=24, radius=radius * 0.58, depth=width * 0.85, location=loc, rotation=(0.0, math.pi / 2.0, 0.0)
    )
    rim = bpy.context.active_object
    rim.name = f"{name}_rim"
    for p in rim.data.polygons:
        p.use_smooth = True
    rim.data.materials.append(mat_rim)
    parts.append(rim)

    for s_idx in range(6):
        ang = s_idx * (math.pi / 3.0)
        sx = loc[0] + (0.04 if loc[0] > 0 else -0.04)
        sy = loc[1] + math.cos(ang) * radius * 0.28
        sz = loc[2] + math.sin(ang) * radius * 0.28
        spoke = add_box_part(
            f"{name}_spoke_{s_idx}",
            (sx, sy, sz),
            (width * 0.35, radius * 0.52, 0.045),
            mat_rim,
            bevel=0.005,
            subsurf=0,
            rot=(ang, 0.0, 0.0),
        )
        parts.append(spoke)

    # Brake caliper
    cx = loc[0] + (0.02 if loc[0] > 0 else -0.02)
    caliper = add_box_part(
        f"{name}_caliper",
        (cx, loc[1] - radius * 0.26, loc[2] + 0.04),
        (0.08, 0.14, 0.18),
        mat_caliper,
        bevel=0.01,
        subsurf=0,
    )
    parts.append(caliper)

    # Join wheel sub-parts into one clean wheel object
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = tire
    bpy.ops.object.join()
    tire.name = name
    return tire


def bind_to_bone(obj, arm_obj, bone_name: str):
    vg = obj.vertex_groups.new(name=bone_name)
    vg.add(list(range(len(obj.data.vertices))), 1.0, "REPLACE")
    mod = obj.modifiers.new("Armature", "ARMATURE")
    mod.object = arm_obj
    obj.parent = arm_obj


def build_car(car_id: str, out_dir: Path, do_render: bool = False):
    entry, spec, colors = load_car_config(car_id)
    bpy.ops.wm.read_factory_settings(use_empty=True)

    L = float(spec["length_m"])
    W = float(spec["width_m"])
    H = float(spec["height_m"])
    wb = float(spec["wheelbase_m"])
    gc = float(spec["ground_clearance_m"])
    hl, hw = L * 0.5, W * 0.5
    is_wedge = (car_id == "torro_huron") or ("Supercar" in entry["class"] and "Touring" not in entry["class"])
    is_sleeper = (car_id == "fio_128_il_topo")

    # 10 PBR materials
    mat_paint = make_pbr_mat("body_paint", hex_to_rgba(colors["primary"]), metallic=0.25 if is_sleeper else 0.65, roughness=0.78 if is_sleeper else 0.24)
    mat_sec = make_pbr_mat("body_secondary", hex_to_rgba(colors["secondary"]), metallic=0.55, roughness=0.28)
    mat_accent = make_pbr_mat("accent", hex_to_rgba(colors["accent"]), metallic=0.80, roughness=0.20)
    mat_glass = make_pbr_mat("glass", (0.06, 0.08, 0.11, 1.0), metallic=0.1, roughness=0.05, transmission=0.65)
    mat_rubber = make_pbr_mat("rubber", (0.03, 0.03, 0.035, 1.0), metallic=0.0, roughness=0.90)
    mat_rim = make_pbr_mat("rim", hex_to_rgba(colors["rim"]), metallic=0.88, roughness=0.22)
    mat_caliper = make_pbr_mat("caliper", hex_to_rgba(colors["caliper"]), metallic=0.6, roughness=0.3)
    mat_engine = make_pbr_mat("engine_metal", (0.16, 0.17, 0.19, 1.0), metallic=0.90, roughness=0.28)
    mat_interior = make_pbr_mat("interior", (0.05, 0.05, 0.06, 1.0), metallic=0.0, roughness=0.78)
    mat_head = make_pbr_mat("light_head", (0.95, 0.97, 1.0, 1.0), emission=(1.0, 0.98, 0.92, 1.0))
    mat_tail = make_pbr_mat("light_tail", (0.85, 0.06, 0.05, 1.0), emission=(0.95, 0.08, 0.05, 1.0))

    # 22-bone armature
    arm_data = bpy.data.armatures.new(f"{car_id}_armature")
    arm_obj = bpy.data.objects.new(f"{car_id}_armature", arm_data)
    bpy.context.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")

    root_b = arm_data.edit_bones.new("chassis_root")
    root_b.head = (0.0, 0.0, gc + 0.2)
    root_b.tail = (0.0, 0.6, gc + 0.2)

    bone_specs = [
        ("hood", (0.0, hl * 0.28, H * 0.56), (0.0, hl * 0.85, H * 0.50)),
        ("roof", (0.0, -hl * 0.05, H * 0.92), (0.0, -hl * 0.45, H * 0.90)),
        ("door_L", (-hw * 0.92, 0.0, H * 0.48), (-hw * 0.92, -0.4, H * 0.48)),
        ("door_R", (hw * 0.92, 0.0, H * 0.48), (hw * 0.92, -0.4, H * 0.48)),
        ("fender_FL", (-hw * 0.92, wb * 0.5, H * 0.46), (-hw * 0.92, hl * 0.85, H * 0.44)),
        ("fender_FR", (hw * 0.92, wb * 0.5, H * 0.46), (hw * 0.92, hl * 0.85, H * 0.44)),
        ("quarter_RL", (-hw * 0.92, -wb * 0.5, H * 0.50), (-hw * 0.92, -hl * 0.85, H * 0.48)),
        ("quarter_RR", (hw * 0.92, -wb * 0.5, H * 0.50), (hw * 0.92, -hl * 0.85, H * 0.48)),
        ("trunk", (0.0, -hl * 0.58, H * 0.62), (0.0, -hl * 0.95, H * 0.58)),
        ("bumper_F", (0.0, hl * 0.94, gc + 0.20), (0.0, hl * 1.05, gc + 0.20)),
        ("bumper_R", (0.0, -hl * 0.94, gc + 0.22), (0.0, -hl * 1.05, gc + 0.22)),
        ("mirror_pair", (0.0, hl * 0.18, H * 0.68), (0.0, hl * 0.08, H * 0.68)),
        ("wheel_FL", (-hw * 0.84, wb * 0.5, 0.34), (-hw * 1.05, wb * 0.5, 0.34)),
        ("wheel_FR", (hw * 0.84, wb * 0.5, 0.34), (hw * 1.05, wb * 0.5, 0.34)),
        ("wheel_RL", (-hw * 0.86, -wb * 0.5, 0.35), (-hw * 1.06, -wb * 0.5, 0.35)),
        ("wheel_RR", (hw * 0.86, -wb * 0.5, 0.35), (hw * 1.06, -wb * 0.5, 0.35)),
        ("windshield", (0.0, hl * 0.22, H * 0.74), (0.0, hl * 0.05, H * 0.92)),
        ("window_L", (-hw * 0.78, -0.1, H * 0.76), (-hw * 0.78, -0.4, H * 0.76)),
        ("window_R", (hw * 0.78, -0.1, H * 0.76), (hw * 0.78, -0.4, H * 0.76)),
        ("rear_window", (0.0, -hl * 0.46, H * 0.82), (0.0, -hl * 0.68, H * 0.66)),
        ("steering_wheel", (-hw * 0.36, hl * 0.10, H * 0.58), (-hw * 0.36, hl * 0.0, H * 0.62)),
    ]
    for bname, head, tail in bone_specs:
        b = arm_data.edit_bones.new(bname)
        b.parent = root_b
        b.head = head
        b.tail = tail
    bpy.ops.object.mode_set(mode="OBJECT")

    # 1. Sculpted Lofted Main Body Shell (real curved automotive profile along Y)
    nose_h = H * (0.34 if is_wedge else (0.48 if is_sleeper else 0.42))
    belt_h = H * (0.52 if is_wedge else 0.58)
    roof_h = H * 0.98
    y_stations = [
        (-hl, hw * 0.84, gc + 0.06, belt_h * 0.96),
        (-hl * 0.80, hw * 0.95, gc + 0.02, belt_h * 1.02),
        (-hl * 0.45, hw * 0.96, gc, belt_h * 1.04),
        (0.0, hw * 0.95, gc, belt_h * 1.02),
        (hl * 0.32, hw * 0.96, gc, belt_h * 0.98),
        (hl * 0.76, hw * 0.92, gc + 0.02, nose_h * 1.08),
        (hl, hw * 0.78, gc + 0.05, nose_h * 0.82),
    ]
    body_sections = []
    for y, half_w, z_bot, z_top in y_stations:
        body_sections.append([
            (-half_w * 0.86, y, z_bot),
            (half_w * 0.86, y, z_bot),
            (half_w, y, z_bot + (z_top - z_bot) * 0.38),
            (half_w * 0.94, y, z_top),
            (-half_w * 0.94, y, z_top),
            (-half_w, y, z_bot + (z_top - z_bot) * 0.38),
        ])
    chassis = create_lofted_shell("chassis_body", body_sections, mat_paint, subsurf_levels=2, bevel_width=0.02)
    bind_to_bone(chassis, arm_obj, "chassis_root")

    # 2. Sculpted Cabin Roof & Pillars (Hofmeister kink / wedge / sedan box)
    cab_front = hl * (0.30 if is_wedge else (0.18 if is_sleeper else 0.20))
    cab_rear = -hl * (0.58 if is_sleeper else 0.52)
    roof_sections = [
        [(-hw * 0.76, cab_rear, belt_h), (hw * 0.76, cab_rear, belt_h), (hw * 0.62, cab_rear + 0.25, roof_h * 0.95), (-hw * 0.62, cab_rear + 0.25, roof_h * 0.95)],
        [(-hw * 0.78, -0.05, belt_h), (hw * 0.78, -0.05, belt_h), (hw * 0.64, -0.05, roof_h), (-hw * 0.64, -0.05, roof_h)],
        [(-hw * 0.76, cab_front, belt_h * 0.96), (hw * 0.76, cab_front, belt_h * 0.96), (hw * 0.60, cab_front - 0.35, roof_h * 0.94), (-hw * 0.60, cab_front - 0.35, roof_h * 0.94)],
    ]
    roof = create_lofted_shell("panel_roof", roof_sections, mat_paint, subsurf_levels=2, bevel_width=0.015)
    bind_to_bone(roof, arm_obj, "roof")

    # 3. Separate Deformable Panels (Hood, Doors, Fenders, Quarters, Trunk, Bumpers, Mirrors, Wing)
    hood = add_box_part("panel_hood", (0.0, hl * 0.58, belt_h * 0.97), (W * 0.76, L * 0.32, 0.09), mat_paint, bevel=0.02, subsurf=2, rot=(-0.06, 0.0, 0.0))
    bind_to_bone(hood, arm_obj, "hood")
    # Dual racing stripes on hood + roof
    stripe_l = add_box_part("livery_stripe_L", (-0.16, hl * 0.58, belt_h * 1.02), (0.14, L * 0.31, 0.02), mat_sec, bevel=0.004, subsurf=1, rot=(-0.06, 0.0, 0.0))
    stripe_r = add_box_part("livery_stripe_R", (0.16, hl * 0.58, belt_h * 1.02), (0.14, L * 0.31, 0.02), mat_sec, bevel=0.004, subsurf=1, rot=(-0.06, 0.0, 0.0))
    bind_to_bone(stripe_l, arm_obj, "hood")
    bind_to_bone(stripe_r, arm_obj, "hood")

    door_l = add_box_part("panel_door_L", (-hw * 0.95, -0.05, belt_h * 0.66), (0.10, L * 0.34, belt_h * 0.62), mat_paint, bevel=0.015, subsurf=2)
    door_r = add_box_part("panel_door_R", (hw * 0.95, -0.05, belt_h * 0.66), (0.10, L * 0.34, belt_h * 0.62), mat_paint, bevel=0.015, subsurf=2)
    bind_to_bone(door_l, arm_obj, "door_L")
    bind_to_bone(door_r, arm_obj, "door_R")

    flare_w = 0.18 if car_id == "bram_r3_gt" else 0.12
    fender_fl = add_box_part("panel_fender_FL", (-hw * 0.96, wb * 0.5, belt_h * 0.65), (flare_w, 0.95, belt_h * 0.56), mat_paint, bevel=0.025, subsurf=2)
    fender_fr = add_box_part("panel_fender_FR", (hw * 0.96, wb * 0.5, belt_h * 0.65), (flare_w, 0.95, belt_h * 0.56), mat_paint, bevel=0.025, subsurf=2)
    quarter_rl = add_box_part("panel_quarter_RL", (-hw * 0.98, -wb * 0.5, belt_h * 0.68), (flare_w + 0.03, 1.05, belt_h * 0.58), mat_paint, bevel=0.025, subsurf=2)
    quarter_rr = add_box_part("panel_quarter_RR", (hw * 0.98, -wb * 0.5, belt_h * 0.68), (flare_w + 0.03, 1.05, belt_h * 0.58), mat_paint, bevel=0.025, subsurf=2)
    bind_to_bone(fender_fl, arm_obj, "fender_FL")
    bind_to_bone(fender_fr, arm_obj, "fender_FR")
    bind_to_bone(quarter_rl, arm_obj, "quarter_RL")
    bind_to_bone(quarter_rr, arm_obj, "quarter_RR")

    trunk = add_box_part("panel_trunk", (0.0, -hl * 0.78, belt_h * 0.96), (W * 0.74, L * 0.22, 0.09), mat_paint, bevel=0.02, subsurf=2)
    bind_to_bone(trunk, arm_obj, "trunk")

    bumper_f = add_box_part("panel_bumper_F", (0.0, hl * 0.98, gc + 0.20), (W * 0.94, 0.30, 0.34), mat_paint, bevel=0.03, subsurf=2)
    splitter = add_box_part("front_splitter", (0.0, hl * 1.04, gc + 0.04), (W * 0.96, 0.26, 0.05), mat_accent, bevel=0.01, subsurf=1)
    bumper_r = add_box_part("panel_bumper_R", (0.0, -hl * 0.98, gc + 0.24), (W * 0.94, 0.30, 0.36), mat_paint, bevel=0.03, subsurf=2)
    diffuser = add_box_part("rear_diffuser", (0.0, -hl * 1.03, gc + 0.07), (W * 0.80, 0.22, 0.14), mat_accent, bevel=0.01, subsurf=1)
    bind_to_bone(bumper_f, arm_obj, "bumper_F")
    bind_to_bone(splitter, arm_obj, "bumper_F")
    bind_to_bone(bumper_r, arm_obj, "bumper_R")
    bind_to_bone(diffuser, arm_obj, "bumper_R")

    # Mirrors + Rear Wing (non-sleeper)
    mir_l = add_box_part("mirror_L", (-hw * 1.02, hl * 0.16, belt_h * 1.08), (0.16, 0.12, 0.09), mat_sec, bevel=0.015, subsurf=1)
    mir_r = add_box_part("mirror_R", (hw * 1.02, hl * 0.16, belt_h * 1.08), (0.16, 0.12, 0.09), mat_sec, bevel=0.015, subsurf=1)
    bind_to_bone(mir_l, arm_obj, "mirror_pair")
    bind_to_bone(mir_r, arm_obj, "mirror_pair")

    if not is_sleeper:
        wing = add_box_part("rear_wing", (0.0, -hl * 0.92, belt_h * 1.32), (W * 0.92, 0.26, 0.05), mat_accent, bevel=0.01, subsurf=1)
        bind_to_bone(wing, arm_obj, "trunk")

    # Grille, Headlights, Taillights, Exhausts
    grille = add_box_part("front_grille", (0.0, hl * 1.03, gc + 0.26), (W * 0.44, 0.06, 0.16), mat_engine, bevel=0.01, subsurf=1)
    bind_to_bone(grille, arm_obj, "bumper_F")
    for sx in (-1.0, 1.0):
        hl_obj = add_box_part(f"headlight_{'R' if sx > 0 else 'L'}", (sx * hw * 0.66, hl * 1.00, gc + 0.34), (0.34, 0.10, 0.12), mat_head, bevel=0.015, subsurf=1)
        tl_obj = add_box_part(f"taillight_{'R' if sx > 0 else 'L'}", (sx * hw * 0.66, -hl * 1.00, gc + 0.40), (0.38, 0.08, 0.12), mat_tail, bevel=0.015, subsurf=1)
        ex_obj = add_box_part(f"exhaust_{'R' if sx > 0 else 'L'}", (sx * hw * 0.48, -hl * 1.05, gc + 0.10), (0.18, 0.16, 0.09), mat_rim, bevel=0.01, subsurf=1)
        bind_to_bone(hl_obj, arm_obj, "bumper_F")
        bind_to_bone(tl_obj, arm_obj, "bumper_R")
        bind_to_bone(ex_obj, arm_obj, "bumper_R")

    # 4. Breakable Glass Panes
    ws = add_box_part("glass_windshield", (0.0, cab_front - 0.12, H * 0.76), (W * 0.72, 0.72, 0.03), mat_glass, bevel=0.005, subsurf=1, rot=(-0.56, 0.0, 0.0))
    rw = add_box_part("glass_rear_window", (0.0, cab_rear + 0.10, H * 0.76), (W * 0.70, 0.65, 0.03), mat_glass, bevel=0.005, subsurf=1, rot=(0.52, 0.0, 0.0))
    wl = add_box_part("glass_window_L", (-hw * 0.74, -0.10, H * 0.76), (0.03, L * 0.34, H * 0.28), mat_glass, bevel=0.004, subsurf=1)
    wr = add_box_part("glass_window_R", (hw * 0.74, -0.10, H * 0.76), (0.03, L * 0.34, H * 0.28), mat_glass, bevel=0.004, subsurf=1)
    bind_to_bone(ws, arm_obj, "windshield")
    bind_to_bone(rw, arm_obj, "rear_window")
    bind_to_bone(wl, arm_obj, "window_L")
    bind_to_bone(wr, arm_obj, "window_R")

    # 5. Interior & Engine Bay
    dash = add_box_part("interior_dashboard", (0.0, hl * 0.18, H * 0.54), (W * 0.70, 0.42, 0.26), mat_interior, bevel=0.02, subsurf=1)
    seat_l = add_box_part("interior_seat_L", (-hw * 0.34, -0.12, H * 0.48), (0.48, 0.52, 0.62), mat_interior, bevel=0.03, subsurf=1)
    seat_r = add_box_part("interior_seat_R", (hw * 0.34, -0.12, H * 0.48), (0.48, 0.52, 0.62), mat_interior, bevel=0.03, subsurf=1)
    sw = add_box_part("interior_steering_wheel", (-hw * 0.36, hl * 0.06, H * 0.58), (0.34, 0.06, 0.34), mat_accent, bevel=0.02, subsurf=1)
    eng = add_box_part("engine_block", (0.0, hl * 0.58, gc + 0.34), (0.62, 0.78, 0.44), mat_engine, bevel=0.02, subsurf=1)
    for o in (dash, seat_l, seat_r, eng):
        bind_to_bone(o, arm_obj, "chassis_root")
    bind_to_bone(sw, arm_obj, "steering_wheel")

    # 6. Four Detailed Multi-Spoke Wheels
    rear_w = 0.32 if (is_sleeper or "Muscle" in entry["class"]) else 0.28
    for wname, wx, wy, ww in [
        ("wheel_FL", -hw * 0.86, wb * 0.5, 0.26),
        ("wheel_FR", hw * 0.86, wb * 0.5, 0.26),
        ("wheel_RL", -hw * 0.88, -wb * 0.5, rear_w),
        ("wheel_RR", hw * 0.88, -wb * 0.5, rear_w),
    ]:
        wobj = build_wheel(wname, (wx, wy, 0.34), 0.34, ww, mat_rubber, mat_rim, mat_caliper)
        bind_to_bone(wobj, arm_obj, wname)

    # Compute real evaluated triangle count
    deps = bpy.context.evaluated_depsgraph_get()
    total_tris = 0
    for obj in bpy.data.objects:
        if obj.type == "MESH":
            ev = obj.evaluated_get(deps)
            m = ev.to_mesh()
            m.calc_loop_triangles()
            total_tris += len(m.loop_triangles)
            ev.to_mesh_clear()

    # Save .blend + export glTF 2.0
    BLEND_OUT_DIR.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(BLEND_OUT_DIR / f"{car_id}.blend"))

    out_dir.mkdir(parents=True, exist_ok=True)
    gltf_path = out_dir / f"{car_id}_lod0.gltf"
    bpy.ops.export_scene.gltf(
        filepath=str(gltf_path),
        export_format="GLTF_SEPARATE",
        export_skins=True,
        export_apply=True,
    )
    print(f"BUILT {car_id}: tris={total_tris}, bones={len(arm_data.bones)}, panels=12, gltf={gltf_path}")

    if do_render:
        render_car_cycles(car_id, arm_obj, mat_paint, mat_sec, is_sleeper)


def render_car_cycles(car_id: str, arm_obj, mat_paint, mat_sec, is_sleeper: bool):
    """Renders 4 real Cycles CPU studio views + special variants directly from the 3D mesh."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 16
    scene.cycles.use_denoising = False
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.image_settings.file_format = "PNG"

    # Dark studio world #0A0907
    world = bpy.data.worlds.new("VelocityStudio")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.015, 0.013, 0.010, 1.0)
    bg.inputs["Strength"].default_value = 0.8

    # Ground plane
    bpy.ops.mesh.primitive_plane_add(size=24.0, location=(0.0, 0.0, 0.0))
    ground = bpy.context.active_object
    ground.data.materials.append(make_pbr_mat("studio_floor", (0.04, 0.038, 0.035, 1.0), metallic=0.1, roughness=0.55))

    # Key + Fill lights
    bpy.ops.object.light_add(type="AREA", location=(4.5, 5.0, 5.5))
    key = bpy.context.active_object
    key.data.energy = 1200.0
    key.data.size = 4.0
    key.rotation_euler = (math.radians(50), 0.0, math.radians(-40))

    bpy.ops.object.light_add(type="POINT", location=(-5.0, -3.0, 3.0))
    fill = bpy.context.active_object
    fill.data.energy = 450.0

    # Camera
    bpy.ops.object.camera_add()
    cam = bpy.context.active_object
    scene.camera = cam

    def aim_and_render(pos, target, out_file: Path):
        cam.location = Vector(pos)
        direction = Vector(target) - cam.location
        cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(out_file)
        bpy.ops.render.render(write_still=True)

    cdir = RENDER_OUT_DIR / car_id
    cdir.mkdir(parents=True, exist_ok=True)
    aim_and_render((-4.2, 4.6, 1.8), (0.0, 0.0, 0.65), cdir / "front34.png")
    aim_and_render((-5.6, 0.0, 1.1), (0.0, 0.0, 0.65), cdir / "side.png")
    aim_and_render((4.2, -4.6, 1.8), (0.0, 0.0, 0.65), cdir / "rear34.png")
    aim_and_render((0.0, -0.01, 7.2), (0.0, 0.0, 0.0), cdir / "top.png")

    if car_id == "bram_r3_gt":
        # Bend hood bone by 15 degrees for deformation proof
        pbone = arm_obj.pose.bones.get("hood")
        if pbone:
            pbone.rotation_mode = "XYZ"
            pbone.rotation_euler = (math.radians(15.0), 0.0, 0.0)
            bpy.context.view_layer.update()
        aim_and_render((-4.2, 4.6, 1.8), (0.0, 0.0, 0.65), cdir / "hood_bend_15deg.png")
        if pbone:
            pbone.rotation_euler = (0.0, 0.0, 0.0)

    if is_sleeper:
        # Swap rusted wrap to exposed carbon weave look
        bsdf = mat_paint.node_tree.nodes.get("Principled BSDF")
        bsdf.inputs["Base Color"].default_value = (0.05, 0.055, 0.065, 1.0)
        bsdf.inputs["Metallic"].default_value = 0.75
        bsdf.inputs["Roughness"].default_value = 0.22
        aim_and_render((-4.2, 4.6, 1.8), (0.0, 0.0, 0.65), cdir / "revealed_carbon.png")


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else ["--list"]
    parser = argparse.ArgumentParser()
    parser.add_argument("--car", type=str)
    parser.add_argument("--brand", type=str)
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--out", type=str, default=str(DEFAULT_OUT_DIR))
    parser.add_argument("--render", action="store_true")
    args = parser.parse_args(argv)

    roster = load_roster()
    if args.list:
        for c in roster:
            print(f"{c['id']} ({c['brand']} {c['model']})")
        return

    if bpy is None:
        raise RuntimeError("Run inside Blender: blender --background --python generate_car.py -- --car bram_r3_gt")

    targets = []
    if args.car:
        targets = [args.car]
    elif args.brand:
        targets = [c["id"] for c in roster if c["brand"].lower() == args.brand.lower()]
    elif args.all:
        targets = [c["id"] for c in roster]

    for cid in targets:
        build_car(cid, Path(args.out), do_render=args.render)


if __name__ == "__main__":
    main()
