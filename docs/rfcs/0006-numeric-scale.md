# RFC 0006 · Numeric scale

**Status** · Implemented

## Inspector

Place **Scale by** below the transform fields and above the absolute
dimensions. A primitive stores its current dimensions. Its original size
may be unknown, especially after importing a recipe. Each factor therefore
starts at 1× and applies once to the current shape. The resulting dimensions
remain visible. A group already stores a uniform scale relative to its
members, so its **Scale** field continues to show that value.

| Before | With numeric scaling |
| --- | --- |
| ![Inspector with size fields](../images/scale-before.png) | ![All and X, Y, Z multipliers above size](../images/scale-after.png) |

## Shape behavior

**All** scales the complete profile about the local origin. Limit the
factor as a whole to keep proportions at the editable size limits.
Include edge widths, spline controls and sweep radius. Leave the center,
orientation, Boolean operation and blend width unchanged.

Axis fields share the gizmo's resizing rules. Boxes support X, Y and Z.
A cylinder or capsule has one radial scale across XZ. Y changes height
or straight length. Preserve the taper ratio and any zero-radius tip.
Keep existing edge widths until the new dimensions require a smaller
width. Spheres and splines expose only the uniform field. Shell steps
have no shape controls.

## Editing and compatibility

Preview a drag from its initial shape each frame. Apply typed input on
Enter or focus loss. Escape cancels the edit. A completed change is one
undo step. Save the resulting dimensions through the existing project
writer. The preview and bake consume the same recipe.

The controls use [egui DragValue](https://docs.rs/egui/0.37.0/egui/widgets/struct.DragValue.html)
and the [shared SDF shape definitions](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-mesh/src/sdf.rs).
