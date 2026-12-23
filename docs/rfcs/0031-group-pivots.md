# RFC 0031 · Editable group pivots

**Status** · Implemented in the desktop editor.

## Placement

Select one unlocked group and choose [Edit pivot](../../README.md#edit-a-group-pivot).
Keep the target, move arrows and plane handles. Use the existing
[world and local snapping rules](0029-grid-snap.md). Hide the rotation
and scale handles until the user finishes. Ordinary Position still
translates the entire group in its parent's frame.

Accept world coordinates, the world origin, or the center of the
[selection bounds](0030-measurements.md). Include enabled source
members such as cutters and color masks before composition, arrays and
symmetry. Disable centering if there are no measurable members.

Pick surface uses the same visible surface query as the ruler. Respect
isolation, ignore construction outlines and wait for sampled scenes to
settle. Only a successful click places the pivot. Camera drags remain
available. Escape cancels a drag or pending pick, then leaves pivot mode.
Keep the mode out of the document. End it on selection changes, locking,
opening another project or starting a measurement. Preserve the existing
shared gizmo for multiple rows. Shell carriers have no editable pivot.

## Preserve the transform

A member point maps into the parent frame as
`center + rotation * ((point - pivot) * scale)`. Convert the target
from world space into the parent frame. Move the center to that target
and add the inverse-rotated center displacement divided by the group's
scale to the source pivot. The two translations cancel for every point.
Future rotations and uniform scales keep the new pivot fixed.

Apply the change atomically after validating the recipe. Leave every
child, including disabled rows, in its existing frame. Evaluate each
drag from the initial snapshot and record one history step per drag.
The existing group fields persist in native projects and SDFM. Neither
format nor the shared engine needs a change.

## Checks and sources

Exercise a scaled subgroup beneath rotated ancestors, a snapped arrow,
a local plane, undo and redo, and rejected out-of-range edits. Save and
reopen nested array cutters, round-trip the editable OxyBrush recipe,
and compare the preview and GLB silhouettes from two directions.

Original controls, fixtures and Linux screenshot. Reuse OxyShape's
gizmo, bounds and picker, [egui 0.37](https://docs.rs/egui/0.37.0/egui/)
and the pinned [oxy-mesh group transform](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/hierarchy.rs)
under MIT or Apache-2.0.
