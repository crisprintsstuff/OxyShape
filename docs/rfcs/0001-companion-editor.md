# RFC 0001 · OxyShape as an OxyBrush companion

**Status** · First editable modeling milestone implemented

## Product boundary

Build OxyShape as a standalone desktop editor for editable signed distance
field models. Give it a large viewport, an ordered shape stack, and an
inspector for the selected shape or group. Follow the suite's native menus,
navigation, shortcuts, and panel conventions. Give OxyBrush a clear handoff
for polygonal sculpting, remeshing, and paint. [Suite design guide](../DESIGN.md)

Use one transform gizmo with distinct move, rotate, and scale handles.
Keep numeric fields, local and world axes, snapping, and Escape to cancel
a gesture. Reordering a shape or group changes the result immediately
and takes one undo step. A group evaluates its own stack before its
operation is applied at the group's position in the parent stack.

## Share the engine

OxyBrush Beta already has Sphere, Box, Cylinder, Capsule, and Rounded Box,
editable transforms, reorder and enable controls, and one-level groups.
Its GPU preview covers analytic primitive stacks. Converted meshes and
volume brush strokes use the sampled mesh preview.

Share the primitive and group types from `oxy-mesh`, evaluation and meshing
from `oxy-vdb`, and analytic preview from `oxy-render`. Keep OxyShape's
document and selection state in its desktop app. Extract shared entry
points in OxyBrush Beta where desktop state and evaluation are tied
together, then pin compatible crate revisions. The first milestone pinned the engine and
I/O crates to Beta revision `76ac5fd`. Operand mirrors use the shared
engine API added at `fb48bb9`. Check each shape and
operation against CPU evaluation, the GPU preview, and a mesh bake.
[OxyBrush SDF modeling RFC](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/main/docs/rfcs/0082-sdf-modeling.md)

Start with adaptive tracing during motion and full quality after it stops.
Track frame time, redraw latency, and memory with small and large stacks,
thin cuts, and overlapping blends. Benchmark the bake separately. Add
direct rendering of edited volume tiles after the analytic and sampled
paths agree on shared test cases.

## Projects and handoff

Store the ordered recipe as the authoritative model in a versioned OxyShape
project. Save shapes, groups, transforms, operations, enable state, and
bake preferences. Save atomically and verify that earlier projects reopen.

Import an existing recipe from a Beta `.oxb` piece. If the sculpted surface
has diverged from the recipe, let the artist choose the saved recipe. Copy it into a new OxyShape project and
preserve the original OxyBrush project. [Converted mesh sources](0011-converted-mesh-source.md)
and [volume strokes](0012-volume-strokes.md) use a sampled preview. For the first handoff,
bake to a mesh format OxyBrush already imports, such as GLB.

**Send to OxyBrush** takes a snapshot of the current recipe and uses the
same background bake as GLB export. The user chooses the local OxyBrush
application, either in a file picker or through `OXYBRUSH_PATH`. Launch it
directly with `--link` and the manifest path as separate arguments. A
project cannot choose an executable or supply a filesystem path.

Use the existing MIT or Apache-2.0 licensed `oxy-io` bridge format and
ordered OBJ writer. Each send creates a unique temporary folder. Write
`mesh.obj` in world coordinates, then atomically publish a version 1
`bridge.oxylink.json` with one object, the default identity matrix and
return paths inside the folder. Remove the staging folder on failure.
Keep it after launch because the launcher can exit before a running
window reads the request. A fresh manifest path also lets OxyBrush open
a new snapshot instead of focusing a previously linked tab.

This is a one-way geometry handoff. The receiver's OBJ reader omits
vertex colors. Keep GLB export for color and sandboxed installations.
OxyShape never applies returned polygon edits to an analytic recipe.
Keep existing editable SDF projects readable and
bakeable in OxyBrush through the transition.
[OxyBrush bridge RFC](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/main/docs/rfcs/0010-blender-bridge.md)

## Feature order

1. **Editable modeling and handoff.** Port the current primitives, stack,
   and groups. Add the unified gizmo, project round trip, and bake export.
   Compare both apps on order, transforms, group Booleans, and model scale.
2. **Symmetry and profiles.** Mirror a shape, group member, or entire group
   across a world-origin X, Y, or Z plane. The editable original and its
   reflection form one operand before Add, Subtract, or Intersect and its
   blend are applied. A mirrored group keeps its internal cuts. Store
   mirror settings in version 2 projects. Version 1 projects open with
   mirrors off, and projects without symmetry can still save as version 1.
   Cylinders expose independent top and bottom radii along local Y. A zero
   radius makes that end a cone tip. Tapered primitives save in version 3
   projects. Straight cylinders keep their existing encoding when both radii
   are equal.
   Box edges and straight-cylinder rims support sharp, fillet, and chamfer
   profiles. A fillet size is its radius. A chamfer size is the setback along
   each adjoining face or rim. Both stay within the primitive's outer
   dimensions. Chamfered boxes and profiled cylinders save in version 4.
   Add, Subtract, and Intersect can use a smooth or chamfered blend at the
   Boolean boundary. The chamfer profile uses a flat transition, with the
   width setting the setback at a right-angle join. A zero width gives
   the hard Boolean. Save chamfer blend selections in version 5 projects
   and default earlier recipes to Smooth.
3. **Splines and color.** A continuous round sweep interpolates two to eight
   local control points. Edit them in the viewport or inspector and set one
   sweep radius. Version 6 projects store the points and radius. The live
   preview and bake evaluate the same sampled centerline. Give shapes an
   adjustable color with defined stack and group precedence. A color-only
   operation colors the existing surface inside its operand. Use the same
   color computation in the viewport and bake it to vertex colors for export.
   Version 7 stores optional sRGB swatches and color-only flags. Geometry
   operations resolve colors in stack order, including on cut faces.
   A group keeps its members' colors unless its own swatch overrides them.
   A color-only operand updates preceding colors inside its field and leaves
   the solid intact. Its falloff is a smooth band around the mask boundary.
   The preview and bake share linear RGB blend rules. Baked color boundaries
   follow the vertex density of the exported mesh.
4. **Volume operations.** Emboss and Engrave raise or cut the preceding
   surface within a primitive or group. The inspector starts at 0.1 model
   units and preserves the distance when switching between the two modes.
   Zero leaves geometry unchanged. A group applies its outer cap once in
   model units after transforming its members. Its scale affects each
   member's local relief distance.

   Version 8 projects store the operation as `{"emboss":{"height":0.1}}`
   or `{"engrave":{"depth":0.1}}`. Existing Boolean names and project
   versions remain unchanged for recipes without relief. The shared
   [OxyBrush analytic operations](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a4ce31c5431f5e14134796f29380836411f6753d/docs/rfcs/0082-sdf-modeling.md#analytic-emboss-and-engrave-for-oxyshape)
   (MIT or Apache-2.0) provide SDFM v19 import, bounds, preview and bake.

   Push subtracts the operand with an outward offset. The inspector starts
   at 0.1 model units of clearance. Zero gives the same cut as Subtract.
   The offset applies once to the combined group, after the group transform.
   A member's own clearance scales with the group. Blend controls the join
   independently of clearance.

   Version 9 projects store `{"push":{"clearance":0.1}}` on a primitive,
   group or member. Even zero clearance preserves the selected operation.
   Recipes without Push keep their existing version requirements. The
   [shared Push operation](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/10892fa955ae13d0825e84c402693b47ef1ccc21/docs/rfcs/0082-sdf-modeling.md#analytic-push-for-oxyshape)
   provides preview, baking and editable SDFM v20 import.

   Shell hollows the preceding result inward. **Add shell** inserts a
   separate step immediately after the selected row, preserving the
   existing shape and all later cuts. Selecting a member keeps the new
   step within its group. Selecting a group places the step after it.
   The inspector starts at a wall thickness of 0.1 model units. Shell
   has no independent position, rotation, scale or mirror plane.

   A cut before Shell gets a wall along its surface. A cut after Shell
   opens the cavity. The step supports enable, reorder, delete and undo.
   Zero thickness leaves the solid intact. The group scale applies to
   member thickness. A group's own Shell operates on the preceding field
   in model units. Its carrier shape and blend do not affect the wall.
   Version 10 stores `{"shell":{"thickness":0.1}}` even when disabled.
   Older recipes keep their existing minimum version. The
   [shared Shell operation](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/docs/rfcs/0082-sdf-modeling.md#analytic-shell-for-oxyshape)
   provides preview, baking and editable SDFM v21 import.

## First milestone verification

- Reorder a subtractive shape, then undo.
- Transform a group containing a subtractive member.
- Save and reopen the model, then compare the settled preview and bake.
- Import a Beta recipe and open the baked mesh in OxyBrush. Check scale,
  orientation, and the original project.
- Rehearse the suite packages and exercise the desktop window on Windows,
  macOS, and Linux before the first installable build.
