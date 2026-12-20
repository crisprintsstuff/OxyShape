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
perform the same edit. Measure halfway along the sampled section in shape
space. Adaptive sampling puts more samples near bends, so sum the lengths
of the edges to find the halfway distance. Apply local scale, rotation
and group transforms when projecting the result. Changing the camera
leaves the insertion position in the model unchanged.

The engine interpolates the updated control list again. The inserted
point starts on the old guide, and nearby bends can change as their
tangents adjust. A zero-length section has no midpoint handle. When
handles would overlap, keep the numbers visible and use the inspector
for insertion. At eight points, hide all insertion handles.

On the last point, **Extend spline** adds half the displacement from
the previous distinct point, subject to the shape size limit. Disable
extension when the endpoint cannot advance.

## History and compatibility

Inserting selects the new point in the same undo step. Each completed
drag makes one edit. Escape restores the starting snapshot. Selection
alone leaves the project clean and preserves redo history. Save only
the spline geometry in the recipe. The point selection stays in session
history. Existing uniform splines still use one sweep radius and require
project v6 or later.

The editor uses the existing [OxyBrush spline sampler](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/f5e1d97e6565183af529bb46a71db182f5571784/crates/oxy-mesh/src/sdf/spline.rs)
through the pinned engine. The overlay and examples are original OxyShape
work under MIT or Apache-2.0. The change adds no dependencies.
