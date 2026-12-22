"""Exercise the actual add-on in Blender with a controlled clock and local replies."""
import json
from pathlib import Path
import sys

import bpy

directory = Path(sys.argv[sys.argv.index("--") + 1])
addon = Path(__file__).with_name("oxyshape_bridge.py")
assert bpy.ops.preferences.addon_install(filepath=str(addon), overwrite=True) == {'FINISHED'}
assert bpy.ops.preferences.addon_enable(module="oxyshape_bridge") == {'FINISHED'}
import oxyshape_bridge as bridge

context = bpy.context
context.window_manager.oxyshape_folder = str(directory)
source = context.active_object
state = context.scene.oxyshape_tandem
request = directory / "tandem-source.oxybridge"
result = directory / "tandem-result.oxybridge"
clock = bridge.time.monotonic()


def tick():
    global clock
    clock += 1
    bridge._live.step(context, clock)


def reply(radius, revision=None):
    # An evaluated cube stands in for the contour. Test real bakes separately.
    row = {"type": "shape", "primitive": {
        "shape": {"kind": "sphere", "radius": radius}, "center": [0., 0., 0.],
        "enabled": True, "operation": "subtract", "blend": 0.,
    }}
    ticket = {"link": state.link, "revision": revision or state.revision}
    data = json.dumps({"ticket": ticket, "rows": [row]}).encode()
    geometry = bridge.INPUT + bridge.encode(context, source)[8:]
    bridge.publish(result, bridge.TANDEM.pack(bridge.REPLY, len(data)) + data + geometry)


assert bpy.ops.oxyshape.tandem(action='MESH') == {'FINISHED'}
assert not bridge._live
assert bpy.ops.oxyshape.live() == {'FINISHED'}
assert bpy.app.timers.is_registered(bridge.live_timer)
assert bridge.mark_source in bpy.app.handlers.depsgraph_update_post
initial = state.revision
reply(0.3, "0" * 32)
tick()
assert state.result is None
reply(0.3)
tick()
obj = state.result
assert obj and obj != source
first_mesh = obj.data.as_pointer()
tick()
assert state.revision == initial and obj.data.as_pointer() == first_mesh

# Don't lose a second slider edit while OxyShape is still baking the first.
state.controls[0]["radius"] = 0.4
tick()
assert state.revision == initial
tick()
sent = state.revision
assert sent != initial
state.controls[0]["radius"] = 0.5
tick()
tick()
assert state.revision == sent
reply(0.4)
tick()
edits = bridge.packet_info(request, bridge.REQUEST)["edits"]
assert edits["original"][0]["primitive"]["shape"]["radius"] == 0.4
assert edits["updated"][0]["primitive"]["shape"]["radius"] == 0.5
reply(0.5)
tick()
assert state.result == obj and state.controls[0]["radius"] == 0.5

# A real dependency graph change resends the source, never the result.
before = state.revision
source.location.x += 2
context.view_layer.update()
assert bridge._live.source_dirty
tick()
assert state.revision != before and request.read_bytes().endswith(bridge.encode(context, source))
reply(0.65)
tick()
assert state.result == obj and state.controls[0]["radius"] == 0.65
sent = state.revision
tick()
assert state.revision == sent

# A newer OxyShape stack can conflict with an edit queued during a bake.
state.controls[0]["radius"] = 0.7
tick()
tick()
sent = state.revision
state.controls[0]["radius"] = 0.8
tick()
reply(0.9)
bridge._live.due = None
assert bridge.live_timer() is None and "Both stacks changed" in bridge._live_notice
assert state.controls[0]["radius"] == 0.8 and state.revision == sent
assert bridge.mark_source not in bpy.app.handlers.depsgraph_update_post
assert bpy.ops.oxyshape.tandem(action='RESET') == {'FINISHED'}
assert bpy.ops.oxyshape.live() == {'FINISHED'}
bridge.pause_history()
assert bridge.live_timer() is None
assert bpy.ops.oxyshape.live() == {'FINISHED'}
assert bpy.ops.oxyshape.tandem(action='UNLINK') == {'FINISHED'}
assert not bridge._live and obj.name in bpy.data.objects
assert bpy.ops.preferences.addon_disable(module="oxyshape_bridge") == {'FINISHED'}
assert not bpy.app.timers.is_registered(bridge.live_timer)
