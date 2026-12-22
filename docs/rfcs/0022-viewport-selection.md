# RFC 0022 · Viewport selection

**Status** · Implemented

## Interaction

Hovering highlights the editable operand's construction outline and
its row in Shapes. The filled row remains the current selection. A
collapsed group shows the highlight on its header until a click selects
and reveals the member. Shift targets the group. Array instances and
symmetry copies share one source, so the highlight follows all copies.

![The starter cylinder highlighted through the hole while the rounded box remains selected](../images/viewport-hover.png)

Commit selection on primary click release. Empty space clears it.
Preserve orbit, pan and zoom. Give unlocked reference editing, spline
handles and transform handles priority over picking. A visible cutter
guide within four logical points wins over the surface beneath it. Use
the nearest segment of the projected path, including the closing edge.
Hidden guides have no hit area.

Frame selection (Shift+F) uses the transformed extents of the active
operand's enabled geometry, including copies. Keep F for the whole model.
Hover, selection and camera changes never write to history, projects,
exports or the Blender link.

## Finding the surface

The renderer does not expose an operand ID. Cache a prepared stack on
the first pointer query after a scene change. Put row and member indices
in a private copy of the style swatches so the engine can carry identity
through array expansion, disabled rows and group seed filtering. The
64-slot limit fits both indices in two bytes. Never render or save those
tags. The engine supplies group transforms, inverse scales, symmetry
samples, spline sweeps and bounds.

Trace just the pointer ray with the viewport camera in logical coordinates.
Evaluate signed distances and track the winning boundary through Boolean
composition. Choose the dominant side of a blend and the later operand
on an exact tie. Relief caps belong to the tool. Shell walls keep the
preceding owner. Paint masks do not own geometry. A ray can miss very
thin or grazing features at the tolerance or step limit. The stack remains
available for ambiguous hits. Picking requires no extra render pass.

For converted sources and volume strokes, retain the settled mesh pages
for CPU raycasts, replacing only changed pages. This costs additional
host memory for one contour. Draft pages stay GPU-only. Use the nearest
displayed triangle, then test the stack at the hit with both signs of
the unknown base field. Accept a nearby boundary within one sample cell.
This approximation can miss a blended or sculpted surface or attribute
a coincident face to a nearby tool. Never select a mesh base or stroke.
While refining, skip surface selection and allow explicit guide hits.

## Verification and sources

Use the starter model to check the cut wall, empty hole and surrounding
box. Group the two rows, collapse the group and select through the wall.
Shift-click the box, frame the group and drag to orbit. Verify a gizmo
edit and undo after picking. The automated checks include both projections,
transformed Boolean groups, a shared-engine contour comparison, page
replacement, masks, spline sweeps and the last of 64 array slots.

The controls and test projects are original. The distance and composition
rules follow the pinned [oxy-vdb model](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c97602118577b4af7995a0501775463740edeade/crates/oxy-vdb/src/model.rs).
The [prepared stack](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c97602118577b4af7995a0501775463740edeade/crates/oxy-mesh/src/sdf.rs),
[viewport camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c97602118577b4af7995a0501775463740edeade/crates/oxy-render/src/camera.rs)
and [egui pointer responses](https://docs.rs/egui/0.37.0/egui/struct.Response.html)
are available under MIT or Apache-2.0. Keep the pointer query aligned with
the shared engine when adding new profiles or operations.
