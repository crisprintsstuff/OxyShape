# RFC 0005 · Two-axis moves

**Status** · Implemented

## Intent

Keep a cutter at its current depth while placing it on a face. Move a
group across a floor while holding its height. The gizmo supports these
edits with a single drag on XY, XZ or YZ in world or local coordinates.

| Before | With plane handles |
| --- | --- |
| ![Original transform gizmo](../images/planes-before.png) | ![Three shaded pads near the center](../images/planes-after.png) |

## Controls

Draw each pad in the camera-facing quadrant of its plane and match its
color to the fixed axis. Highlight the pad and name the plane on hover.
Hide planes that are nearly edge-on. The visible pad is its hit region,
without the wider tolerance of the rotation arcs. Keep spline points
and existing handle tips accessible.

## Drag behavior

Capture the camera, viewport, axes and center when the user grabs a pad.
Intersect a ray through the press position and one through the current
pointer with the same plane. Their difference keeps the grab offset
intact in both perspective and orthographic views. Use viewport points
independently of the ray-march resolution.

Resolve the displacement in the captured frame and zero its normal
component. Shift rounds each remaining component to 0.1 units. For a
member, account for the parent's uniform scale before snapping, then
undo its rotation to store the change in the group's coordinates.
A parallel ray, an intersection behind the camera or an out-of-range
position leaves the last valid pose intact.

Each frame starts from the gesture's original recipe. Escape restores
that snapshot and release records one undo step. The operation, pivot,
rotation, dimensions and bake settings are unchanged.

## References

The original controls follow the [suite design guide](../DESIGN.md).
The existing [OxyBrush camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-render/src/camera.rs)
provides projection and pointer rays. The overlay uses the
[egui painter](https://docs.rs/egui/0.37.0/egui/struct.Painter.html).
Both libraries are available under MIT or Apache-2.0.
