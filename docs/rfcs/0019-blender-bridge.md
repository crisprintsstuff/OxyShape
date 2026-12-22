# RFC 0019 · Optional Blender bridge

**Status** · Implemented

## Keep both originals

Exchange explicit mesh snapshots in either direction. Keep Blender optional
by embedding a standalone Python add-on as data. OxyShape can save a new
copy of the script. Only Blender installs and runs it, at the user's request.
[Setup and walkthrough](../../README.md#blender-bridge)

- OxyShape sends the same styled contour as a GLB bake on the existing bake
  worker. A mesh base with no rows or strokes can return its original
  positions and triangles directly. Reference images stay in OxyShape.
- Blender receives a new mesh object with identity transform and a world
  origin. Link it to the scene root, select it and make it active. Import
  baked RGB as a linear float point attribute. Undo removes the new object.
- Blender sends one active evaluated mesh in Object Mode. Apply the world
  matrix, reverse triangle winding for a reflection and map Blender
  `(x, y, z)` to OxyShape `(x, z, -y)`. One Blender unit is one model unit.
  The inverse mapping is `(x, -z, y)`. Scene display units have no effect.
- Receive starts another copy of the running OxyShape executable with
  `--from-blender <folder>`. The original window keeps the full recipe,
  unsaved edits, path and undo history. The new unsaved project starts
  with a fixed [mesh base](0011-converted-mesh-source.md) and empty stack.
  Save uses the existing v15 or later project format. Future SDF edits and
  their undo history belong to that project.

An arbitrary Blender edit cannot recover the source SDF construction.
Keep both originals as the editable versions. Topology can change on bake.
UVs, materials, rigs, pivots, modifier settings and Blender vertex colors
stay with the Blender source. For editable SDF exchange with OxyBrush,
continue using [editable projects](0010-editable-brush-project.md).

## Local transport v1

Choose a trusted private directory in each application. There is one
replaceable file per sender. Users can clear the files after importing.
For concurrent pairs, choose separate directories. A receive always reads
the latest complete file, even after reopening the apps. The folder is
session state and never comes from a project. No listener, polling, auto-run
script, or path supplied by the mesh is involved.

| File | First six bytes | Color count |
| --- | --- | --- |
| `from-oxyshape.oxybridge` | `OXY2BL` | 0 or vertex count |
| `from-blender.oxybridge` | `BL2OXY` | 0 |

After the direction marker, write version byte 1, reserved byte 0 and
three little-endian u32 counts for vertices, triangles and colors. Follow
the 20-byte header with tightly packed little-endian triples in this order.

1. World positions in OxyShape axes, f32 XYZ.
2. Zero-based triangles, u32 indices.
3. Optional linear RGB, f32 per channel.

Limit vertices and triangles to 4–250,000 each, matching the shared
`MeshSource` limit. Bound reads and require exact lengths, finite components,
coordinates within ±10,000 and valid indices. Reject symlinks in either
slot. Write a temporary file in the same directory before publishing by
rename. Refuse to replace files without the sender's marker and version.
A dedicated private directory is required because another writer can
change entries in a shared directory.

Check opposite directed edge pairs on the way to OxyShape and reject
zero-area triangles. These checks catch open boundaries and inconsistent
winding. They cannot guarantee a solid free of self-intersections or
overlapping components. For a large bake, lower **Mesh bake → Resolution**
before sending. For a large Blender object reduce evaluated detail.

## Verification and sources

Run the locked workspace tests and, with Blender 4.2 or later on PATH,
the following integration test.

```sh
cargo test --locked -p oxyshape-core --test blender -- --ignored --nocapture
```

The [test](../../crates/oxyshape-core/tests/blender.rs) installs the
[add-on](../../integrations/blender/oxyshape_bridge.py) in isolated Blender
user directories. Exercise a beveled cube with a rotated, reflected and
nonuniform transform, a painted through-cut, native save and reopen,
sampled preview, bake and the starter stack. Check both originals and
reject an open plane and a truncated return. Also exercise the menu on a
desktop, save the add-on, verify the second window, and save and reopen
the edited base.

Original code and fixtures. The standalone add-on carries its MIT notice.
Blender is installed separately. References are the public Blender
[dependency graph](https://docs.blender.org/api/current/bpy.types.Depsgraph.html),
[mesh](https://docs.blender.org/api/current/bpy.types.Mesh.html) and
[operator](https://docs.blender.org/api/current/bpy.types.Operator.html)
APIs, the [add-on manual](https://docs.blender.org/manual/en/latest/editors/preferences/addons.html)
and the OxyBrush [local bridge design](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c97602118577b4af7995a0501775463740edeade/docs/rfcs/0010-blender-bridge.md).
The transport is specific to OxyShape. No third-party add-on code, new
dependency or shared engine change is required.
