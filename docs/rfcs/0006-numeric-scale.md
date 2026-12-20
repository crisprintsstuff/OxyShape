# RFC 0006 · Numeric scale

**Status** · Implemented

## Local transform

The inspector and the three outer gizmo squares edit the same
`Primitive::local_scale` vector. Positive factors range from 0.05 to 20
on each axis. Apply the scale in profile coordinates before rotation and
translation, including when move and rotate use world axes. A snapped
drag rounds the relative change to 10% steps. Reset restores the identity
vector in one edit. Group headers retain their uniform scale.

| Before | Local scale |
| --- | --- |
| ![Earlier multiplier fields](../images/scale-after.png) | ![Independent XYZ factors and Reset](../images/local-scale.png) |

Use the same transform for the live field, bounds, bake and cutter guides.
For rounded silhouettes, transform the camera into profile space to find
tangent points before projecting them back to the viewport. Reflect the
result in world space. Spline control drags undo the parent rotation,
shape rotation and scale to recover local coordinates.

The same cylinder cuts a rounded box from inside a rotated subtractive
group in both views. Only the cylinder's local scale changes.

| X, Y, Z at 1× | X at 1.5×, Y at 0.8×, Z at 0.6× |
| --- | --- |
| ![Circular cutter and opening](../images/ellipse-before.png) | ![Elliptical cutter and opening](../images/ellipse-after.png) |

Spheres have no rotation field. When a stretched sphere leaves a rotated
group, use a capsule with zero straight length and the former group's
orientation. Its distance field in profile coordinates is identical to
the sphere's. Other profiles already support rotation.

## Base dimensions

Expand **Resize dimensions** to apply a one-time multiplier. Keep the
local scale vector unchanged. Each multiplier starts at 1×.

**All** scales the complete profile about the local origin. Limit the
factor as a whole to keep proportions at the editable size limits.
Include edge widths, spline controls and sweep radius. Leave the center,
orientation, Boolean operation and blend width unchanged.

For base dimensions, boxes support X, Y and Z.
A cylinder or capsule has one radial scale across XZ. Y changes height
or straight length. Preserve the taper ratio and any zero-radius tip.
Keep existing edge widths until the new dimensions require a smaller
width. Spheres and splines expose only the uniform field. Shell steps
have no shape controls.

## Editing and compatibility

Preview a drag from its initial shape each frame. Apply typed input on
Enter or focus loss. Escape cancels the edit. A completed change is one
undo step. Version 11 stores `local_scale` as three numbers on a primitive
or member, including disabled operands. Reject out-of-range factors and
non-identity transforms in earlier versions. Omit identity transforms and
default missing values to 1× so unscaled projects keep the earliest
compatible format. OxyBrush SDFM v22 import carries the factors into the
same recipe.

The controls use [egui DragValue](https://docs.rs/egui/0.37.0/egui/widgets/struct.DragValue.html)
and the [shared SDF shape definitions](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/adab26906ec43e74e000037a162b946f98308e95/crates/oxy-mesh/src/sdf.rs).
