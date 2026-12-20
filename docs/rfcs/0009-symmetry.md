# RFC 0009 · Symmetry

**Status** · Mirror guides and centering implemented. Radial copies and
mirror seam blending proposed.

## Find the mirror plane

A mirrored cutter can produce two holes even when its group has rotated
the member's local axes. Select the cutter to see the world plane and
a line connecting its pivot to the reflected pivot.

| Without guides | With guides |
| --- | --- |
| ![Two holes in the starter box](../images/mirror-before.png) | ![The X = 0 plane between the cutters and Center beside the mirror axes](../images/mirror-guide.png) |

Show the selected operand's own plane and, for a member, its parent's
plane. Show a shared plane only once. Hide the guides for disabled
operands and Shell. Keep **View → Symmetry guides** on by default and
independent of cutter outlines. The toggle lasts for the session and
stays outside the project and undo history.

Draw a small patch of each plane around the projected pivot. Each line
shows one reflection of the original pivot. Omit the line and marker
when the two projected pivots are within 12 screen points. Clip the
overlay to the viewport and draw it behind cutter outlines and handles.
It adds no input targets or extra field evaluations.

## Center the pivot

**Center** uses the selected operand's own mirror. For a top-level
shape or group, zero the matching world coordinate of its pivot. For a
member, transform the pivot to world space, then convert the displacement
along the plane normal back through the group's inverse rotation and
scale. Leave the other two world coordinates unchanged. Disable Center
if the pivot is already on the plane or the local move exceeds the
position limit. Never clamp individual axes during this action.

Centering changes the usual position in one undo step. It leaves the
mirror enabled and uses the existing project format. A shape and its
reflection can still differ when their pivots coincide.

## Shared engine follow-up

The current engine records one optional mirror axis per shape or group.
Radial symmetry needs an axis through the world origin and a bounded
copy count including the original. Mirror blending needs an independent
seam width in model units, with zero preserving existing hard mirrors.
Combine copies before applying the operand's operation to the stack.
Keep legacy projects and SDFM imports unchanged.

Coordinate these features across CPU evaluation, bounds, ray marching,
colored bakes and SDFM interchange before exposing controls. Agree on
limits and the order of member and group operations. Compare the
[modeling cases](../MODELING_CHECKS.md) and time redraws and bakes with
repeated operands.

## References

The controls follow the [suite guide](../DESIGN.md) and
[cutter outlines](0004-cutter-outlines.md). The original test model
uses the shared [SDF transforms](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/7c4f2290df529e6b935000e5d23384a928774e02/crates/oxy-mesh/src/sdf.rs)
and [camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/7c4f2290df529e6b935000e5d23384a928774e02/crates/oxy-render/src/camera.rs).
Those crates and [egui](https://docs.rs/egui/0.37.0/egui/struct.Painter.html)
are available under MIT or Apache-2.0.
