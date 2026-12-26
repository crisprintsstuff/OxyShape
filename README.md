# OxyShape

OxyShape is a standalone signed distance field (SDF) modeling companion to
OxyBrush. Build models from editable primitive stacks and groups, refine the
silhouette in a live viewport, then [edit the stack in OxyBrush](#edit-a-stack-in-both-apps)
or bake a mesh for sculpting.

## Testing the alpha

Download **0.1.0-alpha.10** from [Releases](https://github.com/crisprintsstuff/OxyShape/releases).
The [release notes](https://github.com/crisprintsstuff/OxyShape/blob/main/docs/releases/v0.1.0-alpha.10.md)
include installation steps and a short exercise with the starter model.

[Space parts by their edges](#align-and-distribute) with **Equal gaps**
or enter a **Gap** in model units. To keep one part fixed while aligning
the others, select it last and choose
**[Align to → Active](#align-to-the-active-object)**.
On a raised pad or recess, [round or chamfer the top or floor](#emboss-and-engrave)
independently of the base or rim.

For nested [tandem modeling](#tandem-modeling), reinstall the optional
**OxyShape Bridge 1.3.0** add-on from **File → Blender bridge…**.

**Use File → Save as… to keep a copy for older builds.** Save a copy
before switching to [Continuous colors](#blend-boolean-colors) (v24),
enabling [mesh smoothing](#smooth-the-baked-mesh) (v23),
adding a [top or floor edge](#emboss-and-engrave) (v22),
nesting groups (v21) or [naming rows](#organize-the-stack) (v20).
For alpha.10 and earlier, choose **Color blending → Legacy** and set
**Smoothing** to **Off** before saving.
For alpha.9 and alpha.8, turn off **Top edge** and **Floor edge** on
all shapes and groups before saving. A width of zero still stores the
setting. For alpha.7, also move subgroups out to the top level and clear
custom names before saving. Moving a subgroup can change the Boolean
result. Alpha.5 and earlier also require 16 slots or fewer and no
embedded references.

[Editable OxyBrush exchange](#edit-a-stack-in-both-apps) requires SDFM
v32 for Continuous colors, v31 for smoothing, v30 for top or floor
edges, v29 for nested groups, v28 for stacks
above 16 slots or v27 for linear arrays. Use a build that supports the
highest required version. Reference images and custom stack names stay
in the native project.

## First modeling milestone

1. Launch OxyShape to try a rounded box with a cylinder cut. Choose **File → New** for an empty stack.
2. Use **Add shape** for a Sphere, Box, Cylinder, Capsule, Rounded box, or Spline. [Click a surface](#select-in-the-viewport) or select a row to edit its dimensions, transform, Boolean operation, and blend. The stack evaluates from top to bottom. Use the checkbox to disable a shape. See [Organize the stack](#organize-the-stack) for insertion, reordering, and grouping.
3. Drag an arrow’s shaft or tip to move along one axis, a [plane handle](#move-on-a-plane) to move along two, an arc to rotate, or an outer square to scale. Groups scale uniformly. **View → Local gizmo axes** switches move and rotation to local coordinates. Scale uses the shape’s axes. Hold **Shift** to [snap during a drag](#grid-and-snapping) or press **Escape** to cancel. Use [Local scale](#scale-by-a-number) in the inspector for precise resizing.
4. Choose **File → Save** to keep the editable recipe in a `.oxyshape` project. To copy a saved SDF recipe from OxyBrush Beta, choose **File → Import OxyBrush recipe…** and select a piece. OxyShape reads the saved stack and warns about later sculpt or vertex paint edits. See [converted meshes](#edit-a-converted-mesh) for recipes that start with a mesh.
5. Set the resolution in **Mesh bake**, [inspect the surface](#inspect-the-baked-mesh) and choose **Bake GLB…**. In OxyBrush, choose **File → Import mesh as piece…** and open the GLB. The `.oxyshape` project remains editable for later bakes. If OxyBrush reports scaling the GLB to match a scene with very different units, undo the scale adjustment once to keep the baked size.

### Blend Boolean colors

Use **Color blending** above **Mesh bake** to change how colors meet
across the whole stack. To compare the modes, give two overlapping shapes
different colors and increase the second shape's **Blend** above zero.
Switch between **Smooth** and **Chamfer** and watch the join.

| Legacy | Continuous |
| --- | --- |
| ![Legacy colors with a flat mix on the chamfer](docs/images/boolean-colors-legacy.png) | ![Continuous colors across the same chamfer](docs/images/boolean-colors-continuous.png) |

- **Continuous** eases colors across smooth and chamfer joins. New
  documents start here, including the starter model.
- **Legacy** preserves the original smooth blend and the 50/50 mix
  across chamfers. Older projects and older editable OxyBrush recipes
  open in this mode.

Switching modes is undoable. The shape, hard boundaries, explicit group
colors and **Color only** mask falloff stay the same. If a narrow
transition looks uneven in **Baked preview**, try a higher resolution
to give the mesh more vertices to carry the colors.

Continuous requires native project v24 and OxyBrush SDFM v32 even
before adding swatches. Choose Legacy to save using the earliest version
needed by the other settings. Check the colors before sharing that copy.

### Choose a bake quality

Use **Mesh bake → Quality** to set resolution and adaptive detail together.

| Quality | Resolution | Adaptive detail | Suggested use |
| --- | ---: | --- | --- |
| Draft | 64 | On | Quick checks with fewer triangles on smooth areas |
| Standard | 128 | Off | New projects and editable OxyBrush exchange |
| High | 256 | Off | Inspect smaller details before export |
| Ultra | 512 | Off | Fine geometry when bake time and memory allow |

Adjust **Resolution** or **Adaptive detail** separately at any time.
**Custom** means the settings differ from all four presets. Undo restores
both values in one step. Editable `.oxb` export requires 128 or lower.

### Inspect the baked mesh

In **Mesh bake**, choose a [quality preset](#choose-a-bake-quality) or
adjust the settings manually, then turn on **Baked preview**. The live
view stays visible until the full stack finishes baking. Use **Wireframe**
to see the polygon edges. Both switches are also in **View**.

![Draft wireframe on an embossed pad with Mesh health expanded](docs/images/baked-mesh.png)

- Check the vertex and triangle counts and the world X × Y × Z size
  in model units. The wireframe hides internal polygon diagonals where
  possible. It is available up to 10 million triangles.
- Expand **Mesh health** to check open edges, non-manifold edges,
  degenerate or duplicate triangles and winding conflicts. A warning
  gives advice for each finding. Adjust the model or resolution and
  preview again to check the result. These checks leave geometry
  untouched and do not measure wall thickness or detect self-intersections.
- Orbit, zoom or use the [ruler](#measure-in-the-viewport) on the baked
  surface. Press **Esc** to leave the ruler, then **Esc** to return
  to live modeling. Turn the preview back on to compare at the same
  camera angle without baking again.
- Changing the stack or bake settings returns you to live modeling.
  Turn the preview on again to inspect the new result. Leave isolation
  and finish pivot editing before previewing the full project.

Previewing keeps the recipe editable and writes no file. Choose **Bake
GLB…** when you're ready to export.

### Smooth the baked mesh

Under **Mesh bake → Smoothing**, try **1** or **2** passes to even out
small bumps on curved surfaces. Turn on **Baked preview** and inspect
the silhouette and the edges of any holes. Change the pass count and
preview again at the same angle. Use up to **4** passes or choose **Off**
to restore the original contour. New and older projects start with **Off**.

Smoothing moves existing vertices. If a curve looks angular or a small
feature is missing, increase **Resolution** first. The live ray-marched
field stays unchanged. Sampled previews for converted meshes and volume
strokes include smoothing at their preview resolution.

The setting is undoable and travels with the project. With smoothing
enabled, save a separate copy for older builds. Native projects require
at least v23 and editable OxyBrush projects require SDFM v31 or later. With **Off**, both
formats use the earliest version required by the remaining features.

### Select in the viewport

Hover over the inside wall of the starter hole. The outline follows the
cylinder and marks its row in **Shapes**. Click the wall to select the
cutter and use its gizmo. Click empty space to clear the selection.

- Click a group member to reveal it in the stack. **Shift-click** selects
  its immediate group. Select an outer header in the stack to work on
  the full assembly. Hovering marks the closest visible header if the
  member is folded away.
- Click a [visible cutter outline](#cutter-outlines) to select a cutter
  even where it sticks out of the model. Try **View → Cutter outlines →
  All** for hidden tools. A copy in an array, mirror or radial pattern
  selects its editable source.
- Press **Shift+F** or choose **View → Frame selection** to fit the
  selection and its copies. **F** still frames the model.
- Drag to orbit as usual. Gizmos, spline controls and unlocked reference
  editing take priority. Selection and framing leave undo history intact.

Use the stack for disabled rows, color-only masks and Shell. Near a
blend, several shapes can contribute to one surface. On converted meshes
and volume strokes, wait for the preview to settle. Picking there is
approximate and only targets nearby editable boundaries.

### Edit several rows together

**Ctrl-click** on Windows or Linux, or **Command-click** on macOS, to
add or remove a row in the stack or viewport. In the viewport, hold
**Shift** as well to toggle the immediate group. In the stack,
**Shift-click** selects a range. Selecting a group replaces selections
inside it. Selecting one of its members replaces the group.

![Two selected subgroups sharing a gizmo](docs/images/multi-selection.png)

- Move with arrows or plane handles. Arcs rotate around the average of
  the selected pivots. Outer squares scale the spacing between pivots
  and each operand uniformly. Local axes follow the last selected row.
  Deselect Shell steps to use the gizmo.
- **Duplicate** selects the new copies so you can move them immediately.
  **Enable**, **Disable** and **Delete** apply to all selected rows.
  Each command or drag takes one undo step.
- **Group selected** gathers siblings at the first selected row in stack
  order. Skipping rows can change the order of Boolean operations.
- Click one row to edit its properties or drag it in the stack.
  **Clear** or a click on empty viewport space deselects everything.

Array spacing stays in model units. Rotating a stretched sphere or a
sphere with a local array uses an equivalent zero-length capsule to
store its orientation. [Transform details](docs/rfcs/0025-multi-selection.md)

### Align and distribute

[Select two or more rows](#edit-several-rows-together) and use **Align &
distribute** below the stack. Each row of buttons works on one world
axis, even when the gizmo is set to local axes.

- **Min** lines up the low edges at the selection's lowest edge.
  **Max** lines up the high edges at its highest edge.
- **Center** moves each center to the midpoint of the selection bounds.
- **Distribute** spaces three or more centers evenly between the two
  outermost centers. Those two stay put. Parts of different sizes can
  have different gaps.

For example, select four mounts, click **Center** on Y to line them up
and **Distribute** on X to space them along a rail. Each click takes
one undo step.

![Four nested mounts centered on Y and distributed on X](docs/images/align-distribute.png)

For parts of different widths, use the two rows below the alignment
buttons. Each axis button applies one undoable edit.

- **Equal gaps** needs at least three rows. Choose **X**, **Y** or **Z**
  to leave the two end objects in place and equalize the space between
  adjacent edges. If the parts won't fit, nothing moves.
- **Gap** works with two or more rows. Enter a distance in model units,
  press **Enter**, then click an axis beside the value. The object with
  the lowest center on that axis stays put. The rest line up toward the
  positive end of the axis to make the requested gaps. Use **0** to
  make neighboring bounds touch.

For example, select four mounts on a rail and enter `0.375` in **Gap**.
Click **X** beside the value to leave 0.375 units between each pair of
mounts. The final mount can move. To keep the rail's endpoints fixed,
use **X** beside **Equal gaps** instead.

![Four mounts of different widths spaced 0.375 units apart](docs/images/edge-spacing.png)

OxyShape measures the source shapes before arrays, symmetry and Boolean
operations. Copies follow their source. A group moves as one unit and
includes its enabled shapes, cutters and color masks in its bounds.
Deselect locked or disabled rows and individual Shell steps before
arranging the selection. [How bounds work](docs/rfcs/0028-align-distribute.md)
· [Spacing rules](docs/rfcs/0032-edge-spacing.md)

### Align to the active object

To line up parts with a specific mount, select the parts first. **Ctrl-click**
the mount last on Windows or Linux, or **Command-click** it on macOS.
An orange line marks the active row in the stack.

1. In **Align & distribute**, choose **Align to → Active**. Check the
   reference name and row path. For example, `1.2` is the second member
   of the first group in the stack.
2. Click **Min**, **Center** or **Max** on X, Y or Z. The other rows line
   up with that edge or center of the reference's world bounds. The
   reference stays in place, even with an offset pivot.
3. Choose **Selection** to return to the combined bounds. **Distribute**,
   **Equal gaps** and **Gap** keep their usual spacing rules in both modes.

![Aligning four groups to the upper Y edge of Mount B](docs/images/align-active.png)

### Scale by a number

Select the starter cylinder. In **Local scale**, set **X** to `1.5`,
**Y** to `0.8` and **Z** to `0.6` to make an elliptical cut. The outer
gizmo squares edit the same values. Each factor ranges from 0.05× to 20×
and acts along the shape's own axis before rotation. **Reset** restores
all three to 1× without changing the original dimensions.

**Resize dimensions** contains the one-time **Scale by** multipliers.
For example, entering `1.25` in **All** enlarges the base dimensions
and edge widths by 25% while keeping the local scale. These multipliers
return to 1× after each edit. **XZ** keeps cylinder end radii in proportion.
Press **Escape** to cancel an edit or use **Edit → Undo** to reverse it.

A group header has a single uniform **Scale** around its pivot. Select a
member to edit its local X, Y and Z separately. A stretched sphere can
inherit rotation from its group. Moving it out of a rotated group preserves
its orientation as a capsule with zero straight length.

Projects with local scale factors other than 1× require version 11 or later.
OxyShape also reads local scale from OxyBrush SDFM v22 recipes. Older
files open with all factors at 1×.

### Find in stack

Choose **Find** beside **Shapes**, use **Edit → Find in stack…** or press
**Ctrl+F** (**Command+F** on macOS). Search by row name, parent group,
shape type or operation. Combine terms in any order. For example,
`rear subtract` finds subtractive operands in a group named Rear.
Try `disabled` to locate switched-off rows or `array` to find patterns.

![Two matching cutters inside a folded assembly](docs/images/stack-search.png)

Click a result or browse with **↑** and **↓** and press **Enter**.
Hold **Ctrl** (**Command** on macOS) while clicking or pressing **Enter**
to [toggle that row in the selection](#edit-several-rows-together).
OxyShape opens the selected row's parent groups and scrolls to it.
Press **Shift+F** to frame visible geometry. **Escape** cancels without
changing selection or folds. Each array source appears once.

### Isolate and lock rows

Select one or more shapes or groups and press **I**, click **Isolate**
below the stack or choose **View → Isolate selection**. Select a cutter
or color mask to see its volume as a solid. Select the whole group to
see the cuts and blends inside it. Use [Find](#find-in-stack) to switch
the isolated view to another row. Press **I** again or click **Show all**
to return to the full model.

![Isolated Front group with its cut intact and its members locked](docs/images/isolate-lock.png)

**Lock** protects the selected rows from edits. A group lock covers its
members. A locked member also prevents changing the parent group, but
you can still work on its siblings. Select the orange padlock row and
click **Unlock**, or use **Unlock all**. Locked rows remain selectable
for inspection and framing.

Isolation hides the converted mesh base and volume strokes. Clearing
the selection or selecting only disabled rows or Shell steps ends it.
Saves, bakes and exports always use the full project. Both controls
reset when you open a project and leave undo history intact. Unlock
all rows before pulling stack edits from Blender.

### Organize the stack

- Double-click a shape, group or member in the stack to rename it.
  You can also select it and press **F2** or choose **Edit → Rename…**.
  Enter a single line of up to 64 characters. Press **Enter** to apply
  or **Escape** to cancel. Clear the field and press **Enter** to restore
  the automatic label. Each rename is one undo step.
- Names follow rows through moves and grouping. Duplicates start with the
  same name and can be renamed independently. Hover over a shortened
  label to read the full name.
- Click the triangle beside a group to hide or show its members in the
  stack. With two or more groups, use **Collapse all** or **Expand all**.
  The checkbox still controls whether the group contributes to the model.
- Collapsing the group containing the selected member selects its header.
  Adding a member or restoring a member selection opens its group.
  Groups start expanded when you open a project.
- Read a shape's operation beside its name. The number on a group counts
  member rows, including disabled rows. An array occupies one row even
  when it uses several shape slots.
- **Add shape** inserts directly below the selected shape. Selecting a group
  member keeps the new shape in that group. Select the group header to
  append to the group.
- Select a shape, member or group and choose **Edit → Duplicate** or
  **Duplicate** below the stack. Press **Ctrl+D** on Windows or Linux
  and **Command+D** on macOS. The selected copy starts in the same place
  directly below the original. Drag its gizmo or edit **Position** to
  move it. One undo removes the entire copy, including any children.
- Drag a row by its name or grip. Release at the orange line to move a
  shape, group, or Shell step within the same parent. You can
  also use **Move up** and **Move down**.
- Select the first of two adjacent rows and click **Group with next**,
  or drag one onto the center of the other when **Group** appears.
  Both rows must share a parent. The pair keeps its original order.
  For example, dragging the starter cylinder onto the rounded box keeps
  the cylinder as a cutter.
- Build up to **three group levels** including the outermost group.
  Group two shapes, duplicate the group and move the copy. Select the
  first group and choose **Group with next**. You can now move the pair
  together or expand either group to adjust its cutter. A group's
  Boolean operation applies its combined result to earlier rows at the
  same level.
- Select a shape or subgroup and choose **Move out of group** to move
  up one level, immediately after its parent. It keeps its world transform
  and its own settings. Parent operations, arrays, color overrides and
  symmetry stay with the parent. Moving the last member replaces the
  empty group with that member.

![Two groups with independently positioned cutters inside a bracket](docs/images/nested-groups.png)

Press **Escape** to cancel a drag. **Edit → Undo** reverses a completed
move or group in one step. Changing the order or grouping can change
which solid a cut or Shell affects.

### Edit a stack in both apps

1. Save your `.oxyshape` project. In **Mesh bake**, choose a resolution
   of 128 or lower. Choose **File → Export editable OxyBrush project…**
   and give the new `.oxb` a unique filename. You can keep editing while
   OxyShape exports a snapshot. Export leaves your working file and its
   unsaved changes alone.
2. Open the `.oxb` in OxyBrush. With the exported piece selected, choose
   **Tools → SDF modeling…**. Edit the stack, choose **Update model**,
   then save the OxyBrush project. Use a build that supports the recipe.
   Symmetry requires SDFM v25 or later. Editable colors and **Color only**
   masks require SDFM v26 or later. Editable [linear arrays](#linear-arrays)
   require SDFM v27 or later. Stacks with more than 16 expanded shape
   slots require SDFM v28 or later. Nested groups require v29 or later.
   Independent [top and floor edges](#emboss-and-engrave) require v30 or later.
   [Mesh smoothing](#smooth-the-baked-mesh) requires v31 or later.
   [Continuous colors](#blend-boolean-colors) require v32 or later.
3. In OxyShape, choose **File → Import OxyBrush recipe…**, open the
   saved `.oxb` and select the piece. Save the returned stack as a new
   `.oxyshape` project. If you see a warning, importing the saved recipe
   leaves later sculpt and vertex paint edits in OxyBrush.

Each export creates a single-piece project. It cannot replace an existing
scene. Import copies one saved stack, including its converted mesh
source and [volume strokes](#keep-volume-strokes) when present.

**Color** swatches and **Color only** masks travel with each shape,
member and group, including disabled rows. To try it, select the starter
cylinder, choose **Color only** and pick a swatch. The cylinder paints
the box where it used to cut a hole. After the round trip, select the
cylinder and adjust **Color falloff**. Use **Bake GLB…** if you only
need a mesh with vertex colors.

### Edit a converted mesh

1. In OxyBrush, select a closed mesh, choose **Tools → Convert mesh to
   SDF…**, choose **Save model** and save the `.oxb` project.
2. In OxyShape, choose **File → Import OxyBrush recipe…** and select
   the piece marked **Converted mesh**. Press **F** to frame it.
3. Choose **Add shape → Sphere**. The first shape starts at the top
   center of the source bounds. Choose **Subtract** to cut a recess.
   Use **Edit → Undo** to restore the sphere or delete it to see the base alone.
4. Save as a new `.oxyshape` project or export an editable `.oxb`.
   Both files keep the original mesh and the stack above it. The fixed
   base uses none of the 64 shape slots. You can also bake it on its own.

Converted meshes without strokes or arrays use **project v15**. Alpha.4 and
earlier cannot open them. The source can have up to 250,000 vertices and
250,000 triangles. The viewport samples the result in the background
at the selected bake resolution up to 128. A finer GLB bake can reveal
details missing from this preview. Ordinary mesh pieces without a saved
SDF recipe cannot be imported this way.

### Keep volume strokes

Import a saved OxyBrush SDF recipe and expand **Volume strokes** below
the shapes to see the strokes in replay order. A recipe can start with
a converted mesh, editable shapes or just an additive stroke. Press **F**
to frame it. Strokes use none of the 64 shape slots.

When you move a shape, strokes stay at their original positions. OxyShape
replays them after the whole stack, so a carve can cut a newly added
shape. Mask strokes affect the strokes that follow. The viewport samples
the result at the bake resolution up to 128.

Strokes use **project v16** or **v17** with [arrays](#linear-arrays). Alpha.4
and earlier cannot open these files. To edit strokes, choose **File →
Export editable OxyBrush project…** and open the new file in OxyBrush.
A GLB or **Send to OxyBrush** carries only the resulting mesh.

### Send to OxyBrush

Choose **File → Send to OxyBrush** or **Send to OxyBrush** in **Mesh bake**.
On first use, select your trusted OxyBrush application (on Linux, the
`oxybrush` binary, on Windows, `oxybrush.exe` or `oxybrush-beta.exe`, and
on macOS, `OxyBrush.app`). OxyShape remembers the choice for this session.
You can also set `OXYBRUSH_PATH` to the absolute application path before launch.

Each send bakes the current edits at the selected resolution and asks
OxyBrush to open a new mesh through its local bridge. Save your sculpt as
an OxyBrush project. The link is one-way. **Send back** does not update
the editable OxyShape recipe.

The bridge carries geometry only. Use **Bake GLB…** to keep vertex colors
or to transfer files between sandboxed apps such as Flatpaks. Each successful
launch leaves a separate `oxyshape-*` folder in the system temporary directory
so an existing window can read it. You can remove that folder after closing
the linked document.

### Blender bridge

Use [tandem modeling](#tandem-modeling) to update a linked result or
exchange independent copies with Blender 4.2 or later. Both workflows
use the same optional add-on and a private local folder.

1. In OxyShape choose **File → Blender bridge… → Save Blender add-on…**.
   Keep the filename `oxyshape_bridge.py`. In Blender go to **Edit →
   Preferences → Add-ons**, open the top-right menu, choose **Install
   from Disk…** and enable **OxyShape Bridge**. For nested groups, install
   add-on **1.3.0** from this build. If upgrading, save the script in a fresh
   folder and reinstall it in Blender.
2. In Blender's 3D Viewport press **N** and open **OxyShape**. Choose the
   same private folder here and in OxyShape. Choose it again after restarting.
   Use one private folder per pair. Wait for each send to finish.

#### Tandem modeling

Follow the manual steps below or turn on [live sync](#live-sync) after
the first pull.

1. In Blender Object Mode choose **Link active mesh** to use the active
   mesh and its modifiers as a base. Start with **File → New** in OxyShape
   for a clean stack. To work on the starter model or an existing OxyShape
   project without replacing its base, choose **Link stack only** instead.
2. In OxyShape choose **File → Blender bridge… → Pull changes**. A mesh
   link replaces the current base and keeps the stack. Add a cutter and
   choose **Publish result**. In Blender choose **Update result**. Hide the
   original if it overlaps the new object.
3. Change the original Blender mesh or select a stack row in the sidebar.
   Try changing a cutter radius or turning it off. The numeric controls
   use OxyShape axes and degrees. Choose **Send changes**, then **Pull
   changes** in OxyShape. The pull is one undoable edit.
4. Repeat **Publish result → Update result**. The same Blender object
   updates with its name, materials and modifiers intact. Do structural
   edits such as grouping and reordering in OxyShape. You can publish
   those changes directly.

Keep mesh edits on the original Blender source. **Keep result as copy**
detaches the generated object for separate editing. The next update makes
a fresh result. If both stacks change, the pull stops. Save a copy before
choosing **Discard stack edits** in Blender to keep OxyShape's version.

Save both files. The `.blend` stores the source and result links, and the
`.oxyshape` project embeds the base and editable recipe. After reopening,
choose the same folder, send changes and pull again. **Disconnect** in
OxyShape and **Unlink** in Blender leave the model and objects intact.
[Link behavior and limits](docs/rfcs/0020-blender-tandem.md)

#### Live sync

1. In Blender choose **Link active mesh** or **Link stack only**. In
   OxyShape choose **Pull changes**. Check the link ID in both apps.
2. In Blender Object Mode choose **Start live sync**. In OxyShape enable
   **Live sync** in **File → Blender bridge…**. You can close the bridge
   panel and continue modeling.
3. Move a cutter in OxyShape, then change its radius in Blender. Changes
   travel automatically after a short pause. Edit the original Blender
   mesh and return to Object Mode to update the base. OxyShape reapplies
   the stack and refreshes the same result object.

Allow time for each bake. Try **Mesh bake → Resolution → 64** for faster
iteration. Restore your preferred resolution for the final result. Keep
both apps running and the OxyShape window visible.

Choose **Stop live sync** in each app to go back to manual updates.
Each switch controls its own app. Undo and redo pause synchronization
locally. If the stack changes in both apps or the generated mesh has
local edits, check the messages before restarting. Use the manual
[conflict and copy controls](#tandem-modeling) to keep the version you
want. Live sync never saves either document. Reconnect and enable it
again after reopening. [Details](docs/rfcs/0021-blender-live-sync.md)

#### Independent copies

Each send replaces the previous copy in that direction. You can remove
`from-blender.oxybridge` and `from-oxyshape.oxybridge` after receiving.

1. **From OxyShape** choose **Send to Blender**. In Blender's Object Mode
   choose **Receive from OxyShape**. A new active object appears at the
   same world position. Baked colors are available as an **OxyShape**
   point color attribute. Hide overlapping originals to inspect the result.
2. **From Blender** select a closed mesh in Object Mode and choose **Send
   to OxyShape**. In OxyShape choose **Receive from Blender**. A new window
   opens with the evaluated mesh as a [fixed base](#edit-a-converted-mesh).
   Add a cutter, save a new `.oxyshape` project and send back to Blender.
   You can start with either app.

An untouched Blender mesh returns with its original geometry when
**Smoothing** is **Off**. Enabling smoothing bakes a new surface at the
chosen resolution, even if the stack contains only the source mesh.

Use up to 250,000 vertices and 250,000 triangles. Reduce **Mesh bake →
Resolution** or Blender modifier detail as needed. One Blender unit equals
one OxyShape unit. World transforms and modifiers are baked into geometry.
Independent copies from Blender carry geometry only. Keep the original for UVs, materials, rigging
and modifiers. Keep the original OxyShape project for its SDF stack.
[Bridge format and checks](docs/rfcs/0019-blender-bridge.md)

### Emboss and Engrave

Select the **Cylinder** in the starter model and choose **Emboss** to raise
a circular pad on the rounded box. Adjust **Emboss height**, then switch
to **Engrave** to cut a recess. **Engrave depth** starts at the height
you just set. Both distances are in model units. Zero leaves the surface
unchanged.

Place the shape or group below the solid in the stack. It must cross the
surface and extend far enough to cover the requested height or depth.
The starter cylinder crosses both faces. Move it up along Y to affect only
the top.

- For **Emboss**, use **Base** where the pad meets the surface. Enable
  **Top edge** to round or bevel the upper edge separately. Try a height
  of 0.2, a Smooth base of 0.04 and a Chamfer top of 0.08.
- For **Engrave**, use **Rim** at the opening and enable **Floor edge**
  where the wall meets the bottom. Switching between the operations keeps
  both profiles and widths.

![A red pad with a chamfered top and a blue recess with a smooth floor](docs/images/relief-edges.png)

Each width is in model units. Zero gives a sharp edge. If the top or floor
width exceeds the height or depth, the inspector shows the effective width
and keeps your entry for later. Scaling a group scales relief inside it.
The group's own height, depth and edge widths stay fixed.

Basic relief requires project v8 or later. Enabling a top or floor edge,
even at zero width, requires project v22 and editable OxyBrush SDFM v30.
Uncheck the edge to remove the setting before saving for an older build.

### Push

Use **Push** to fit an insert into an existing solid. For example, add a
sphere that overlaps a head, choose **Push** and set **Gap** to leave
space around the eye. Use **Color** to give the eye its own color. The
socket keeps the head's color.

Try the starter **Cylinder**. Choose **Push** and set **Gap** to 0.10.
The cylinder stays in the opening. **Blend** rounds or chamfers the
socket rim. At zero gap the solids join without an internal surface.
Increase the gap again to restore the previous blend settings.

| Clearance cut | Push with the same gap |
| --- | --- |
| ![An empty opening](docs/images/push-cut.png) | ![The cylinder stays inside the opening](docs/images/push-insert.png) |

Select a group header to insert its combined shape, including its holes.
The group's own gap stays in model units as you scale it. A member's gap
scales with its parent. Switching between **Push** and **Clearance cut**
keeps the distance. Choose **Edit → Undo** to reverse the switch.

Push requires project version 12 or later, even when disabled. Use **File →
Save as…** to keep an older copy for alpha.2. **Import OxyBrush recipe…**
reads retained inserts from SDFM v23.

### Clearance cut

The original **Push** from alpha.1 and alpha.2 is now **Clearance cut**. It leaves
an empty opening. Existing projects keep their original cuts and settings.

Select the starter **Cylinder** and choose **Clearance cut**. Set
**Clearance** to 0.10 to widen the hole from radius 0.36 to 0.46 without
changing the cylinder. Zero clearance gives the same cut as **Subtract**.
**Blend** controls the shape of the join independently.

On a group, **Clearance cut** applies to the combined shape. Scaling the
group keeps its own clearance fixed in model units. Clearance on a member
scales with the group.

Clearance cuts require project version 9 or later. The saved operation
remains `push`. OxyBrush recipes using the original SDFM v20 operation
also open as editable clearance cuts.

### Shell

Select **Rounded box** in the starter model and click **Add shell**.
The new **Shell** row sits between the box and the cylinder. Adjust
**Wall thickness** to hollow the box inward while keeping its outside
dimensions. The cylinder cuts through the wall so you can see inside.
Set thickness to zero to leave the solid intact.
For thin walls, increase **Resolution** in **Mesh bake** until the mesh
captures both surfaces.

Select **Shell** and click **Move down** to hollow the result after the
cylinder cut instead. The wall now follows the bore, too. Toggle the
checkbox beside **Shell** to compare with the solid.

Select a group to insert Shell after the entire group, or select a member
to insert it inside the group. Scaling a group scales its members' wall
thickness. A Shell after the group keeps its own thickness in model units.
Projects containing Shell require version 10. OxyShape can also import
editable Shell steps from OxyBrush SDFM v21 recipes.

### Edit a spline

Select **Add shape → Spline** to sweep a round solid through two to eight
control points. The numbers in the viewport match the inspector. Click
a number or press **1** through **8** to select a point. Drag it in the
viewport or edit its **Local position**. Press **Escape** to cancel a drag.

Click **+** on the curve to insert a point halfway along that section.
The new point is selected. If the controls are too close to show **+**,
select the earlier point and choose **Insert point** in the inspector.
On the last point, **Extend spline** continues the end of the curve.
**Remove point** leaves at least two points.

**Sweep radius** sets one radius for the whole spline. To make a taper,
select point **4** of a new spline and set **Point radius** to `0.04`.
Select point **1** and set it to `0.32`. The other points keep their
original radii. New points on the curve inherit the interpolated radius.
Extending the end keeps the last radius.

Choose **Make uniform** to apply the selected point's radius everywhere.
Undo restores the individual radii. Per-point radii require project
version 13. Uniform splines still work in version 6 when no other
feature requires a later version. **Import OxyBrush recipe…** reads
editable radius profiles from SDFM v24.

### Modeling controls

Enable **Color** on a shape and open its swatch to set the surface color.
A group swatch overrides the colors of its members. Set an operand to
**Color only** to paint the existing surface inside its volume. Move it
below the shapes it should color. **Color falloff** softens the edge,
and zero gives a hard edge. Colors save with the editable project and
are included in the GLB as vertex colors.

Select a **Cylinder** and edit **Bottom radius** and **Top radius** in the
inspector. Equal radii make a straight cylinder. Unequal radii make a tapered
cylinder, and setting either radius to **0** makes a cone pointing toward
that end. The radii follow local Y when you rotate the shape.

For the join between shapes, select the shape or group that applies the
Boolean. Choose **Blend → Chamfer** for a flat join or **Smooth** for a
rounded join, then set the width in model units. Zero gives a sharp join.
The same controls work with Add, Subtract, and Intersect.

For a box or a straight cylinder, use **Edges → Fillet** for a curved
edge or **Edges → Chamfer** for a flat bevel. Adjust **Fillet radius**
or **Chamfer width** in model units. **Sharp** restores the original edge.
On cylinders, the control applies to both rims. Switch to **Sharp** to
edit the top and bottom radii independently.

### Linear arrays

Choose a shape, group member or group and click **Add linear array**.
Set **Count** to the total including the original. Enter the X, Y and Z
spacing between adjacent copies in model units. Negative values reverse
direction. **World** keeps the step fixed as the source rotates. **Local**
rotates it with the source. Scaling the shape or group leaves the distance
unchanged. Press **F** to frame the result.

The stack shows one row with a multiplier. Each instance acts like a copy
immediately after the preceding one, including its Boolean, blend, color
and [symmetry](#symmetry). Overlaps can change the result. For a circular
pattern, use **Symmetry → Radial**. Each array supports up to **16**
instances including its source. The counter above the stack shows up to
**64 shape slots** after expanding all arrays. A three-member group
repeated four times uses 12 slots. Disabled shapes still count. A disabled
array counts only its source. The separate limit of 192 symmetry
evaluations still applies.

- Uncheck **Linear array** to keep the settings and show only the source.
- **Remove** discards the settings and keeps the source.
- **Make independent** replaces the selected array with separate editable
  rows. One undo restores the modifier. Arrays on members stay editable
  when converting the parent group.

Native **project v17** and editable OxyBrush **SDFM v27** or later preserve
arrays on shapes, groups and group members. **File → Export editable
OxyBrush project…** keeps one source per operand, including disabled
arrays and counts of one. After [editing in OxyBrush](#edit-a-stack-in-both-apps),
import the saved recipe to adjust the same settings in OxyShape.

Older OxyShape builds cannot open v17. For an older OxyBrush build,
use **Make independent** on enabled arrays and **Remove** on disabled
arrays before exporting a separate copy. Undo those edits to keep your
original modifiers. Recipes without arrays keep their earlier format.

### Symmetry

Select a shape, group member or group. Choose **Mirror** or **Radial**
in the inspector, then choose a world axis. **Off** removes symmetry
from that operand. Each copy follows the original. Press **F** to
frame the result.

**Radial** rotates the selection around X, Y or Z through the world
origin. Set **Copies** to the total around a full turn, including the
original. Move the pivot away from the axis to separate the copies.
For example, select the starter cylinder, set **Position X** to 0.55
and set both radii to 0.14. Choose **Radial → Y** and set **Copies**
to 4. Move one cutter and watch all four holes follow.

Each radial operand supports 1–12 copies without using extra stack
slots. The stack has a separate limit of 192 active primitive
evaluations. A four-copy group containing a six-copy member uses 24
evaluations for that member. The inspector limits **Copies** to the
remaining capacity. Reduce repetitions before enabling a group that
would exceed the limit.

**Mirror** reflects across a world plane through the origin. **Center**
moves the selected pivot onto that plane, keeping its other two world
coordinates fixed. Select a group header to center the entire group.
Use **Edit → Undo** to restore the previous position.

Set **Seam** to blend the original with its reflection. Choose **Smooth**
for a rounded join or **Chamfer** for a bevel. Zero keeps the hard mirror.
Seam width is in model units, even inside a scaled group. The separate
**Blend** control joins the result to the preceding field.

**View → Symmetry guides** toggles mirror planes, radial rings and
pivot markers for the session. Cutter outlines show individual copies
before blending. Both overlays stay out of the bake.

Radial copies and blended mirrors require project v14. Before saving a
v14 project, use **File → Save as…** to preserve the original for
older builds. Existing hard mirrors keep their original encoding. **Import
OxyBrush recipe…** reads symmetry from SDFM v25.

### Edit a group pivot

To rotate a door around its hinge, select its group and choose **Edit
pivot**. Move the target to the hinge. The door stays in place. Choose
**Done** and drag a rotation arc to swing the door around the new pivot.
Scaling also uses that point.

![Group pivot centered on the middle bore of a rail](docs/images/group-pivot.png)

- Drag an arrow or plane with the usual [snapping](#grid-and-snapping)
  and local axes, or enter world X, Y and Z even for a nested group.
- **Center on geometry** uses the center of the same source bounds as
  [selection dimensions](#measure-in-the-viewport). Enabled cutters count.
  Generated array and symmetry copies are excluded. **World origin**
  places the pivot at (0, 0, 0).
- Choose **Pick surface** and click a visible surface anywhere on the
  model. Orbit between clicks to reach the other side. Wait for sampled
  previews to settle. A miss leaves the pick active.
- **Esc** cancels a drag or pending pick. Otherwise it finishes editing.
  Undo and redo work on each placement. In normal mode **Position**
  moves the whole group with its pivot.

Select one unlocked group. Unlock protected members first. The pivot
travels with the group in saved projects and editable OxyBrush recipes.

### Measure in the viewport

Press **M** or choose **Measure → Measure two points**. Click a surface,
then move the pointer to preview the distance. Orbit to reach the other
side of a part and click again to finish. The orange line shows the
straight-line distance in model units. X, Y and Z show the signed change
from the first point to the second.

![Two surface points on the starter model with the ruler and dimensions visible](docs/images/measure-ruler.png)

- For a grid endpoint, show the [grid](#grid-and-snapping) with **G**
  and hold **Shift** while clicking. This targets the nearest grid
  intersection on the active plane, even through a part.
- The ruler stays at those world positions as you edit. **M** starts a
  new measurement. **Esc** cancels or clears it. Opening another project
  clears the points.
- Surface measurements follow visible geometry, including Boolean walls
  and generated copies. Wait for sampled previews to settle. A ray can
  miss a thin edge or graze a curved surface, so zoom in for a closer look.

Open **Measure** to toggle either live overlay independently.

- **Selection dimensions** shows the world X, Y and Z size of the
  selected shape, group or combined selection. Drag a gizmo arrow or
  plane to see how far the selection has moved since the drag started.
- **Center distance** draws a blue line between the centers of two
  selected rows' bounds. The offsets run from the first selection to
  the second. This measures center spacing. Use the ruler for a gap
  between surfaces.

![Two nested groups with 3.750 units between their centers](docs/images/measure-centers.png)

Both overlays follow [Align and distribute](#align-and-distribute).
They measure enabled source geometry, including cutters, before Boolean
operations, arrays and symmetry. Deselect disabled rows and Shell steps.
Measurements stay out of history, saved files and exports.

### Grid and snapping

Press **G** to show or hide the grid. Open **Grid & snap** beside the
view selector to change its spacing. **Auto** puts a floor under the
model in orbit and faces the grid toward you in the six axis views.
Choose **XZ**, **XY** or **YZ** to fix the plane and set its offset.

![Grid and snap settings with a quarter-unit grid](docs/images/grid-snap.png)

- Hold **Shift** during a gizmo drag to snap. The starting increments
  are **0.1** units, **15°** and **10%** of the starting scale.
  Click a value to type a new step.
- Turn on **Snap transforms** to snap by default. Hold **Shift** for a
  free drag. Hiding the grid leaves snapping available.
- For an exact world position, enable **Snap pivot to grid** and snap
  with an arrow or plane pad. For example, with spacing **0.25**, an
  XY drag can land at X = 0.50 and Y = 0.75 while Z stays fixed.
  Multiple rows move together by their shared pivot. With **Local gizmo
  axes**, movement follows the rotated axes in grid-sized steps.

Zooming out hides fine lines. The snap step stays the same. These
settings last for the session and leave projects and exports unchanged.

### Move on a plane

Select a shape, group or group member. Drag a shaded pad near the center
of the gizmo to move along two axes together. Hover over a pad to see its
plane. Its color matches the axis that stays fixed.

| Pad | Move along | Keep fixed |
| --- | --- | --- |
| Blue | X and Y | Z |
| Green | X and Z | Y |
| Red | Y and Z | X |

Use **View → Local gizmo axes** to follow the selection's rotation.
If a plane is nearly edge-on, orbit the camera to reveal its pad.
By default, hold **Shift** to snap both distances in 0.1-unit steps. For a group
member these are units inside the group. Press **Escape** to cancel a
drag or **Edit → Undo** to reverse a completed move.

### Cutter outlines

Select **Cylinder** in the starter stack to see the whole cutter through
the rounded box. Use **View → Cutter outlines** to choose a visibility mode.

- **Selected** (default) highlights the selected cutter in gold. Select a
  group header to see its cutters together or a member to isolate it.
- **All** also shows unselected cutters in blue.
- **Off** hides the guides.

Guides show the editable shapes used for Subtract, Clearance cut and Engrave.
A subtractive group shows its individual members, including mirrored copies.
Blending, clearance and relief depth affect the result separately.
Retained inserts are visible as solids. Only their actual cutters get
guides. Disabled shapes, color-only operations and Shell carriers have no
outline.

The guides stay sharp at reduced preview resolution. Use the usual gizmo
and spline controls to edit through them. The visibility setting lasts for
the session and leaves the project and baked mesh unchanged.

### Standard views

Drag empty viewport space to orbit, use middle or right drag to pan, scroll
to zoom, and press **F** to frame the model. Use **Edit → Undo / Redo**
after a modeling edit.

Choose **Front**, **Back**, **Left**, **Right**, **Top**, **Bottom** or
**Isometric** from the **Free orbit** list in the top bar or from
**View → Standard views**. The list shows the active view. Orbit freely
again by dragging. Switching views keeps the current target and zoom.

Click **Perspective** or **Orthographic** beside the list, press **O** or
use **View → Orthographic** to switch projection. Orthographic keeps
parallel edges parallel. The six axis views keep your projection.
**Isometric** switches to orthographic and shows all three axes at equal
scale. Camera changes leave the project and undo history untouched.

### Reference images

1. Choose **View → Reference images**. Click a view to switch to its
   orthographic projection, then import a PNG or JPEG. A dot marks each
   view with an image. **File → Import reference image…** uses the
   current standard view, or Front from free orbit.
2. Drag the image to move it or a corner to resize around its center.
   Press **Escape** during a drag to cancel. For precise placement,
   edit **Right**, **Up** and **Width** in model units. Right and Up
   measure the center from the world origin as seen in this view.
   **Fit to view** recenters the image and preserves its proportions.
3. Adjust **Opacity**, then check **Locked** or close the panel to use
   the modeling gizmo. Toggle **Visible** to compare with the drawing
   hidden. Unlock the image to edit, replace or remove it. Image edits
   support undo and redo.

Pan and zoom keep the image aligned. Orbiting or switching to perspective
hides it. To return to a drawing after reopening, choose its view in
the reference panel. Each standard view, including Isometric, can have
one image.

OxyShape embeds a copy in the project. You can move the project without
the original files. GLB and OxyBrush exports exclude reference images.
Choose images up to 16 MiB, 8192 pixels per side and 24 megapixels.
Images over 2048 pixels on the long side are reduced to fit. All
[embedded PNGs](docs/rfcs/0018-reference-images.md) together can use
up to 24 MiB.

### Viewport quality

**View → Ambient occlusion** adds soft shadows in recesses such as the
hole in the starter model. It starts on. Uncheck it to see the surface
without those shadows and skip that shading pass. The setting stays in
effect when you open another project in the same session.

| Ambient occlusion on | Ambient occlusion off |
| --- | --- |
| ![Soft shadows inside the starter cut](docs/images/ao-on.png) | ![The same cut without ambient occlusion](docs/images/ao-off.png) |

In **View → Viewport resolution**, choose **100%** (default), **75%** or
**50%** of the display width and height available to the preview. Try
75% if a large window or a dense model feels slow.

**View → During motion** controls the preview while navigating or dragging
a modeling control.

- **Half resolution** (default) halves the selected width and height for
  one quarter of the pixels. Fine details can look soft while moving.
- **Adaptive** uses the original renderer's coarse samples and edge
  refinement at the selected resolution.
- **Full detail** keeps the selected resolution and detail throughout.

For converted meshes and projects with volume strokes, **Half resolution**
and **Adaptive** also halve the sampling resolution during modeling drags,
down to 32 cells. Thin features can briefly disappear. Choose **Full detail**
to keep the full sampling grid. Camera movement reuses the displayed mesh.

When you change a color or move a cutter, the viewport keeps unchanged
parts of the sampled surface on the GPU. A change to the sampling grid,
such as switching resolution, can still require a full refresh. OxyShape
keeps separate draft and settled surfaces while the project is open.

After 140 ms without edits, OxyShape requests the settled mesh at the bake
resolution, up to 128 cells. The previous surface stays visible while
**Updating sampled preview…** appears. Ray-marched previews return to the
selected detail after 140 ms without movement.
Gizmos and spline handles stay sharp. These settings apply for the current
session and leave saved projects, undo history and mesh bakes unchanged.

[OxyShape roadmap](docs/ROADMAP.md) · [Companion editor RFC](docs/rfcs/0001-companion-editor.md)

## Build and run

Install Rust through rustup, then run:

```bash
cargo run --locked -p oxyshape-app
```

`cargo run --locked -p oxyshape-app -- --version` checks the binary without
opening a window. See the contribution guide for Linux dependencies, CI,
and the release workflow. [Contributing](CONTRIBUTING.md)

Licensed under MIT or Apache-2.0 at your option.
