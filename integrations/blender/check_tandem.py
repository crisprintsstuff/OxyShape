"""Exercise linked updates across Blender restarts in an isolated user directory."""
from pathlib import Path
import sys

import bpy

directory, phase = sys.argv[sys.argv.index("--") + 1:]
addon = Path(__file__).with_name("oxyshape_bridge.py")
assert bpy.ops.preferences.addon_install(filepath=str(addon), overwrite=True) == {'FINISHED'}
assert bpy.ops.preferences.addon_enable(module="oxyshape_bridge") == {'FINISHED'}
path = str(Path(directory) / "linked.blend")
if phase != "source":
    assert bpy.ops.wm.open_mainfile(filepath=path, load_ui=False) == {'FINISHED'}
bpy.context.window_manager.oxyshape_folder = directory
state = bpy.context.scene.oxyshape_tandem


def execute(action, error=None):
    try:
        result = bpy.ops.oxyshape.tandem(action=action)
    except RuntimeError as exc:
        if not error or error not in str(exc):
            raise
    else:
        assert not error and result == {'FINISHED'}, (action, result)


if phase == "source":
    obj = bpy.context.active_object
    obj.location.x = 2
    obj.scale = (-0.5, 0.6, 0.75)
    bpy.context.view_layer.update()
    execute("MESH")
    assert state.source == obj and not state.result
elif phase == "edit":
    execute("UPDATE")
    assert len(state.controls) == 3
    assert state.source.name == "Cube"
    assert state.result != state.source
    state.result.name = "Named result"
    state.result.data.materials.append(bpy.data.materials.new("Test surface"))
    state.result.modifiers.new("Smooth", 'SMOOTH')
    state.source.location.x = 2.5
    bpy.context.view_layer.update()
    state.controls[0]["center"][1] += 0.3
    state.controls[2]["radius"] = 0.27
    execute("UPDATE", "Unsent")
    execute("SEND")
    execute("UPDATE", "Stale")
elif phase == "refresh":
    previous = state.result
    old = previous.data.as_pointer()
    count = len(bpy.data.objects)
    execute("UPDATE")
    assert state.result == previous and len(bpy.data.objects) == count
    assert state.result.data.as_pointer() != old
    assert state.result.name == "Named result"
    assert state.result.data.materials[0].name == "Test surface"
    assert state.result.modifiers["Smooth"]
    assert state.controls[2]["radius"] == 0.27
    assert state.source.location.x == 2.5 and len(state.source.data.polygons) == 6
    state.result.data.vertices[0].co.x += 1.0
    execute("UPDATE", "Result mesh changed")
    execute("KEEP")
    execute("UPDATE")
    assert previous != state.result and len(bpy.data.objects) == count + 1
    execute("UNLINK")
    assert not bpy.context.scene.oxyshape_tandem.link
    execute("STACK")
else:
    execute("UPDATE")
    assert not state.source and len(state.controls) == 7
    state.controls[1]["scale"] = 1.25
    state.controls[4].operation = 'intersect'
    execute("SEND")

assert bpy.ops.wm.save_as_mainfile(filepath=path) == {'FINISHED'}
