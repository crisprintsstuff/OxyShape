# Changelog

## Unreleased

## [0.1.0-alpha.11](docs/releases/v0.1.0-alpha.11.md)

- [Blend colors continuously](README.md#blend-boolean-colors) across
  smooth and chamfer joins. New documents use Continuous. Older recipes
  keep Legacy colors until you switch. Continuous requires native v24
  and SDFM v32 for editable OxyBrush exchange.
- Set [bake quality](README.md#choose-a-bake-quality) with Draft,
  Standard, High or Ultra. Expand **Mesh health** in the baked preview
  to check for open edges, non-manifold edges, triangle defects and
  winding conflicts.
- [Preview the baked mesh](README.md#inspect-the-baked-mesh) before
  export. Toggle wireframe, check vertex and triangle counts, and
  measure the finished surface without writing a file.
- [Smooth the baked mesh](README.md#smooth-the-baked-mesh) with one to
  four passes. Smoothing defaults to Off. Enabling it requires at least
  native project v23 and SDFM v31 for editable OxyBrush exchange.

## [0.1.0-alpha.10](docs/releases/v0.1.0-alpha.10.md)

- [Round or chamfer Emboss tops and Engrave floors](README.md#emboss-and-engrave)
  independently of the base or rim. Projects with these optional settings
  use v22 and editable OxyBrush exchange requires SDFM v30.
- [Align to the active object](README.md#align-to-the-active-object).
  Keep the last selected shape or group fixed while matching its
  minimum, center or maximum on a world axis.
- [Space shapes and groups by their edges](README.md#align-and-distribute).
  **Equal gaps** holds both ends fixed. Enter a **Gap** in model units
  to keep the first object in place and move the others along X, Y or Z.

## [0.1.0-alpha.9](docs/releases/v0.1.0-alpha.9.md)

- [Edit a group pivot](README.md#edit-a-group-pivot) without moving its
  members. Drag or snap the pivot, type world coordinates, center it on
  geometry, reset it to the world origin or pick a visible surface.
  Pivot edits persist in native projects and editable OxyBrush recipes.
- Undo a typed XYZ value in one step, including pivot coordinates,
  position, rotation and array spacing.
- [Measure in the viewport](README.md#measure-in-the-viewport). Press
  **M** to measure between surfaces or grid points. Show live selection
  dimensions, move distances and spacing between two source centers.
- Press **G** to toggle the [viewport grid](README.md#grid-and-snapping).
  Choose a plane, offset and spacing. Set move, rotation and scale
  increments, snap a pivot to the grid or hold Shift to switch between
  free and snapped drags.

## [0.1.0-alpha.8](docs/releases/v0.1.0-alpha.8.md)

- [Align and distribute](README.md#align-and-distribute) shapes and
  groups along world X, Y or Z. Match edges or centers, or space
  centers evenly while keeping the two ends fixed.
- [Isolate and lock rows](README.md#isolate-and-lock-rows). Press I
  to inspect selected shapes or groups, including individual cutters.
  Lock rows against accidental edits while you work on the rest.
- [Select multiple shapes and groups](README.md#edit-several-rows-together)
  with Ctrl-click or Command-click. Shift-click a stack range, move,
  rotate or uniformly scale the selection, and duplicate, enable,
  disable, delete or group rows in one undo step.
- [Nest groups up to three levels deep](README.md#organize-the-stack).
  Group adjacent shapes or groups, edit their children and move a
  subtree up one level. Nested projects use v21 and editable OxyBrush
  exchange requires SDFM v29. Reinstall Blender add-on 1.3.0 for
  nested tandem edits.
- [Find in stack](README.md#find-in-stack) with Ctrl+F or Command+F.
  Search by name, parent group, shape or operation and jump to any
  matching row, including disabled rows and folded members.
- [Rename shapes, groups and members](README.md#organize-the-stack)
  with F2 or a double-click. Names require v20 or later. To keep a
  copy for alpha.7, save before naming rows or nesting groups.
  OxyBrush and GLB exports omit stack names.
- [Select shapes in the viewport](README.md#select-in-the-viewport).
  Hover to highlight a shape and its stack row, click a surface or
  cutter outline, and Shift-click for the group. Use Shift+F to frame
  the selection.

## [0.1.0-alpha.7](docs/releases/v0.1.0-alpha.7.md)

- Enable [live sync](README.md#live-sync) with Blender add-on 1.2.0
  to exchange mesh and stack changes automatically after edits settle.
  Updates pause locally on undo, redo or conflicts.
- Use [tandem modeling](README.md#tandem-modeling) with Blender.
  Link a source mesh or just the OxyShape stack, edit parameters
  in Blender and update the same result object. Pull changes in OxyShape
  as one undoable edit. Conflicting stack edits stop the pull.
- Exchange mesh copies in both directions with the optional
  [Blender bridge](README.md#blender-bridge). Blender receives a new
  object with baked point colors. OxyShape opens the evaluated Blender
  mesh as a new project and keeps the original stack open.

## [0.1.0-alpha.6](docs/releases/v0.1.0-alpha.6.md)

- Import PNG and JPEG reference images for individual standard views.
  Move, resize, adjust opacity and lock them for modeling. Projects
  with images require v19. GLB and OxyBrush exports omit the images.
- Reuse unchanged parts of the sampled preview when editing converted
  meshes and models with volume strokes. Keep separate draft and settled
  previews so switching detail levels can reuse prior work.
- Choose six axis views or Isometric in the top bar or **View → Standard
  views**. Toggle orthographic projection with **O**. Keep the current
  pan target and zoom while switching views.
- Collapse individual groups or use **Collapse all** and **Expand all**
  to navigate a long stack. See member counts on group headers and
  operation labels on shapes. The stack reveals selected members and
  disables unavailable moves. Folding leaves the model and undo history
  unchanged.
- Build stacks with up to **64 shape slots**. Each linear array still
  supports 16 instances. Projects using 17–64 slots require native v18
  and SDFM v28 for editable OxyBrush exchange. Smaller stacks keep
  their previous formats.

## [0.1.0-alpha.5](docs/releases/v0.1.0-alpha.5.md)

- Duplicate a selected shape, group or member in place with **Ctrl+D**
  (**Command+D** on macOS). Move the selected copy independently.
- Import a converted mesh from a saved OxyBrush SDF recipe, add editable
  shapes above the fixed base and preview the result while you work.
  Save the source in project v15 or later, or export it back to an editable
  OxyBrush project.
- Keep OxyBrush volume strokes when importing a recipe, editing shapes
  and exporting an editable project. Expand **Volume strokes** to inspect
  the replay order. Projects with strokes use v16 or later. Edit strokes in OxyBrush.
- Repeat a shape, group or member with a linear array. Set world or local
  spacing, disable the array or convert it to independent copies. Native
  project v17 and editable OxyBrush projects with SDFM v27 preserve the
  modifier, including disabled settings. Import the saved recipe to keep
  editing the same array in OxyShape.
- Reuse sampled fields when editing colors on converted meshes and projects
  with volume strokes. Modeling drags use a coarser preview that refines
  automatically. Choose **View → During motion → Full detail** to keep
  fine cuts visible throughout a drag.

## [0.1.0-alpha.4](docs/releases/v0.1.0-alpha.4.md)

- Export a new editable OxyBrush project from the File menu. Update
  the stack in OxyBrush and import the saved recipe back into OxyShape.
  Use resolution 128 or lower. Colors and **Color only** masks on shapes,
  members and groups require an OxyBrush build with SDFM v26 support.
  Import warns about later vertex painting as well as sculpt edits.
- Repeat a shape, member or group around a world axis with **Radial**.
  Use up to 12 copies per operand. Viewport rings mark repeated pivots
  and cutter outlines follow the copies.
- Adjust **Seam** to join mirrored copies with a smooth or chamfered
  blend independently of the Boolean blend. Save the new settings in
  project v14 and import them from OxyBrush SDFM v25.
- See the selected mirror plane and reflected pivot in the viewport.
  Use **Center** beside the mirror axis to move the pivot onto its plane,
  or **View → Symmetry guides** to hide the overlay.

## [0.1.0-alpha.3](docs/releases/v0.1.0-alpha.3.md)

- Taper a spline with **Point radius**, or choose **Make uniform** to
  apply one point's radius along the entire curve. Save individual
  radii in project v13 and import them from OxyBrush SDFM v24.
- Select numbered spline points in the viewport or press **1** through
  **8**. Click **+** to insert on the curve, or select the last point
  and choose **Extend spline**. Undo and redo restore point selection.
- Use **Push** on a shape or group to keep a colored insert in a socket
  with an adjustable gap. Blend the rim or set the gap to zero to join
  the solids. Projects with inserts require v12 or later. Import editable
  inserts from OxyBrush SDFM v23.
- Find the former **Push** operation under **Clearance cut** on shapes
  and groups. Existing projects still produce the same empty openings.

## [0.1.0-alpha.2](docs/releases/v0.1.0-alpha.2.md)

- Stretch shapes and group members independently along local X, Y and Z
  using the gizmo or **Local scale**. Save non-identity scale in project
  version 11 and import scaled OxyBrush SDFM v22 recipes.
- Turn off **View → Ambient occlusion** to remove soft shading in recesses
  and skip the ambient occlusion pass in the live preview.
- Use **Resize dimensions → Scale by** for one-time profile edits.
  Resize proportionally, along a box axis, or by radius and length for
  cylinders and capsules.
- Drag XY, XZ or YZ pads to move shapes, groups and members on two axes.
  Use world or local axes and hold Shift to snap both distances.
- Restore the starting position when Escape cancels a viewport drag,
  even if the pointer is released in the same frame.
- See cutter outlines through the solid. Choose Selected, All or Off in
  **View → Cutter outlines** for Subtract, Push and Engrave.
- Choose 100%, 75% or 50% viewport resolution. Navigation and drag edits
  use half resolution by default. Choose Adaptive or Full detail in View
  to retain more detail during motion.
- Insert new shapes below the selected shape or group member. Drag rows to
  reorder them or drop one shape onto another to group them.
- Move a member back to the parent stack while keeping its world transform.

## [0.1.0-alpha.1](docs/releases/v0.1.0-alpha.1.md)

First public alpha of the standalone OxyShape editor for Windows, Linux and macOS.

### Modeling and handoff

- Add a Shell step to hollow a solid inward with adjustable wall thickness. Projects with Shell save in version 10.
- Use Push to cut a shape or group with adjustable clearance. Projects with Push save in version 9.
- Undo a typed clearance, radius or other scalar inspector edit in one step. Dragging still updates the live preview.
- Emboss or engrave a surface with a shape or group. Set height or depth in model units, save in version 8 projects, and import OxyBrush SDFM v19 recipes.
- Send a baked mesh directly to a local OxyBrush window from File or Mesh bake. Use GLB export for vertex colors.
- Drag the shaft or tip of a move arrow to translate a shape or group in the viewport.
- Add per-shape and group color, color-only Boolean masks, and baked GLB vertex colors.
- Add continuous spline sweeps with viewport and numeric control editing, adjustable radius, and matching live and baked geometry.
- Add chamfered Boolean blends for shapes and groups in Add, Subtract, and Intersect. Save the blend profile and use it in both the live preview and bake.
- Add adjustable fillet radii and chamfer widths to boxes and straight-cylinder rims, with matching live and baked edge profiles.
- Set separate bottom and top cylinder radii. Set one end to zero for a cone, with the same profile in the live preview and mesh bake.
- Mirror a shape or group across a world X, Y, or Z plane. Mirror settings are undoable, saved with the recipe, and shared by the ray-marched preview and mesh bake.
- Edit and group up to 16 primitives with ordered Add, Subtract, and Intersect operations and per-operation blending.
- Preview the editable stack with OxyBrush Beta’s adaptive ray marcher. Use the move, rotate, and scale gizmo or enter numeric transforms.
- Save and reopen `.oxyshape` recipes and import saved analytic stacks from Beta `.oxb` projects.
- Bake a GLB in the background for OxyBrush’s **Import mesh as piece…** command.

### Testing and packaging

- Check project round trips and baked mesh topology. Compare the interactive
  and settled previews with five baked models using the [modeling checks](docs/MODELING_CHECKS.md).
- Build Windows Setup and portable ZIP, Linux tarball and Flatpak, and a
  universal macOS DMG with SHA-256 checksums.
- Document the SDF modeling and OxyBrush handoff milestones in
  [RFC 0001](docs/rfcs/0001-companion-editor.md).
