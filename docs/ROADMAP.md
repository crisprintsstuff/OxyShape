# OxyShape roadmap

The development shell establishes the suite's desktop build, tests, and
package rehearsal. [Contributing](../CONTRIBUTING.md)

## First modeling milestone

OxyShape shares Beta’s analytic evaluator, bake engine, and adaptive
ray-marched preview. The editor supports primitive stacks, three levels of
groups, gizmo and numeric transforms, undo and redo, and versioned
`.oxyshape` projects. [Exchange editable stacks](rfcs/0010-editable-brush-project.md)
through `.oxb`, including editable swatches and color-only masks in
SDFM v26. Send a mesh directly to OxyBrush or bake a GLB with vertex colors.
[Modeling and handoff](../README.md#first-modeling-milestone)

Run the [modeling checks](MODELING_CHECKS.md) before the first package
release. Compare interactive and settled redraws with baked meshes for
dense stacks, thin cuts, complex blends and Shell. Record bake time separately.

## Optional Blender bridge

[Enable live sync](../README.md#live-sync) for an existing tandem link.
Send settled edits from Blender and OxyShape and refresh one result
object. [Scheduling and conflict handling](rfcs/0021-blender-live-sync.md)

[Link a source and result](../README.md#tandem-modeling) for repeated
updates. Edit existing shape, cutter and group parameters in Blender.
Keep the full recipe in OxyShape. [Tandem modeling](rfcs/0020-blender-tandem.md)

[Exchange a mesh copy](../README.md#blender-bridge) in either direction.
Keep the original Blender object and OxyShape stack open. Use the returned
mesh as a fixed base for new SDF edits. [Local transport and limits](rfcs/0019-blender-bridge.md)

## Transform gizmo

[Edit a group pivot](../README.md#edit-a-group-pivot) to set the origin
for rotation and scaling while keeping the members in place.
[Placement and persistence](rfcs/0031-group-pivots.md)

[Grid and snapping](../README.md#grid-and-snapping) provides a
view-aware floor, fixed planes and adjustable gizmo increments.
[Pivot and local-axis behavior](rfcs/0029-grid-snap.md)

[Move on a plane](../README.md#move-on-a-plane) using XY, XZ and YZ
handles in world or local axes. [Plane drag behavior](rfcs/0005-plane-moves.md)

[Scale by a number](../README.md#scale-by-a-number) in the inspector.
Use independent local X, Y and Z scale for shapes and group members,
uniform scale for groups and one-time multipliers for base dimensions.
[Numeric scaling](rfcs/0006-numeric-scale.md)

## Symmetry

[Mirror or repeat an operand](../README.md#symmetry) around a world
axis. Adjust the mirror seam separately from the Boolean blend.
Show symmetry guides and center pivots on the mirror plane.
[Symmetry workflow](rfcs/0009-symmetry.md)

## Linear arrays

[Repeat along a line](../README.md#linear-arrays) in world or local axes.
Edit the same modifier in both apps with [SDFM v27](rfcs/0014-linear-arrays.md#editable-oxybrush-exchange)
or explicitly convert it to independent copies.

## Cutter visibility

[Show cutter outlines](../README.md#cutter-outlines) for the selection
or the whole stack, including group members and mirrored copies.
[Outline behavior](rfcs/0004-cutter-outlines.md)

## Viewport performance

[Viewport quality](../README.md#viewport-quality) controls the display
resolution, ambient occlusion and the detail used while navigating and editing.
[Sampled previews](rfcs/0015-sampled-preview.md) reuse fields for color
edits, update changed surface regions and refine the mesh after modeling drags.
[Preview settings](rfcs/0003-viewport-resolution.md) · [Modeling checks](MODELING_CHECKS.md)

## Viewport tools

[Blend Boolean colors](../README.md#blend-boolean-colors) continuously
across smooth and chamfer joins or keep legacy colors. Exchange the
setting with OxyBrush through [SDFM v32](rfcs/0037-boolean-colors.md).

[Choose a bake quality](../README.md#choose-a-bake-quality) or adjust
resolution and adaptive detail separately. Review edge and triangle
warnings in the preview before exporting.
[Bake quality and mesh health](rfcs/0035-bake-quality-and-health.md)

[Inspect the baked mesh](../README.md#inspect-the-baked-mesh) before
export. Compare the colored surface, wireframe, triangle and vertex
counts and world dimensions at the chosen bake settings.
[Baked mesh preview](rfcs/0034-baked-mesh-preview.md)

[Smooth the baked mesh](../README.md#smooth-the-baked-mesh) and keep
the pass count editable in OxyShape and OxyBrush.
[Bake settings and exchange](rfcs/0036-mesh-smoothing.md)

[Measure in the viewport](../README.md#measure-in-the-viewport) with a
two-point ruler, live source dimensions and center distances.
[Surface and grid measurements](rfcs/0030-measurements.md)

[Select in the viewport](../README.md#select-in-the-viewport) using
surface and cutter outline hits. Hover to find the stack row, select
a member or its whole group, and frame the selection.
[Picking and visibility](rfcs/0022-viewport-selection.md)

[Isolate and lock rows](../README.md#isolate-and-lock-rows) to inspect
a cutter or protect a group while editing its neighbors.
[Viewport isolation and edit locks](rfcs/0027-isolation-locks.md)

[Standard views](../README.md#standard-views) align the camera with an
axis or show an isometric view. Toggle perspective and orthographic
projection without losing the current framing at the target.
[Camera controls](rfcs/0016-standard-views.md)

[Reference images](../README.md#reference-images) align drawings with
individual orthographic views. Position, resize, fade and lock each
image while modeling. [Placement and file format](rfcs/0018-reference-images.md)

## Stack editing

[Select several rows](../README.md#edit-several-rows-together) across
groups, transform them together and apply stack commands in one undo
step. [Selection and shared pivots](rfcs/0025-multi-selection.md)

[Align to the active object](../README.md#align-to-the-active-object)
to match a specific shape or group's low edge, center or high edge.
[Reference selection](rfcs/0028-align-distribute.md#active-object)

[Align and distribute](../README.md#align-and-distribute) selected
shapes and groups along world axes, including members under different
parent transforms. Space centers evenly, equalize edge gaps between
fixed ends or enter an exact gap in model units.
[Source bounds](rfcs/0028-align-distribute.md) · [Edge spacing](rfcs/0032-edge-spacing.md)

[Organize the stack](../README.md#organize-the-stack) with selection-relative
insertion, drag reordering, drag grouping, and moving members back to the
parent stack. Collapse groups to see more rows and use the operation
labels to locate cutters and color masks.
[Stack editing decisions](rfcs/0002-stack-editing.md)

[Nest groups](rfcs/0024-nested-groups.md) up to three levels deep, edit
subgroups in place and exchange them with OxyBrush through SDFM v29.

[Find in stack](../README.md#find-in-stack) searches names, group paths,
types and operations, even inside folded groups.
[Search behavior](rfcs/0026-stack-search.md)

[Rename shapes, groups and members](rfcs/0023-stack-names.md) to identify
parts in the stack. Custom names are saved in native projects.

[Duplicate](rfcs/0013-duplicate.md) a shape, group or member in place,
then move the selected copy.

[Large stacks](rfcs/0017-large-stacks.md) support up to 64 expanded
primitive slots. Exchange stacks above 16 slots with OxyBrush using
SDFM v28.

## Push

Use [Push](../README.md#push) to keep an insert in a socket with an
adjustable gap. Older projects retain their empty clearance cuts.
[Push compatibility and shared engine requirements](rfcs/0007-push-compatibility.md)

## Spline editing

[Select numbered points](../README.md#edit-a-spline) in the viewport,
insert along the curve, extend its end and adjust the radius at each
point. [Spline controls](rfcs/0008-spline-controls.md)

## After the first handoff

- [Converted mesh sources](rfcs/0011-converted-mesh-source.md) and
  [volume strokes](rfcs/0012-volume-strokes.md) survive editable exchange
  and use a sampled mesh preview with incremental GPU updates.

- Primitive profiles include cylinder taper, box and straight-cylinder
  fillets and chamfers, smooth or chamfered Boolean blends, and editable
  spline sweeps. Shapes and groups can mirror across world X, Y, and Z planes.
- Set colors per shape or group, paint with color-only operands, and bake GLB vertex colors.
- Shapes and groups can [emboss or engrave](../README.md#emboss-and-engrave)
  a surface with a height or depth in model units. Set the
  [top or floor edge](rfcs/0033-relief-edges.md) independently of the base or rim.
- [Clearance cut](../README.md#clearance-cut) leaves an empty socket around a shape or group.
- [Shell](../README.md#shell) hollows the preceding result with a wall thickness in model units.
- List OxyShape in OxyStudio after a tested prerelease is available.

The workflow and compatibility decisions are in the
[companion editor RFC](rfcs/0001-companion-editor.md).
