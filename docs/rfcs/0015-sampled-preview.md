# RFC 0015 · Sampled preview during editing

**Status** · Implemented in OxyShape.

## Interaction

Converted meshes and volume strokes need a sampled contour. Reducing
the viewport pixel count alone leaves the cost of rebuilding that
contour unchanged. Use the existing [motion settings](0003-viewport-resolution.md)
to control the sampling grid as well.

During modeling drags, **Half resolution** and **Adaptive** request half
the settled resolution, rounded down, with a floor of 32. **Full detail**
always uses the settled resolution. Request the settled contour after
140 ms without edits, even if the camera keeps moving. The settled grid
uses the bake resolution capped at 128. A draft can miss narrow cuts.
Camera changes alone reuse the uploaded mesh. Analytic stacks still use
the ray marcher.

## Work and invalidation

One background worker processes one snapshot at a time. Once a result
arrives, compare the rows, source, strokes, adaptive detail and effective
resolution against the current document. Skip intervening inputs and
avoid scheduling work for an already displayed contour.

Keep the last surface while waiting. A successful intermediate mesh
can show progress during the same continuous drag at the same resolution.
After release, accept a late draft only if it still matches the current
recipe, and request the settled contour. Discard obsolete errors and
empty results. Switching documents clears the surface, closes the worker
and discards its outstanding reply.

The worker uses the existing `oxy_vdb::model::StrokePreviewCache` and
`mesh_with_styles` at the [current engine revision](https://github.com/crisprintsstuff/OxyBrush-Beta/tree/e5a64e244c799794f96d99d10e04889bff87d1e1).
Keep separate draft and settled fields so that a color drag can reuse
both. This retains extra memory for the lifetime of the sampled document.
Changing geometry can still require a complete field rebuild. Direct
rendering of volume tiles remains future work.

Only a private preview snapshot uses the reduced resolution. Project
settings, undo history, native documents, editable OxyBrush exchange and
mesh exports keep their existing semantics and formats.

## Verification

Compare cached geometry and colors with fresh samples, then compare
settled silhouettes with reimported GLBs. Check rapid edits, release,
undo, document switches and camera motion. See the
[timing procedure](../MODELING_CHECKS.md#sampled-preview-edits).
