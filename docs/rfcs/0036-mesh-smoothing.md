# RFC 0036 · Mesh smoothing

**Status** · Implemented for mesh preview, bake and editable exchange.

## Control and tradeoffs

Keep a single smoothing pass count on the project, independent of
resolution and adaptive detail. Zero keeps the original surface. One
to four passes relax vertices on the assembled contour before sampling
colors. The shared engine protects creases and boundaries, limits vertex
movement and rejects a pass that would collapse or fold a face.
Smoothing cannot recover detail lost at low resolution.

The analytic field, picking and Boolean stack stay unchanged. Include
the setting in history and in comparisons for pending and cached meshes.
Changing it exits baked preview. Sampled sources and volume strokes use
the same options for full meshes and incremental preview pages.

## Handoff

Use the shared bake options for GLB, mesh inspection, direct transfer,
editable OXB and the Blender bridge. Preserve the original geometry on
an unedited Blender return with smoothing off. An explicit smoothing
request goes through the contour builder even for a bare source.

Omit zero passes from native files and default missing values to zero.
Require native v23 for nonzero passes. Reject values outside the engine
range and inconsistent version declarations. Read and write
`SdfModel.bake_options` with the matching colored mesh. The shared
encoder selects SDFM v31 for nonzero passes. Both formats fall back to
the recipe's prior version requirements when smoothing is disabled.

## Sources and checks

Use the [OxyBrush smoother](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/ddeba636d2a7de217faa99587210f3b2220cc711/crates/oxy-vdb/src/model/smoothing.rs)
and shared crates under MIT or Apache-2.0. The unmodified
[two-pass plate](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/ddeba636d2a7de217faa99587210f3b2220cc711/crates/oxy-app/tests/data/smoothing-v31.oxb)
is included under the [OxyBrush MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
See the [modeling checks](../MODELING_CHECKS.md#mesh-smoothing).
