# RFC 0020 · Tandem modeling in Blender and OxyShape

**Status** · Implemented

## Workflow

Extend the [optional add-on](0019-blender-bridge.md) with a linked result.
Keep the independent copy commands and v1 transport available. Users
choose when to exchange edits in either direction. [Walkthrough](../../README.md#tandem-modeling)

The Blender scene holds one link, with an optional evaluated source object,
a generated result object and controls for the most recently received stack.
The OxyShape project owns the complete editable recipe. Its window remembers
the current link until disconnect, folder change or document replacement.
Keep paths outside both documents. Choose one private directory per pair.

- **Link active mesh** sends the evaluated source in world coordinates.
  Keep using that object when selection changes. Replace only the mesh base
  on subsequent source updates. A cut therefore runs on the original source
  each time. **Link stack only** keeps any OxyShape base untouched.
- **Pull changes** applies a validated candidate to the open OxyShape
  document. Keep its path, references, strokes and bake settings. Make
  the change undoable as one edit. Account for distinct source allocations
  in the existing history memory budget. Reset the preview when switching
  between analytic and sampled rendering.
- **Publish result** bakes a snapshot on the existing worker. **Update
  result** creates a separate Blender object on first use. Subsequent
  updates swap its mesh data while keeping the object, materials and
  modifier stack. The result uses Blender world coordinates with its
  initial origin at zero. Any object transforms or modifiers on this
  result are additional Blender-side effects.
- **Send changes** includes the edited parameters and, for mesh links,
  the evaluated source. Only the OxyShape engine evaluates the recipe.
  New shapes, reordering, spline control points, arrays, colors and symmetry
  are authored in OxyShape. Keep these settings in the transferred rows.
  Blender exposes transforms, dimensions, enable switches, blends, common
  Boolean choices and applicable operation amounts. Use the numeric axes
  and angle units of the OxyShape inspector, including parent-local values
  for members. There is no inverse conversion of an arbitrary mesh to SDF rows.

## Transfer and conflicts

Two files per pair. Use the atomic publishing and regular file checks from
v1. Prefix each packet with an eight-byte marker and a little-endian u32
JSON byte count. Limit UTF-8 JSON to 512 KiB. Keep the v1 mesh header,
limits, axis conversion and color behavior for the remaining payload.

| Slot | Marker in byte string notation | JSON | Remaining data |
| --- | --- | --- | --- |
| `tandem-source.oxybridge` | `BL2OXY\x02\x00` | ticket, optional edits | v1 Blender mesh, omitted for stack-only links |
| `tandem-result.oxybridge` | `OXY2BL\x02\x00` | ticket, rows | v1 OxyShape mesh |

The ticket carries a link ID and a fresh revision for each Blender send,
both UUIDs encoded as 32 hex digits. They correlate replies within a
trusted folder. Check the link and source mode on pull. Check the request
again after a bake and check the reply against the Blender scene before
updating. Disconnect to accept another link.

Use the same serialized rows as the native project. If Blender changed
parameters, include both the original and the edited rows. Compare the
entire original stack before applying. Accept an already applied update
and skip replay of a previously pulled revision. If both sides changed,
stop the pull. **Discard stack edits** sends a new request without the
Blender-side row changes. Save a separate copy first to keep both versions.
A pull does not overwrite the saved project. Save the recipe in OxyShape
and the link and object references in Blender.

Block updates with unsent controls or a changed generated mesh. Check
positions, loop indices, shading flags, material indices, color data and
attribute names. Protect UVs, vertex groups, custom normals and shape keys.
This check cannot identify every kind of Blender metadata. Use **Keep result
as copy** before editing generated mesh data. The next update creates a
fresh result. Undo affects local edits in each app. A previously sent
packet stays in the directory until the next send.

## Verification and references

Run the locked checks plus the [Blender integration tests](../../crates/oxyshape-core/tests/blender.rs)
with Blender 4.2 or later available on PATH.

```sh
cargo test --locked -p oxyshape-core --test blender -- --ignored --nocapture --test-threads=1
```

Check a reflected, scaled source, group and member edits, reopening both
documents, repeated updates, object identity, stale replies, concurrent
edits, preservation of modified results and switching to a stack-only
link. On a display, disable an existing cutter in Blender, send and pull,
then publish and update. Inspect the closed hole in both apps and undo.

The add-on remains original MIT-licensed code. Blender is an optional
external program. Public Blender Python API references include
[PropertyGroup](https://docs.blender.org/api/current/bpy.types.PropertyGroup.html),
[properties](https://docs.blender.org/api/current/bpy.props.html),
[UIList](https://docs.blender.org/api/current/bpy.types.UIList.html)
and the [v1 sources](0019-blender-bridge.md#verification-and-sources).
No new dependencies or shared SDF changes.
