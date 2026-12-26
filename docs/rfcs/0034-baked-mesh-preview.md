# RFC 0034 · Baked mesh preview

**Status** · Implemented in the desktop viewport.

## Inspect an export

Keep the current camera and show the full project's colored surface at
the chosen bake resolution and adaptive detail. Use the same validated
mesh builder as GLB export for both analytic stacks and converted sources
with strokes. Leave the live viewport visible during the background bake.
Share the export worker slot so two full bakes cannot start together.

Use the renderer's polygon edges for the optional wireframe. Omit internal
diagonals where the mesh retains face information. Disable the overlay
above the renderer's 10 million triangle limit. Report mesh vertex count,
triangulated face count and world bounding box size in model units before
any downstream conversion or welding.

## Interaction and lifetime

Use the sidebar or View menu to compare the result with the live field.
Keep camera controls and grid snapping for the ruler. Trace ruler surface
hits against the baked mesh. Suspend operand picking and transform handles
while inspecting. Finish pivot editing and leave isolation before starting
a full bake.

Cache one result, including its wireframe choice, until the recipe or bake
settings change. Discard obsolete replies even when a document is replaced
while the worker is running. Escape returns to live modeling. If a job is
pending, let it finish in the background and ignore its result. The user
can continue editing.

Inspection writes no file and adds no history step or project setting.
An explicit export still bakes the authoritative recipe. Keep the mesh
in a separate renderer slot so the live sampled pages survive comparison.

## Sources and checks

Use the existing [mesh builder](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4883c4e3e8862ed885dcb9dcdd6acd9ae3e01cb7/crates/oxy-vdb/src/model/appearance.rs)
and [renderer](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4883c4e3e8862ed885dcb9dcdd6acd9ae3e01cb7/crates/oxy-render/src/lib.rs)
under MIT or Apache-2.0. The [README screenshot](../images/baked-mesh.png)
uses an original rounded box with a colored cylindrical emboss.
See the [inspection checks](../MODELING_CHECKS.md#baked-mesh-preview).
