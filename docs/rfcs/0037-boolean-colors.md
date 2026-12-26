# RFC 0037 · Boolean colors

**Status** · Implemented for live preview, mesh export and editable exchange.

## Why keep two modes?

Legacy chamfers use equal contributions from the joining operands across
the bevel. Switching the whole project to Continuous eases the weights
across the width of each smooth and chamfer join. This can change the
appearance of existing work. Keep older recipes on Legacy and match new
OxyBrush drafts by using Continuous for new desktop documents.

Keep one undoable choice above Mesh bake. The mode applies to the full
stack, including nested members, arrays and mirrored copies. It leaves
the field, hard boundaries, explicit group colors, mask falloff and
smoothing controls intact. Narrow transitions can still need more
vertices in the exported mesh.

## Preview and files

Compile the original style indices and color mode together. Pass that
appearance to the shared renderer, contour builders and sampled caches.
Refresh the ray-marched scene on a mode edit, discard stale inspection
results and let the sampled worker publish updated colored pages.

Store `color_blend_mode` as `continuous` in native v24. Omit it for
Legacy and treat missing values as Legacy. Reject unknown modes and
inconsistent versions. Store the same mode on the editable OxyBrush
model with its matching colored mesh. The engine selects SDFM v32 for
Continuous. Switching back to Legacy restores the minimum versions
required by other settings, including smoothing when enabled.

## Sources

The [shared appearance API](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/6c8379bf7f9af4ca5ca6545375bf9adfcb6ee2c8/crates/oxy-mesh/src/sdf/appearance.rs)
and renderer are available under MIT or Apache-2.0. The unmodified
[OxyBrush color fixtures](https://github.com/crisprintsstuff/OxyBrush-Beta/tree/6c8379bf7f9af4ca5ca6545375bf9adfcb6ee2c8/crates/oxy-app/tests/data)
and the models in the README screenshots use the
[OxyBrush MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
See the [modeling checks](../MODELING_CHECKS.md#boolean-colors).
