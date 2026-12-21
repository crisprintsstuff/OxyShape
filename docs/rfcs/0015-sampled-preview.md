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

## Incremental surface updates

Use [the shared engine's styled pages](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c97602118577b4af7995a0501775463740edeade/crates/oxy-vdb/src/model/styled_pages.rs)
from `StrokePreviewCache::pages_with_styles`. Each page is a drawable
part of the finished contour. Apply the same legacy mirror conversion,
styles, source, ordered strokes and adaptive setting as the full mesh
path. Geometry edits can still rebuild the entire field on the CPU.

Keep one worker cache and one map of GPU buffers per quality tier.
Draw only the selected tier. A reset clears its map. Each replacement
gets a fresh renderer ID because two independently created meshes can
have equal version counters and different indices. Remove deleted
origins, retain omitted ones and release buffers absent from both maps.
Shade all pages as parts of one active surface. A successful empty
result clears the visible surface.

Updates depend on the previous reply for that tier. After discarding a
reply or receiving an error, restart the affected cache on its next job
to get a full reset. Switching documents releases both sets of buffers.
Retaining two sets costs additional memory while the document is open.

Only a private preview snapshot uses the reduced resolution. Project
settings, undo history, native documents, editable OxyBrush exchange and
mesh exports keep their existing semantics and formats.

## Verification

Compare cached geometry and colors with fresh samples, then compare
settled silhouettes with reimported GLBs. Check rapid edits, release,
undo, document switches and camera motion. See the
[timing procedure](../MODELING_CHECKS.md#sampled-preview-edits).
