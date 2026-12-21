# RFC 0012 · Volume strokes in editable projects

**Status** · Implemented

## Replay after the stack

Extend [editable exchange](0010-editable-brush-project.md) to saved
OxyBrush SDF models with volume strokes. Keep the optional converted
mesh, the editable stack and the stroke history separate. Importing the
displayed mesh would apply edits twice. Keep the divergence warning for
later sculpt and vertex paint changes.

Show **Volume strokes** below the shapes. Users can inspect the order
and edit the preceding shapes. Replay strokes in their original world
coordinates after the whole stack. Preserve mask, erase and clear
operations in place because they change the effect of subsequent strokes.
Stroke editing stays in OxyBrush.

![A carved opening and raised strip beside a subtractive sphere, with the four strokes listed in order](../images/volume-strokes.png)

A piece may consist entirely of additive strokes. Include additive and
grab bounds when framing, even with zero editable rows. When adding the
first shape, start at the top center of the bounds. Strokes consume no
shape slots.

## Storage and rendering

Use the pinned engine's `oxy_doc::sdf::SdfModel.brush_strokes`.
Keep each `oxy_mesh::sdf::BrushStroke` with its operation, chisel profile
where applicable, radius, amount, points and normals. Validate individual
strokes and reject histories exceeding 64 strokes, 256 points per stroke
or 4,096 points total. Share immutable paths between undo snapshots and
the preview worker.

Write `project.brush_strokes` in compact project v16 files with the
same 32 MiB limit as [converted sources](0011-converted-mesh-source.md).
Require a nonempty history for v16. Projects without strokes retain
their existing versions and size limits.

Use `oxy_vdb::model::bake_stack_with_styles` for the background preview,
GLB, mesh handoff and editable export. Sample the preview at up to 128
cells along the longest axis. A finer mesh bake may show more detail.
Editable export keeps the strokes alongside the generated surface.
Direct rendering of editable volume tiles remains future work.

## Verification

Follow [Keep volume strokes](../../README.md#keep-volume-strokes).
Toggle a Boolean, undo, redo and reopen the saved project. Export an
editable copy, change the Boolean back in OxyBrush, update the model
and save. Reimport and compare the complete history with the original.
Run the [stroke tests](../../crates/oxyshape-core/tests/strokes.rs)
and the [offscreen comparisons](../MODELING_CHECKS.md#converted-mesh-source).
