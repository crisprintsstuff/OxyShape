# RFC 0008 · Spline controls

**Status** · Implemented for alpha.3

## Picking and editing

The viewport and inspector use the same point numbers, starting at 1.
Select a number in either place or press its number key outside a text
field. The selected point has an orange fill and an outer ring. Where
controls coincide, draw the selected one last and prefer it for a drag
when distances tie. This lets a user pick one by number and separate it
from its neighbor.

| Previous guide | Numbered points and insertion handles |
| --- | --- |
| ![Straight lines between control points](../images/spline-before.png) | ![Four numbered points and three plus signs on the curve](../images/spline-after.png) |

## Insertion

A **+** on the centerline and **Insert point** after the earlier control
perform the same edit. Ask the shared spline evaluator for the position
and radius at interval parameter 0.5 in shape space. This replaces the
earlier estimate based on sampled arc length. Insert the two values as
a pair for profiled curves. Keep uniform curves on the ordinary position
insertion path. Apply local scale, rotation and group transforms when
projecting the result. Camera changes leave the model position unchanged.

The engine interpolates the updated control list again. The inserted
point starts on the old guide, and nearby bends can change as their
tangents adjust. A zero-length section has no midpoint handle. When
handles would overlap, keep the numbers visible and use the inspector
for insertion. At eight points, hide all insertion handles.

On the last point, **Extend spline** adds half the displacement from
the previous distinct point, subject to the shape size limit. Disable
extension when the endpoint cannot advance.

## Point radius

A new spline starts with one **Sweep radius**. Editing **Point radius**
for the first time copies that radius to the other points. Select a
point and choose **Make uniform** to use its radius everywhere and
discard the profile in a single undoable edit.

| One sweep radius | Edited end radii |
| --- | --- |
| ![Four controls at radius 0.18](../images/spline-uniform.png) | ![The spline tapers from 0.32 to 0.04](../images/spline-taper.png) |

The shared engine interpolates radii with a monotone cubic smoothstep.
At the middle of the interval the radius is the mean of the adjacent
values. An extension inherits the last radius. Removing a point removes
its radius. The cutter guide follows the sampled radii and skips balls
contained by their neighbors. As with uniform sweeps, this guide is an
approximation at tight bends and overlaps.

## History and compatibility

Inserting selects the new point in the same undo step. Each completed
drag makes one edit. Escape restores the starting snapshot. Selection
alone leaves the project clean and preserves redo history. Save only
the spline geometry in the recipe. The point selection stays in session
history.

- Uniform splines keep the v6 array of XYZ controls and the shape's
  single radius. Making a spline uniform restores this representation.
- Project v13 stores explicit controls as an object containing parallel
  `points` and `radii` arrays. Each point requires one finite radius within
  the shared size limits. Disabled steps and profiles with equal radii
  still require v13. Other features retain their own minimum versions.
- OxyBrush SDFM v24 kind 10 carries explicit spline radii. Kind 9 remains
  the uniform spline. Boolean operation codes are unchanged.

The editor uses the [shared OxyBrush spline API](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/7c4f2290df529e6b935000e5d23384a928774e02/crates/oxy-mesh/src/sdf/spline.rs).
The overlay and examples are original OxyShape work under MIT or Apache-2.0.
