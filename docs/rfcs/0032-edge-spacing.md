# RFC 0032 · Edge spacing

**Status** · Implemented in the desktop editor.

## Selection and units

Extend [Align & distribute](../../README.md#align-and-distribute) with
two spacing commands. Keep **Distribute** for equal center intervals.

Use [source bounds](0028-align-distribute.md) on the chosen world axis.
Sort by projected center with stack order for ties. The first object
has the lowest center, even if the user picked it last or edited its
pivot. Keep the stack order, active row and selection intact.

The gap is the next minimum minus the preceding maximum on that axis.
It measures the projected source bounds. For curved parts, diagonal
layouts or Boolean cuts, use the [ruler](0030-measurements.md) to
measure between specific surface points.

## Placement

- **Equal gaps** requires three or more rows. Keep both end objects
  fixed. Sum the existing gaps, counting overlaps as negative, and
  divide by the number of intervals. Reject a negative total beyond
  floating-point tolerance. When the parts fit exactly, place them
  edge to edge.
- **Gap** requires at least two rows. Enter a finite, nonnegative
  distance in model units. Keep the first object fixed and place
  each following minimum at the previous maximum plus that distance.
  Zero packs the parts together. Intersecting parts and coincident
  centers can be separated this way.

Measure the original selection once. Accumulate target edges in double
precision, convert each world offset to the row's parent frame and
translate the source. A group keeps its pivot and member coordinates.
Reject the entire command if a row is protected, disabled, lacks
geometry or the result exceeds the model limits. A successful placement
uses one undo step. Editing the gap field alone leaves the document
unchanged. Only the resulting transforms enter project and SDFM files.

## Checks and sources

Verify unequal widths on all three axes, ties, overlaps, nested
transforms, offset pivots, cutters, zero and fractional gaps, invalid
input and 64 selected sources. Exercise undo, redo, save and reopen.
Exchange a nested assembly through editable OxyBrush recipes and
compare the baked GLB before and after the round trip.

Original OxyShape controls, test models and Linux screenshot. Reuse
the existing alignment implementation, [egui 0.37](https://docs.rs/egui/0.37.0/egui/)
and [oxy-mesh group transforms](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/hierarchy.rs)
under MIT or Apache-2.0. No shared dependency or file version changes.
