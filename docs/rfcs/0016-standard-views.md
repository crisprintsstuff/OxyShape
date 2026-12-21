# RFC 0016 · Standard views and projection

**Status** · Implemented

## Controls

Keep the view list and projection button visible beside the project name.
Offer the same choices in the View menu, including the native macOS menu.
Group preview options into submenus so they fit a narrow window.

| Before | Choosing a standard view |
| --- | --- |
| ![Original camera controls](../images/camera-before.png) | ![Top bar with standard views and active orthographic projection](../images/camera-after.png) |

Use **O** for orthographic projection, as in OxyBrush. Keep **F** for
framing and the number keys for spline points. Ignore the shortcut while
typing, during model drags and in modal dialogs. Leave **Ctrl+O** and
**Command+O** available for opening files.

## Camera behavior

Front looks from +Z, Right from +X and Top from +Y. Back, Left and
Bottom look from the opposite directions. Screen up is +Y on the four
side views, −Z on Top and +Z on Bottom. The shared camera provides
a stable right vector at the poles, so the top and bottom views can
look straight down the axis.

Axis views retain the projection. Isometric looks from the positive
diagonal toward the target with orthographic projection so unit lengths
on X, Y and Z project equally. The active view follows the camera.
Orbiting away from a preset returns the label to **Free orbit**.

Snaps keep the camera target, distance and field of view. Switching
projection preserves scale at the target plane. Opening another project
frames the new model with the current direction and projection. Camera
commands redraw the cached scene and leave the document, undo history,
file formats and bake unchanged.
