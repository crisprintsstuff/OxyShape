# MIT License
#
# Copyright (c) 2026 OxyShape Contributors
#
# Permission is hereby granted, free of charge, to any person obtaining a copy
# of this software and associated documentation files (the "Software"), to deal
# in the Software without restriction, including without limitation the rights
# to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
# copies of the Software, and to permit persons to whom the Software is
# furnished to do so, subject to the following conditions:
#
# The above copyright notice and this permission notice shall be included in all
# copies or substantial portions of the Software.
#
# THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
# IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
# FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
# AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
# LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
# OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
# SOFTWARE.

"""Local mesh copies and optional session-only live tandem modeling."""

from array import array
import hashlib
import json
import math
import os
from pathlib import Path
from struct import Struct
import tempfile
import time
import textwrap
import uuid

import bpy

bl_info = {
    "name": "OxyShape Bridge",
    "author": "OxyShape Contributors",
    "version": (1, 3, 0),
    "blender": (4, 2, 0),
    "location": "3D Viewport > Sidebar > OxyShape",
    "description": "Link a mesh and editable stack or exchange independent mesh copies",
    "category": "Import-Export",
}

HEADER = Struct("<8sIII")
VECTOR = Struct("<3f")
FACE = Struct("<3I")
INPUT = b"OXY2BL\x01\0"
OUTPUT = b"BL2OXY\x01\0"
LIMIT = 250_000


def folder(context):
    path = Path(bpy.path.abspath(context.window_manager.oxyshape_folder))
    if not path.is_absolute() or not path.is_dir():
        raise ValueError("Choose the same absolute folder as in OxyShape")
    return path


def check_counts(n, m):
    if not (4 <= n <= LIMIT and 4 <= m <= LIMIT):
        raise ValueError("Use a closed mesh with 4–250,000 vertices and triangles each")


def check_position(p):
    if not all(-10_000 <= x <= 10_000 for x in p):
        raise ValueError("World coordinates must be finite and within ±10,000")


def encode(context, source):
    obj = source.evaluated_get(context.evaluated_depsgraph_get())
    mesh = obj.to_mesh()
    try:
        mesh.calc_loop_triangles()
        n, m = len(mesh.vertices), len(mesh.loop_triangles)
        check_counts(n, m)
        world = obj.matrix_world
        determinant = world.to_3x3().determinant()
        if not determinant:
            raise ValueError("The active mesh has zero scale")
        reverse = determinant < 0
        data = bytearray(HEADER.pack(OUTPUT, n, m, 0))
        for vertex in mesh.vertices:
            x, y, z = world @ vertex.co
            check_position((x, y, z))
            data.extend(VECTOR.pack(x, z, -y))
        edges = set()
        for triangle in mesh.loop_triangles:
            if triangle.area == 0:
                raise ValueError("Remove degenerate faces before sending")
            a, b, c = triangle.vertices
            if reverse:
                b, c = c, b
            for edge in ((a, b), (b, c), (c, a)):
                if edge in edges:
                    raise ValueError("Check for non-manifold edges or inconsistent normals")
                edges.add(edge)
            data.extend(FACE.pack(a, b, c))
        if any((b, a) not in edges for a, b in edges):
            raise ValueError("Close open edges before sending to OxyShape")
        return data
    finally:
        obj.to_mesh_clear()


def publish(path, data):
    tmp = tempfile.NamedTemporaryFile(dir=path.parent, delete=False)
    scratch = Path(tmp.name)
    try:
        with tmp:
            tmp.write(data)
            tmp.flush()
            os.fsync(tmp.fileno())
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise ValueError("Choose a dedicated bridge folder")
        if path.exists():
            with path.open("rb") as old:
                if old.read(8) != data[:8]:
                    raise ValueError("The output is not a Blender bridge file")
        os.replace(scratch, path)
    finally:
        scratch.unlink(missing_ok=True)


def read_mesh(directory):
    path = directory / "from-oxyshape.oxybridge"
    if path.is_symlink() or not path.is_file():
        raise ValueError("Send a mesh from OxyShape to this folder first")
    with path.open("rb") as file:
        return decode_mesh(file)


def decode_mesh(file):
    header = file.read(HEADER.size)
    if len(header) != HEADER.size:
        raise ValueError("Incomplete OxyShape header")
    magic, n, m, k = HEADER.unpack(header)
    if magic != INPUT or k not in (0, n):
        raise ValueError("Unsupported OxyShape bridge file")
    check_counts(n, m)
    size = VECTOR.size * (n + k) + FACE.size * m
    data = memoryview(file.read(size + 1))
    if len(data) != size:
        raise ValueError("Invalid OxyShape file size")
    split = n * VECTOR.size
    end = split + m * FACE.size
    vertices = []
    for x, y, z in VECTOR.iter_unpack(data[:split]):
        check_position((x, y, z))
        vertices.append((x, -z, y))
    faces = list(FACE.iter_unpack(data[split:end]))
    if any(max(f) >= n or len(set(f)) != 3 for f in faces):
        raise ValueError("Invalid OxyShape triangle")
    colors = []
    for r, g, b in VECTOR.iter_unpack(data[end:]):
        if not all(map(math.isfinite, (r, g, b))):
            raise ValueError("Invalid OxyShape color")
        colors.extend((r, g, b, 1.0))
    return vertices, faces, colors


def build_mesh(vertices, faces, colors):
    mesh = bpy.data.meshes.new("OxyShape")
    try:
        mesh.from_pydata(vertices, [], faces)
        if mesh.validate():
            raise ValueError("Invalid OxyShape mesh")
        if colors:
            attr = mesh.color_attributes.new(name="OxyShape", type='FLOAT_COLOR', domain='POINT')
            attr.data.foreach_set("color", colors)
        mesh.update()
        return mesh
    except Exception:
        bpy.data.meshes.remove(mesh)
        raise


def new_object(context, mesh):
    obj = None
    try:
        obj = bpy.data.objects.new("OxyShape", mesh)
        context.scene.collection.objects.link(obj)
        for old in context.selected_objects:
            old.select_set(False)
        obj.select_set(True)
        context.view_layer.objects.active = obj
        return obj
    except Exception:
        if obj:
            bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
        raise


class OXYSHAPE_OT_send(bpy.types.Operator):
    bl_idname = "oxyshape.send"
    bl_label = "Send to OxyShape"
    bl_description = "Replace the last send with a world-space copy of the active evaluated mesh"

    @classmethod
    def poll(cls, context):
        obj = context.active_object
        return context.mode == 'OBJECT' and obj is not None and obj.type == 'MESH'

    def execute(self, context):
        try:
            publish(folder(context) / "from-blender.oxybridge", encode(context, context.active_object))
        except (OSError, ValueError, RuntimeError, OverflowError) as error:
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        self.report({'INFO'}, "In OxyShape, choose File > Blender bridge > Receive from Blender")
        return {'FINISHED'}


class OXYSHAPE_OT_receive(bpy.types.Operator):
    bl_idname = "oxyshape.receive"
    bl_label = "Receive from OxyShape"
    bl_description = "Import the latest send as a new object, keeping the original"
    bl_options = {'UNDO'}

    @classmethod
    def poll(cls, context):
        return context.mode == 'OBJECT'

    def execute(self, context):
        try:
            new_object(context, build_mesh(*read_mesh(folder(context))))
        except (OSError, ValueError, RuntimeError, OverflowError) as error:
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        return {'FINISHED'}


# A link belongs to the scene. Only the two fixed filenames use the
# user-selected directory, which stays outside the saved .blend.
TANDEM = Struct("<8sI")
REQUEST = b"BL2OXY\x02\0"
REPLY = b"OXY2BL\x02\0"
MAX_JSON = 512 * 1024


def operands(rows, depth=0):
    if not isinstance(rows, list) or len(rows) > 64:
        raise ValueError("Invalid OxyShape stack")
    for index, row in enumerate(rows, 1):
        prefix = "    " * depth + f"{index}. "
        if "group" in row:
            if depth >= 3:
                raise ValueError("OxyShape supports up to three group levels")
            yield prefix + "Group", row["group"]
            yield from operands(row["members"], depth + 1)
        else:
            yield prefix, row if depth else row["primitive"]


def fields(operand):
    # Only expose known numeric fields. Keep every other setting verbatim.
    shape = operand.get("shape", {})
    for key in ("enabled", "center", "blend", "degrees", "scale", "pivot"):
        if key in operand:
            yield key, operand, key
    for key in ("degrees", "size", "radius", "height", "length", "rounding",
                "width", "top_radius", "bottom_radius"):
        if key in shape:
            yield key, shape, key
    operation = operand["operation"]
    if isinstance(operation, dict):
        for settings in operation.values():
            for key in ("thickness", "clearance", "height", "depth", "gap"):
                if key in settings:
                    yield "operation_" + key, settings, key


class OXYSHAPE_PG_operand(bpy.types.PropertyGroup):
    operation: bpy.props.EnumProperty(name="Boolean", items=[
        ('add', "Add", ""), ('subtract', "Subtract", ""), ('intersect', "Intersect", ""),
    ])


class OXYSHAPE_PG_link(bpy.types.PropertyGroup):
    link: bpy.props.StringProperty()
    revision: bpy.props.StringProperty()
    uses_mesh: bpy.props.BoolProperty()
    source: bpy.props.PointerProperty(type=bpy.types.Object)
    result: bpy.props.PointerProperty(type=bpy.types.Object)
    signature: bpy.props.StringProperty()
    original: bpy.props.StringProperty(default="[]")
    submitted: bpy.props.StringProperty(default="[]")
    controls: bpy.props.CollectionProperty(type=OXYSHAPE_PG_operand)
    active: bpy.props.IntProperty()


def stack_controls(rows):
    controls = []
    for label, operand in operands(rows):
        if len(controls) >= 128:
            raise ValueError("Too many OxyShape operands")
        operation = operand["operation"]
        label += operand.get("shape", {}).get("kind", "")
        if isinstance(operation, dict):
            label += " · " + next(iter(operation), "")
        values = {name: owner[key] for name, owner, key in fields(operand)}
        if "shape" in operand:
            values["local_scale"] = operand.get("local_scale", [1.0] * 3)
        for key, value in values.items():
            if key == "enabled":
                if type(value) is not bool:
                    raise ValueError("Invalid enabled flag")
                continue
            numbers = value if isinstance(value, list) else [value]
            length = 3 if key in ("center", "size", "pivot", "degrees", "local_scale") else 1
            if len(numbers) != length or not all(
                type(n) in (float, int) and math.isfinite(n) and abs(n) <= 1e10 for n in numbers
            ):
                raise ValueError("Invalid stack control")
        op = operation if operation in ("add", "subtract", "intersect") else 'special'
        controls.append((label.replace("_", " ").title(), op, values))
    return controls


def load_controls(state, rows, controls):
    state.controls.clear()
    for label, op, values in controls:
        item = state.controls.add()
        item.name = label
        if op != 'special':
            item.operation = op
        for key, value in values.items():
            item[key] = value
    state.active = min(max(0, state.active), max(0, len(controls) - 1))
    state.original = state.submitted = json.dumps(rows)


def edited_rows(state):
    rows = json.loads(state.original)
    for item, (_, operand) in zip(state.controls, operands(rows), strict=True):
        for name, owner, key in fields(operand):
            value = item[name]
            owner[key] = list(value) if isinstance(owner[key], list) else value
        if "shape" in operand:
            scale = list(item["local_scale"])
            if scale != [1.0] * 3 or "local_scale" in operand:
                operand["local_scale"] = scale
        if item.is_property_set("operation"):
            operand["operation"] = item.operation
    return rows


def signature(mesh):
    # Only replace an untouched generated mesh. Object transforms, modifiers
    # and material slots live outside this geometry and can be kept.
    if mesh.shape_keys or mesh.uv_layers or mesh.has_custom_normals:
        return None
    digest = hashlib.sha256()
    for values, key, kind, width in (
        (mesh.vertices, "co", "f", 3), (mesh.loops, "vertex_index", "i", 1),
        (mesh.polygons, "material_index", "i", 1),
        (mesh.polygons, "use_smooth", "b", 1),
    ):
        data = array(kind, [0]) * (len(values) * width)
        values.foreach_get(key, data)
        digest.update(data)
    for attr in mesh.attributes:
        if attr.name.startswith(".select"):
            continue
        digest.update(attr.name.encode())
        if attr.data_type == 'FLOAT_COLOR':
            colors = array("f", [0]) * (4 * len(attr.data))
            attr.data.foreach_get("color", colors)
            digest.update(colors)
    return digest.hexdigest()


def submit(context, state, mode, mesh=None):
    start = mode in ('MESH', 'STACK')
    source = context.active_object if mode == 'MESH' else None
    if not start and state.uses_mesh:
        source = state.source
        if not source or source.name not in context.view_layer.objects:
            raise ValueError("Restore the linked source in this view layer or unlink")
    if source and (source.type != 'MESH' or source == state.result):
        raise ValueError("Choose a separate source mesh")
    if mode == 'MESH' and not source:
        raise ValueError("Select an active mesh first")
    ticket = {"link": uuid.uuid4().hex if start else state.link, "revision": uuid.uuid4().hex}
    request = {"ticket": ticket}
    updated = []
    if not start:
        original = json.loads(state.original)
        updated = edited_rows(state) if mode == 'SEND' else original
        if original != updated:
            request["edits"] = {"original": original, "updated": updated}
    data = json.dumps(request, allow_nan=False, separators=(",", ":")).encode()
    if len(data) > MAX_JSON:
        raise ValueError("The stack exceeds the transfer limit")
    if mesh is None:
        mesh = encode(context, source) if source else b""
    publish(folder(context) / "tandem-source.oxybridge", TANDEM.pack(REQUEST, len(data)) + data + mesh)
    if start:
        state.link = ticket["link"]
        state.source = source
        state.uses_mesh = bool(source)
    elif mode == 'RESET':
        load_controls(state, updated, stack_controls(updated))
    state.revision = ticket["revision"]
    state.submitted = json.dumps(updated)
    return mesh


def read_envelope(file, marker):
    header = file.read(TANDEM.size)
    if len(header) != TANDEM.size:
        raise ValueError("Incomplete tandem header")
    magic, size = TANDEM.unpack(header)
    if magic != marker or size > MAX_JSON:
        raise ValueError("Invalid tandem header")
    data = file.read(size)
    if len(data) != size:
        raise ValueError("Truncated tandem packet")
    return json.loads(data)


def update_result(context, state):
    if edited_rows(state) != json.loads(state.submitted):
        raise ValueError("Unsent stack changes. Send changes or discard edits first")
    path = folder(context) / "tandem-result.oxybridge"
    if path.is_symlink() or not path.is_file():
        raise ValueError("Publish a tandem result in OxyShape first")
    with path.open("rb") as file:
        reply = read_envelope(file, REPLY)
        if reply["ticket"] != {"link": state.link, "revision": state.revision}:
            raise ValueError("Stale result or different link. Pull and publish in OxyShape")
        controls = stack_controls(reply["rows"])
        geometry = decode_mesh(file)
    obj = state.result
    if obj and (obj == state.source or obj.type != 'MESH' or obj.library
                or obj.name not in context.scene.objects or obj.vertex_groups
                or signature(obj.data) != state.signature):
        raise ValueError("Result mesh changed. Keep it as a copy before updating")
    mesh = build_mesh(*geometry)
    mark = signature(mesh)
    if obj:
        old = obj.data
        try:
            for material in old.materials:
                mesh.materials.append(material)
            obj.data = mesh
        except Exception:
            bpy.data.meshes.remove(mesh)
            raise
        if old.users == 0:
            bpy.data.meshes.remove(old)
    else:
        state.result = new_object(context, mesh)
    state.signature = mark
    load_controls(state, reply["rows"], controls)


# Session-only. No file can opt a new scene into monitoring a folder.
_live = None
_live_notice = ""
POLL = 0.25
SETTLE = 0.45


def packet_info(path, marker):
    if path.is_symlink() or not path.is_file():
        raise ValueError("Missing or unsafe tandem file")
    with path.open("rb") as file:
        return read_envelope(file, marker)


def check_partner(directory, state):
    request = packet_info(directory / "tandem-source.oxybridge", REQUEST)
    if request["ticket"] != {"link": state.link, "revision": state.revision}:
        raise ValueError("Another session changed the link. Check the bridge folder")


def same_values(a, b):
    # Blender's numeric controls can be doubles. OxyShape serializes f32.
    if isinstance(a, dict):
        return isinstance(b, dict) and a.keys() == b.keys() and all(same_values(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return isinstance(b, list) and len(a) == len(b) and all(map(same_values, a, b))
    if isinstance(a, float) and isinstance(b, (int, float)):
        return Struct("<f").pack(a) == Struct("<f").pack(b)
    return a == b


class Live:
    def __init__(self, context, state):
        self.scene = context.scene.as_pointer()
        self.directory = folder(context)
        self.link = state.link
        self.stamp = None
        self.rows = edited_rows(state)
        self.due = None
        self.source_dirty = False
        self.waiting = True
        check_partner(self.directory, state)
        self.mesh = submit(context, state, 'SEND')
        self.candidate = self.mesh
        self.revision = state.revision

    def step(self, context, now):
        state = context.scene.oxyshape_tandem
        if (context.scene.as_pointer() != self.scene or self.directory != folder(context)
                or state.link != self.link or state.revision != self.revision):
            raise ValueError("Scene, link or folder changed")
        if state.uses_mesh and not state.source:
            raise ValueError("Linked source was removed")
        if context.mode != 'OBJECT' or (context.screen and context.screen.is_animation_playing):
            return

        rows = edited_rows(state)
        if rows != self.rows:
            self.rows = rows
            self.due = now + SETTLE
        if self.due is not None and now < self.due:
            return

        if self.source_dirty:
            self.source_dirty = False
            self.candidate = encode(context, state.source)
        mesh = self.candidate
        self.due = None
        submitted = json.loads(state.submitted)
        dirty = rows != submitted or mesh != self.mesh

        # One outstanding stack edit at a time. If the user kept adjusting a
        # control, acknowledge the previous values without replacing the UI.
        if dirty and self.waiting and state.original != state.submitted:
            reply = self.reply(state)
            if not reply:
                return
            if not same_values(submitted, reply["rows"]):
                raise ValueError("Both stacks changed. Review the edits before resuming")
            state.original = json.dumps(reply["rows"])
        if dirty:
            check_partner(self.directory, state)
            self.mesh = submit(context, state, 'SEND', mesh)
            self.revision = state.revision
            self.waiting = True
        elif self.reply(state):
            # Use an undoable operator, never mutate Blender data in a
            # dependency graph handler. Recheck the ticket on the actual read.
            if bpy.ops.oxyshape.tandem('EXEC_DEFAULT', True, action='UPDATE') != {'FINISHED'}:
                raise ValueError("Result update was cancelled")
            self.rows = edited_rows(state)
            self.waiting = False

    def reply(self, state):
        path = self.directory / "tandem-result.oxybridge"
        if not path.exists():
            return None
        meta = path.stat()
        stamp = (meta.st_ino, meta.st_mtime_ns, meta.st_size)
        if stamp == self.stamp:
            return None
        reply = packet_info(path, REPLY)
        self.stamp = stamp
        if reply["ticket"] == {"link": self.link, "revision": self.revision}:
            return reply
        # An older reply can remain on disk until the current bake finishes.
        check_partner(self.directory, state)
        return None


def mark_source(scene, depsgraph):
    if not _live or scene.as_pointer() != _live.scene:
        return
    source = scene.oxyshape_tandem.source
    if source and any(update.id.original in (source, source.data) for update in depsgraph.updates):
        _live.source_dirty = True
        _live.due = time.monotonic() + SETTLE


def stop_live(message=""):
    global _live, _live_notice
    _live = None
    _live_notice = message
    if mark_source in bpy.app.handlers.depsgraph_update_post:
        bpy.app.handlers.depsgraph_update_post.remove(mark_source)


@bpy.app.handlers.persistent
def pause_history(*_):
    if _live:
        stop_live("Paused for undo or redo")


@bpy.app.handlers.persistent
def reset_session(*_):
    stop_live()


def live_timer():
    if _live is None:
        return None
    waiting = _live.waiting
    try:
        _live.step(bpy.context, time.monotonic())
    except Exception as error:
        stop_live(f"Paused · {error}")
    if not _live or waiting != _live.waiting:
        for window in bpy.context.window_manager.windows:
            for area in window.screen.areas:
                if area.type == 'VIEW_3D':
                    area.tag_redraw()
    return POLL if _live else None


class OXYSHAPE_OT_live(bpy.types.Operator):
    bl_idname = "oxyshape.live"
    bl_label = "Live sync"
    bl_description = "Automatically send changes and refresh the linked result for this session"

    def execute(self, context):
        global _live
        if _live:
            stop_live()
            return {'FINISHED'}
        state = context.scene.oxyshape_tandem
        if not state.link or context.mode != 'OBJECT':
            self.report({'ERROR'}, "Start a link in Object Mode first")
            return {'CANCELLED'}
        try:
            stop_live()
            _live = Live(context, state)
            bpy.app.handlers.depsgraph_update_post.append(mark_source)
            if not bpy.app.timers.is_registered(live_timer):
                bpy.app.timers.register(live_timer, first_interval=POLL)
        except Exception as error:
            stop_live()
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        return {'FINISHED'}


class OXYSHAPE_OT_tandem(bpy.types.Operator):
    bl_idname = "oxyshape.tandem"
    bl_label = "OxyShape Tandem"
    bl_options = {'UNDO'}

    action: bpy.props.EnumProperty(items=[
        ('MESH', "Link active mesh", "Send the active evaluated mesh as the base"),
        ('STACK', "Link stack only", "Keep the OxyShape project's existing base"),
        ('SEND', "Send changes", "Send linked source and edited stack parameters"),
        ('UPDATE', "Update result", "Refresh the generated object from OxyShape"),
        ('RESET', "Discard stack edits", "Resend the source without Blender stack edits"),
        ('KEEP', "Keep result as copy", "Leave this result untouched and create a fresh one next time"),
        ('UNLINK', "Unlink", "Keep both objects and stop updating this pair"),
    ])

    @classmethod
    def poll(cls, context):
        return context.mode == 'OBJECT'

    @classmethod
    def description(cls, context, properties):
        return properties.bl_rna.properties["action"].enum_items[properties.action].description

    def execute(self, context):
        state = context.scene.oxyshape_tandem
        try:
            if self.action != 'UPDATE':
                stop_live()
            starting = self.action in ('MESH', 'STACK')
            if starting == bool(state.link):
                raise ValueError("Check the current tandem link")
            if self.action == 'UNLINK':
                context.scene.property_unset("oxyshape_tandem")
            elif self.action == 'KEEP':
                state.result = None
            elif self.action == 'UPDATE':
                update_result(context, state)
            else:
                submit(context, state, self.action)
                self.report({'INFO'}, "In OxyShape choose Pull changes, then Publish result")
        except (OSError, ValueError, RuntimeError, OverflowError, KeyError, TypeError,
                AttributeError, RecursionError) as error:
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        return {'FINISHED'}


def tandem_panel(layout, state):
    def button(target, action, title):
        target.operator("oxyshape.tandem", text=title).action = action

    box = layout.box()
    box.label(text="Tandem modeling")
    if _live:
        box.operator("oxyshape.live", text="Stop live sync", icon='PAUSE')
        box.label(text="Waiting for OxyShape" if _live.waiting else "Live sync on")
    if _live_notice:
        for line in textwrap.wrap(_live_notice, width=32):
            box.label(text=line)
    if not state.link:
        button(box, 'MESH', "Link active mesh")
        button(box, 'STACK', "Link stack only")
        return
    box.label(text=f"Link {state.link[:8]}")
    if state.uses_mesh:
        box.label(text=state.source.name if state.source else "Missing source", icon='MESH_DATA')
    if state.result:
        box.label(text=state.result.name, icon='OBJECT_DATA')
    if not _live:
        box.operator("oxyshape.live", text="Start live sync", icon='PLAY')
        button(box, 'SEND', "Send changes")
        button(box, 'UPDATE', "Update result")
    if state.controls:
        box.label(text="Stack · OxyShape axes")
        box.template_list("UI_UL_list", "oxyshape", state, "controls", state, "active", rows=4)
        item = state.controls[state.active]
        if item.is_property_set("operation"):
            box.prop(item, "operation", text="")
        for key in item.keys():
            if key in ("name", "operation"):
                continue
            label = key.replace("_", " ").title()
            if key in ("center", "size", "pivot", "degrees", "local_scale"):
                column = box.column(align=True)
                for index, axis in enumerate("XYZ"):
                    column.prop(item, f'["{key}"]', index=index, text=f"{label} {axis}")
            else:
                box.prop(item, f'["{key}"]', text=label)
        if not _live:
            button(box, 'RESET', "Discard stack edits")
    if state.result:
        button(box, 'KEEP', "Keep result as copy")
    button(box, 'UNLINK', "Unlink")


class OXYSHAPE_PT_bridge(bpy.types.Panel):
    bl_label = "OxyShape Bridge"
    bl_idname = "OXYSHAPE_PT_bridge"
    bl_space_type = 'VIEW_3D'
    bl_region_type = 'UI'
    bl_category = "OxyShape"

    def draw(self, context):
        layout = self.layout
        layout.label(text="Shared local folder")
        layout.prop(context.window_manager, "oxyshape_folder", text="")
        tandem_panel(layout, context.scene.oxyshape_tandem)
        layout.label(text="Independent copies")
        layout.operator("oxyshape.send", icon='EXPORT')
        layout.operator("oxyshape.receive", icon='IMPORT')
        if context.mode != 'OBJECT':
            layout.label(text="Switch to Object Mode")
        else:
            layout.label(text="Send active mesh only")
            layout.label(text="Receive as a new object")


CLASSES = (OXYSHAPE_OT_send, OXYSHAPE_OT_receive, OXYSHAPE_PG_operand, OXYSHAPE_PG_link,
           OXYSHAPE_OT_tandem, OXYSHAPE_OT_live, OXYSHAPE_PT_bridge)


def register():
    bpy.types.WindowManager.oxyshape_folder = bpy.props.StringProperty(
        name="Bridge folder", subtype='DIR_PATH', options={'SKIP_SAVE'}
    )
    for cls in CLASSES:
        bpy.utils.register_class(cls)
    bpy.types.Scene.oxyshape_tandem = bpy.props.PointerProperty(type=OXYSHAPE_PG_link)
    bpy.app.handlers.undo_pre.append(pause_history)
    bpy.app.handlers.redo_pre.append(pause_history)
    bpy.app.handlers.load_pre.append(reset_session)


def unregister():
    stop_live()
    if bpy.app.timers.is_registered(live_timer):
        bpy.app.timers.unregister(live_timer)
    bpy.app.handlers.undo_pre.remove(pause_history)
    bpy.app.handlers.redo_pre.remove(pause_history)
    bpy.app.handlers.load_pre.remove(reset_session)
    del bpy.types.Scene.oxyshape_tandem
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
    del bpy.types.WindowManager.oxyshape_folder
