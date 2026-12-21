# RFC 0010 · Exchange editable stacks through OxyBrush projects

**Status** · Implemented

## Workflow

Use **File → Export editable OxyBrush project…** to create a new
single-piece `.oxb`. In OxyBrush, open the file, select the piece and
choose **Tools → SDF modeling…**. Choose **Update model** after editing
and save the project. Use **File → Import OxyBrush recipe…** to bring
the saved stack back into a new OxyShape document.

| Export from OxyShape | Import after editing in OxyBrush |
| --- | --- |
| ![File menu above the starter box with a cylinder cut](../images/brush-export.png) | ![The cylinder returns as a separate additive shape](../images/brush-return.png) |

A single piece cannot represent an entire OxyBrush scene. Each export
therefore needs a fresh path. OxyShape snapshots the open document and
runs the bake on its existing worker. The name of the piece is display
data. Only the file picker supplies a destination. Write the encoded scene
to a temporary file beside the destination, sync it, then publish it with
`persist_noclobber`. A competing save cannot replace an existing scene.
Export leaves the active project path, selection, history and dirty state
alone.

The [mesh bridge](0001-companion-editor.md#projects-and-handoff) still
sends geometry for sculpting. There is no live synchronization. The user
chooses the file and piece on return. If the surface has diverged, the
importer offers the last saved recipe with a warning. Sculpt edits, source
meshes and volume strokes stay in OxyBrush.

## Shared representation

Use the pinned engine's `oxy_doc::format` and `SdfModel`. Keep all rows
in stack order, including disabled operands. Convert older OxyShape mirror
flags to hard, zero-width mirror operands on the export copy. This can
require SDFM v25 on the receiving side and project v14 on reimport.
The shared writer chooses the earliest compatible SDFM version.

Bake the exact stack carried by the model. Bind the surface digest to
that mesh and store the group spans, resolution and adaptive detail flag.
A matching digest lets OxyBrush update the existing clean piece. A moved
vertex can make a saved model stale even when triangle counts agree.

Two format limits need explicit handling before choosing a path.

- SDFM stores the editable preview resolution (32–128). Mesh bakes can
  reach 512. Ask the user to lower the setting before exporting an
  editable project. Keep the full range for GLB and the mesh bridge.
- SDFM v25 lacks `OperandStyles`. Dropping a color-only flag could turn
  a paint mask into a solid or a cut. Reject all operand colors and
  color-only settings, including disabled ones. A future shared format
  needs per-primitive and per-group sRGB swatches and paint-only flags
  preserved through OxyBrush draft edits, preview and rebaking.

## Verification

The [interchange tests](../../crates/oxyshape-core/tests/interchange.rs)
open exported scenes through the shared loader. They update a transformed
group member, rebake, save the edited model among other pieces, import
it into OxyShape and reopen the native project. They also exercise legacy
mirrors, radial symmetry, adaptive detail, a stale mesh, unsupported
settings, empty surfaces and existing destinations.

To try the [desktop workflow](../../README.md#edit-a-stack-in-both-apps),
export the starter model and change the cylinder from Subtract to Add in
OxyBrush. On return, the cylinder should protrude from the box and remain
a separate editable row.

## References

The shared [document codec](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/21b072595f0660dab462f50a11f08512b4628fcc/crates/oxy-doc/src/format.rs),
[model](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/21b072595f0660dab462f50a11f08512b4628fcc/crates/oxy-doc/src/sdf.rs)
and [draft workflow](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/21b072595f0660dab462f50a11f08512b4628fcc/crates/oxy-app/src/sdf_ui.rs)
are from OxyBrush Beta (MIT or Apache-2.0). File publication uses
[tempfile](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist_noclobber)
(MIT or Apache-2.0). The starter model is original to OxyShape.
