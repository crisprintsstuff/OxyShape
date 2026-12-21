# RFC 0014 · Linear arrays

**Status** · Implemented in OxyShape. Procedural OxyBrush exchange proposed.

## Editing

[Add a linear array](../../README.md#linear-arrays) to a primitive, a
group or a member. The gizmo and inspector edit the original. A stack row
shows the count or indicates a disabled array. One array can coexist
with the existing mirror or radial setting. A Shell carrier has no
geometry to place and cannot own an array.

![A row of five angled cutters controlled by one array](../images/linear-array.png)

Keep one optional modifier on the row or member, including when disabled.
Reordering and grouping carry it along. Project v17 stores the count,
signed XYZ spacing, axes and enabled flag. Files without arrays retain
their prior version. **Make independent** replaces just the selected
modifier with consecutive siblings in one undo step. A group copy owns
its members, including their modifiers.

## Composition

Count includes the original. Compute each center from the original plus
the index times the step. In world mode the step is the spacing vector.
In local mode rotate spacing by the source's world rotation, without
scaling it. For a member, convert the world step back through the inverse
parent rotation and divide by the group's uniform scale. Translating a
group changes its center and leaves its pivot and child coordinates alone.

Evaluate like consecutive duplicates in increasing index order. Each
instance applies its own symmetry about the usual world origin, Boolean,
blend profile, color and paint mask. Group members run in order inside
each group, including their own arrays. This matters for overlapping
cuts and intersections. Apply saved strokes once after the stack.

Use the same instance iterators for the temporary evaluation stack,
cutter outlines and explicit conversion. Native editing never inserts
generated rows on its own. Check count, finite spacing and shape budget
before evaluation. Count disabled rows toward the 16 shape slots and
disabled arrays as one instance. Validate generated transforms and the
192 active symmetry evaluations with the shared stack validator.

## Shared format proposal

The pinned OxyBrush crates at `e5a64e244c799794f96d99d10e04889bff87d1e1`
lack an array field. The direct editable writer refuses arrays. With
explicit confirmation the desktop exports an independent copy, omitting
disabled modifier settings from the new file. The source stays editable.

Proposed API in `oxy_mesh::sdf`, matching the OxyShape representation:

```rust
pub enum ArraySpace { World, Local }
pub struct LinearArray {
    pub enabled: bool,
    pub count: u8,
    pub spacing: glam::Vec3,
    pub space: ArraySpace,
}
// Add to Primitive and Group (including primitives in groups)
pub array: Option<LinearArray>  // default None
// Builder on each operand
pub fn with_array(self, array: LinearArray) -> Self
```

Use the composition above in a shared expansion path for CPU evaluation,
bounds, oxy-render and styled oxy-vdb preview and bake. Keep the source
recipe in oxy-doc. Add SDFM v27 if available, with optional arrays on
primitives and groups including disabled settings. Older files default
to None. Preserve older versions for recipes without arrays. Reject
unknown spaces, nonfinite spacing, counts outside 1–16, illegal Shell
carriers, invalid generated positions and excessive combined budgets.

Check OxyBrush edit, update and save against explicit copies, including
rotated and non-uniform shapes, transformed groups and members, masks,
radial symmetry, overlap, signed and zero spacing, count limits, disabled
arrays and old recipes. Compare CPU, GPU and baked geometry and colors.
Verify an unexpanded SDFM round trip before switching OxyShape to that API.

## Verification

Run the locked workspace suite and the front and oblique render checks.

```sh
cargo test --locked --release -p oxyshape-core --test modeling linear -- --include-ignored --test-threads=1
```

Set a count, toggle the modifier, undo, convert, undo and redo. Reopen
a saved array and export a new editable OxyBrush copy. Reimport the
copy, check the individual transforms and compare the original native
file with the one saved before export.
