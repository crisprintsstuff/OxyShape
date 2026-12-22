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

"""User-initiated mesh copies via a dedicated local folder. No background sync."""

import math
import os
from pathlib import Path
from struct import Struct
import tempfile

import bpy

bl_info = {
    "name": "OxyShape Bridge",
    "author": "OxyShape Contributors",
    "version": (1, 0, 0),
    "blender": (4, 2, 0),
    "location": "3D Viewport > Sidebar > OxyShape",
    "description": "Exchange mesh copies with OxyShape through a local folder",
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


def encode(context):
    obj = context.active_object.evaluated_get(context.evaluated_depsgraph_get())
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


def publish(directory, data):
    path = directory / "from-blender.oxybridge"
    tmp = tempfile.NamedTemporaryFile(dir=directory, delete=False)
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
                if old.read(8) != OUTPUT:
                    raise ValueError("The output is not a Blender bridge file")
        os.replace(scratch, path)
    finally:
        scratch.unlink(missing_ok=True)


def read_mesh(directory):
    path = directory / "from-oxyshape.oxybridge"
    if path.is_symlink() or not path.is_file():
        raise ValueError("Send a mesh from OxyShape to this folder first")
    with path.open("rb") as file:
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


def receive(context):
    vertices, faces, colors = read_mesh(folder(context))
    mesh = bpy.data.meshes.new("OxyShape")
    obj = None
    try:
        mesh.from_pydata(vertices, [], faces)
        if mesh.validate():
            raise ValueError("Invalid OxyShape mesh")
        if colors:
            attr = mesh.color_attributes.new(name="OxyShape", type='FLOAT_COLOR', domain='POINT')
            attr.data.foreach_set("color", colors)
        mesh.update()
        obj = bpy.data.objects.new("OxyShape", mesh)
        context.scene.collection.objects.link(obj)
        for old in context.selected_objects:
            old.select_set(False)
        obj.select_set(True)
        context.view_layer.objects.active = obj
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
            publish(folder(context), encode(context))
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
            receive(context)
        except (OSError, ValueError, RuntimeError, OverflowError) as error:
            self.report({'ERROR'}, str(error))
            return {'CANCELLED'}
        return {'FINISHED'}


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
        layout.operator("oxyshape.send", icon='EXPORT')
        layout.operator("oxyshape.receive", icon='IMPORT')
        if context.mode != 'OBJECT':
            layout.label(text="Switch to Object Mode")
        else:
            layout.label(text="Send active mesh only")
            layout.label(text="Receive as a new object")


CLASSES = (OXYSHAPE_OT_send, OXYSHAPE_OT_receive, OXYSHAPE_PT_bridge)


def register():
    bpy.types.WindowManager.oxyshape_folder = bpy.props.StringProperty(
        name="Bridge folder", subtype='DIR_PATH', options={'SKIP_SAVE'}
    )
    for cls in CLASSES:
        bpy.utils.register_class(cls)


def unregister():
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
    del bpy.types.WindowManager.oxyshape_folder
