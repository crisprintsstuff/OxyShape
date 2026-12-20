# RFC 0004 · Cutter outlines

**Status** · Implemented

## Intent

A cylinder extending above and below a block can be hard to position when
the only visible part of the cut is a hole. Draw the editable cutter over
the solid so the user can see both ends and adjust it with the gizmo.

| Before | Selected cutter |
| --- | --- |
| ![Starter cut with the cylinder selected](../images/cutter-before.png) | ![Gold guide showing the cylinder through the box](../images/cutter-selected.png) |

## Selection and scope

Use **View → Cutter outlines**. Start with **Selected** to keep dense
stacks readable. **All** adds thinner blue outlines for unselected
cutters. **Off** suppresses the overlay. These modes apply to the current
session across documents and stay outside undo history and project files.

Show the operand for Subtract, Clearance cut and Engrave. A guide represents the
shape before blending, clearance or depth limits. Selecting a subtractive
group shows its constituent shapes so each member remains identifiable.
Selecting a member isolates it in Selected mode. In an ordinary group,
show only members that cut. Exclude disabled, paint-only and Shell rows
and their carrier geometry.

Use the engine's group transform for dimensions, position and orientation.
Apply member and group mirrors in world space. Two different planes give
four placements, while repeating the same plane needs only two.

## Drawing

Paint clipped lines after the preview and before the manipulation handles.
Use the camera's view-projection matrix and logical viewport coordinates
so the overlay keeps its line width at every render scale. The painter
adds no input targets. The overlay needs no extra SDF pass, GPU readback,
bake or changes to the shared renderer.

For a convex shape, project points on its outer surface and build a
two-dimensional convex hull. Use the sphere's tangent circle for round
ends and rounded corners. Trace the two cylinder rims as lighter lines.
A spline follows the engine's sampled centerline with a rail on each side
and a round cap at each end.

These are approximate construction guides. Tight spline bends can overlap,
and a path crossing the camera's eye plane is omitted to avoid drawing a
line across the screen. A group can have a different final silhouette
after its internal operations.

## References

The original controls and starter model follow the [suite guide](../DESIGN.md).
The existing [OxyBrush camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-render/src/camera.rs),
[SDF types](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-mesh/src/sdf.rs)
and [egui painter](https://docs.rs/egui/0.37.0/egui/struct.Painter.html)
are available under MIT or Apache-2.0.
