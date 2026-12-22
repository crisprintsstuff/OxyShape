"""Headless integration test invoked by cargo test with Blender installed."""
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector

directory, phase = sys.argv[sys.argv.index("--") + 1:]
addon = Path(__file__).with_name("oxyshape_bridge.py")
assert bpy.ops.preferences.addon_install(filepath=str(addon), overwrite=True) == {'FINISHED'}
assert bpy.ops.preferences.addon_enable(module="oxyshape_bridge") == {'FINISHED'}
bpy.context.window_manager.oxyshape_folder = directory
original = bpy.context.active_object
original.location = (3, -2, 1)
original.rotation_euler.z = math.pi / 2
original.scale = (-1.5, 1.0, 0.75)
bevel = original.modifiers.new("Soften edges", 'BEVEL')
bevel.width = 0.1
bpy.context.view_layer.update()
world = original.matrix_world.copy()
count = len(bpy.data.objects)

if phase == "send":
    assert bpy.ops.oxyshape.send() == {'FINISHED'}
    # A failed send must leave the last complete transfer available.
    slot = Path(directory) / "from-blender.oxybridge"
    previous = slot.read_bytes()
    bpy.ops.mesh.primitive_plane_add()
    try:
        bpy.ops.oxyshape.send()
    except RuntimeError as exc:
        assert "closed mesh" in str(exc)
    else:
        raise AssertionError("Accepted an open plane")
    assert slot.read_bytes() == previous
else:
    assert bpy.ops.oxyshape.receive() == {'FINISHED'}
    obj = bpy.context.active_object
    assert obj != original and len(bpy.data.objects) == count + 1
    if phase == "cut":
        assert obj.data.color_attributes["OxyShape"].domain == 'POINT'
        assert not obj.ray_cast(Vector((3, -2, 4)), Vector((0, 0, -1)))[0]
        hit, point, _, _ = obj.ray_cast(Vector((3.65, -2, 4)), Vector((0, 0, -1)))
        assert hit and abs(point.z - 1.75) < 0.1
    else:
        assert abs(obj.dimensions.x - 1.9) < 0.1
    obj.location.x += 2
    bpy.context.view_layer.update()
    assert bpy.ops.oxyshape.send() == {'FINISHED'}
    slot = Path(directory) / "from-oxyshape.oxybridge"
    slot.write_bytes(slot.read_bytes()[:-1])
    try:
        bpy.ops.oxyshape.receive()
    except RuntimeError as exc:
        assert "file size" in str(exc)
    else:
        raise AssertionError("Accepted a truncated mesh")
    assert bpy.context.active_object == obj and len(bpy.data.objects) == count + 1

assert original.matrix_world == world
assert len(original.data.polygons) == 6 and len(original.modifiers) == 1
assert bpy.ops.preferences.addon_disable(module="oxyshape_bridge") == {'FINISHED'}
