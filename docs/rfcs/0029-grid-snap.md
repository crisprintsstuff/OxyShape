# RFC 0029 · Viewport grid and transform snapping

**Status** · Implemented in the OxyShape desktop editor.

## Viewport

Start with the grid hidden. **G** toggles it outside text entry and
modal dialogs. Expose visibility and always-on snapping in the View
menu and all settings in **Grid & snap** beside the view selector.

Use the shared renderer’s depth-tested grid. In Auto, place XZ beyond
the model in orbit and isometric views. Face XY toward Front and Back,
YZ toward Left and Right, and XZ toward Top and Bottom. Use the far side
of the visible bounds, including during isolation. Cache bounds until
the scene changes. Fixed planes use a signed world coordinate along
the remaining axis. This offset places the guide without moving geometry.

Anchor lines at world zero and follow the camera target with the fade.
Draw a major line every ten cells. When cells would be less than two
logical pixels at the target, promote the next power of ten for display
only. Keep the original spacing for placement even with the grid hidden.

## Transform rules

Snap from the gesture's starting snapshot. Shift enables snapping by
default and temporarily bypasses it when **Snap transforms** is on.
Use the existing one-step undo, Escape cancellation and transform limits.

- Relative moves default to 0.1 in the parent coordinate system for a
  single row and world units for a selection. Rotation defaults to 15°
  and scale to 10% of the starting value per step.
- **Snap pivot to grid** uses world spacing. Round only coordinates
  controlled by the handle. Convert the resulting world displacement
  back through parent scale and rotation. For local axes, round the
  displacement along each active axis in model units so a rotated
  handle stays on its line or plane.
- For several rows, snap the shared pivot once to preserve spacing.
  Keep existing group and multi-selection scaling uniform.

These session controls apply to gizmo drags. Numeric input, spline
points and reference adjustments retain their existing behavior.
Changing guides does not dirty a document, change the recipe, add
history entries or modify bakes, Blender sync or editable exchange.

## Sources

Original OxyShape controls and starter-project screenshot. Reuse the
pinned [oxy-render FloorGrid](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-render/src/lib.rs)
and [egui 0.37](https://docs.rs/egui/0.37.0/egui/) under MIT or Apache-2.0.
