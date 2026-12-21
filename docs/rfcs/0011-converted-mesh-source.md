# RFC 0011 · Converted mesh sources

**Status** · Implemented

## Editable base

Extend [editable exchange](0010-editable-brush-project.md) to OxyBrush
pieces with an SDF model containing a mesh source. Keep the source in
world coordinates beneath the stack, even when the stack has no rows.
The base cannot be reordered, grouped or deleted. Users can add, move,
disable and remove shapes without changing the underlying mesh. Keep
the source in the framing bounds and place the first new primitive at
the top center of those bounds.

Use the saved source positions and triangle indices. Importing the
piece's displayed mesh as the base would apply the stack twice and
incorporate later sculpt edits. Keep the existing divergence warning.
Preserve [volume strokes](0012-volume-strokes.md) on top of the stack
when present. These projects use v16.

| Imported base with no rows | Subtract a sphere from the same base |
| --- | --- |
| ![Converted block and empty shape list](../images/converted-base.png) | ![Spherical recess in the top of the block](../images/converted-cut.png) |

## Persistence

Project v15 embeds `project.source` as arrays of positions and indexed
triangles. Use compact JSON with a 32 MiB file limit for these projects.
Rebuild bounds through `MeshSource::new` on load. The engine validates
coordinates, indices and the 250,000-element limit on each array.
Projects without a source or strokes retain their existing version selection,
pretty printing and 128 KiB limit. Snapshots share immutable geometry
so a drag or undo entry does not copy the mesh.

## Preview and export

Use the pinned [shared contourer](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/e5a64e244c799794f96d99d10e04889bff87d1e1/crates/oxy-vdb/src/model/appearance.rs)
for the sampled preview, GLB, geometry handoff and editable export.
Apply styles, groups and operand symmetry to the same base. Keep
analytic stacks on the existing ray marcher. Limit the sampled preview
to 128 cells along the longest axis, matching OxyBrush's editable
ceiling. GLB and geometry handoff use the requested bake resolution.

Keep one preview job in flight. Show the last contour while an edit
is pending. [RFC 0015](0015-sampled-preview.md) allows intermediate
surfaces during a drag and discards superseded results after it. Camera motion
reuses the uploaded mesh. Switching documents clears the previous
surface. Empty contours and sampling failures clear the viewport mesh
and display a message. Editable export saves the original source with
the generated surface, so OxyBrush can update it again.

## Verification

Follow the [desktop walkthrough](../../README.md#edit-a-converted-mesh).
Check that the original OxyBrush file is unchanged. Reopen the native
file and compare the base, cutter position and color. Verify the bore
in the GLB and the editable return. Run the [source tests](../../crates/oxyshape-core/tests/converted.rs)
and the [offscreen comparison](../MODELING_CHECKS.md#converted-mesh-source).
