# RFC 0009 · Symmetry

**Status** · Implemented

## Choose a symmetry mode

Choose **Off**, **Mirror** or **Radial** for a shape, member or group.
Switching modes keeps the active axis. Starting from Off, Mirror uses
X and Radial uses Y with six copies if the stack has room. Position
the operand away from the axis for a visible ring of copies. The axis
passes through the world origin even when the gizmo uses local axes.

| Four radial copies | Smooth mirror seam |
| --- | --- |
| ![One cylinder cuts four holes around Y](../images/radial-cutter.png) | ![Two cutters joined across X = 0 with a seam width of 0.32 and zero Boolean blend](../images/mirror-seam.png) |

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

## Repeat a Boolean operand

Radial symmetry rotates the transformed operand through a full turn.
The count includes the original. A ring shows the path of the selected
pivot and dots mark the other positions. Omit the ring when the pivot
projects too close to the axis. Like the mirror guide, it is a reference
for one operation. Cutter outlines show the combined placements.

Use the shared engine's inverse sample transforms to construct each
copy's world transform for the outlines. For an orthogonal transform
the transpose is its inverse, including for a reflected frame. Transform
the eye or view direction back into that frame to compute the silhouette.

The engine combines each member's copies before applying its operation.
It repeats the result of the entire group before applying the group's
outer Boolean. A parent rotation never rotates the axes of symmetry.
The editable stack keeps one row per original.

Limit each radial operand to 1–12 copies and the enabled stack to 192
primitive evaluations per sample. A group multiplies the sum of its
enabled members' costs by its own copy count. Include legacy mirrors
in both counts. The inspector shows the lower limit when other operands
reduce the available budget. Reject stack edits that would exceed it,
including re-enabling an expensive group.

## Blend a reflection

**Seam** joins a shape or group to its reflection using Smooth or
Chamfer. Width is measured in model units, independent of parent scale
and Boolean blend. At zero width the result is the original hard mirror.
Cutter outlines show the individual tools before the join.

## Compatibility and testing

[OxyBrush-Beta #381](https://github.com/crisprintsstuff/OxyBrush-Beta/pull/381)
adds operand symmetry and SDFM v25. Project v14 stores the engine setting
on the primitive or group, even if disabled. Preserve existing hard
mirrors in the earlier row-level `mirror` field. Reject files that supply
both fields for one operand. Ordinary smooth-profile mirrors edited to
zero width use the earlier format. Keep an explicit chamfer profile
even at zero width so the next edit can restore the same join.

The [modeling checks](../MODELING_CHECKS.md) compare a repeated group
and three mirror profiles against reimported GLBs. Check the holes
and seam depth in addition to comparing preview silhouettes.

## References

The controls follow the [suite guide](../DESIGN.md) and
[cutter outlines](0004-cutter-outlines.md). The original test model
uses the shared [SDF transforms](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/21b072595f0660dab462f50a11f08512b4628fcc/crates/oxy-mesh/src/sdf.rs)
and [camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/21b072595f0660dab462f50a11f08512b4628fcc/crates/oxy-render/src/camera.rs).
Those crates and [egui](https://docs.rs/egui/0.37.0/egui/struct.Painter.html)
are available under MIT or Apache-2.0.
