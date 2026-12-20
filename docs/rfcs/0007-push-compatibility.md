# RFC 0007 · Push compatibility

**Status** · Implemented for alpha.3.

## Two different results

An eye placed in a head should stay visible, with an adjustable gap
around it. In alpha.2, Push cuts an enlarged socket and leaves it empty.
Reinterpreting that operation would fill holes in existing projects.

The [original operation](0001-companion-editor.md) keeps its `push` file
encoding. **Clearance cut** and its tooltip identify the empty result.
The control stays beside **Intersect** at the default inspector width.

| Alpha.2 | Updated inspector |
| --- | --- |
| ![Push with 0.10 clearance](../images/clearance-before.png) | ![Clearance cut with the same setting](../images/clearance-after.png) |

Choose **Push** to retain the shape or combined group. **Gap** starts at
0.10 model units. Switching between **Clearance cut** and **Push** carries
the distance across, including zero. Changing the operation is one
undoable edit. Typing a new gap is a separate edit.

Here the blue insert is a rotated group of two cylinders. The orange
outline marks the cylinder that cuts the bore through the insert.

![Reopened Push group with a 0.08 gap and 1.05× scale](../images/push-group.png)

## Shared engine

Use [`Operation::RetainedPush { gap }`](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/f5e1d97e6565183af529bb46a71db182f5571784/crates/oxy-mesh/src/sdf.rs)
for the insert. The engine evaluates the same recipe for bounds, live
preview and mesh bake. An insert can extend beyond the preceding solid
and can start a stack. Its surface retains its own color. The socket
wall keeps the preceding field's color.

With a positive gap, smooth and chamfer blends affect the socket rim.
At zero, the operation is a hard union without an internal contact
surface. The inspector explains this in place of the blend controls.
It keeps the stored profile and width for the next positive gap.

Apply the group's own gap in model units to the combined field after
the group transform. A member's gap scales with the parent. Mirroring
and local scaling use the shared engine transforms. The insert is a
visible solid, so only actual cutters need construction guides.

## Compatibility

| Inspector | Shared operation | Project JSON | Minimum project version | SDFM |
| --- | --- | --- | --- | --- |
| Clearance cut | `Push` | `{"push":{"clearance":0.12}}` | 9 | v20, code 9 |
| Push | `RetainedPush` | `{"retained_push":{"gap":0.12}}` | 12 | v23, code 11 |

A disabled insert or zero gap still requires v12. When local scale and
Push occur together, take the higher required version. Reject negative
or non-finite gaps. Opening a file never changes the selected operation.

## Verification

The [version 9 fixture](../../crates/oxyshape-core/tests/modeling/push-v9.oxyshape)
contains one standalone cutter and a rotated, scaled group of two cutters.
The [modeling checks](../MODELING_CHECKS.md) compare it with a copy using
Push on the standalone shape and group. Both cases must leave the gap
empty and surrounding plate intact. Only the retained inserts should
fill the centers and project beyond the front of the plate.

Interchange tests also cover mixed operations through OxyBrush recipes,
vertex colors on opposite sides of the gap in a reimported GLB, and
the absence of an internal wall when the gap is zero.
