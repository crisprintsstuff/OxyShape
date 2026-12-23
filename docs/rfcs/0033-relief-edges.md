# RFC 0033 · Independent relief edges

**Status** · Implemented for shapes, members and groups.

## Editing

Keep the existing width and profile at the junction with the original
surface. Label it **Base** for Emboss and **Rim** for Engrave. Offer a
second width and profile at the **Top edge** of a raised pad or the
**Floor edge** of a recess. Enabling it starts with Smooth at a quarter
of the height or depth. Turning it off removes the setting. Entering
zero retains the profile and produces a sharp edge.

Switching between Emboss and Engrave preserves the two edges and the
displacement. Choosing another geometry operation clears the second
edge. Color only temporarily masks the operation. Use normal inspector
undo and redo for each edit.

## Geometry and selection

The shared engine intersects the blended footprint with the offset
surface. For Engrave it uses the inverted field. Limit the second width
to the height or depth during evaluation and display the effective width
when the stored value exceeds it. At zero displacement the surface stays
unchanged.

Viewport picking and surface measurements use the same limited join.
A displaced surface belongs to the stamp. Keep the preceding owner where
the stamp leaves the field unchanged.

When grouping, transfer both edges and the operation from the first row to
the header. Parent scale affects both widths and the relief distance.
Moving a subgroup out of its parent applies that scale once, including
to a stored width above the current limit.

## Storage and exchange

An optional `relief_edge` on the primitive or group stores `width` and
`profile`. Its presence requires native v22 and SDFM v30, including
disabled rows and explicit zero. Absence keeps the previous minimum
versions. Older recipes use sharp tops and floors. Older OxyShape
releases reject v22, so save a separate copy before using these settings.

The shared [SDF API](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4883c4e3e8862ed885dcb9dcdd6acd9ae3e01cb7/crates/oxy-mesh/src/sdf.rs)
and companion crates are available under MIT or Apache-2.0. The
[editable test plate](../../crates/oxyshape-core/tests/data/relief-edges-v30.oxb)
and its appearance in the README come from the
[OxyBrush fixture](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4883c4e3e8862ed885dcb9dcdd6acd9ae3e01cb7/crates/oxy-app/tests/data/relief-edges-v30.oxb)
under the [MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
The [section test](../MODELING_CHECKS.md#relief-edges) uses an original
OxyShape model.
