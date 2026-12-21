# RFC 0014 · Linear arrays

**Status** · Implemented in OxyShape with SDFM v27 exchange.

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

The shared engine expands the source stack for evaluation, bounds,
ray marching, sampled previews and baking. The editor uses the same
placement rules for cutter outlines and **Make independent**. Check
count, finite spacing and shape budget before evaluation. Count disabled
rows toward the [64 shape slots](0017-large-stacks.md) and disabled arrays
as one instance. Limit each individual modifier to 16 instances.
Validate generated transforms and the 192 active symmetry evaluations
with the shared stack validator.

## Editable OxyBrush exchange

[OxyBrush-Beta #389](https://github.com/crisprintsstuff/OxyBrush-Beta/pull/389)
adds `oxy_mesh::sdf::LinearArray` and `ArraySpace` on primitives and
groups. Project v17 keeps the modifier on the row or member for
compatibility. When compiling the recipe, move the settings onto the
corresponding engine operands. On import, move them back to the row or
member. A group range counts source primitives only. Style slots and
legacy mirror flags follow the same source indices, even for disabled
operands. The engine expands them together when evaluating the field.

The writer uses SDFM v27 when any modifier is present and v28 above
16 expanded slots. Keep enabled
count-one, disabled and absent settings distinct. Preserve signed
spacing even if the array is disabled. Files without arrays still use
their earliest supported encoding. Never expand a modifier into
editable siblings during export. Users can convert explicitly before
export for compatibility with an older reader.

## Verification

The [original fixture](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4b2bd8ece53c53a6875b73be9fc5390cb89d485c/crates/oxy-app/tests/data/linear-array-v27.oxb)
from the MIT or Apache-2.0 licensed engine is included under its
[MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
Run the locked suite and the front and oblique render checks.

```sh
cargo test --locked --workspace
cargo test --locked --release -p oxyshape-core --test modeling linear -- --include-ignored --test-threads=1
```

1. Import [the fixture](../../crates/oxyshape-core/tests/data/linear-array-v27.oxb).
   Check for a repeated group with two repeated members and three
   standalone spheres. The five source primitives use 11 slots.
2. Switch the group from local to world spacing, undo, redo and reopen
   the saved native file. Export a fresh editable OxyBrush project.
3. In an OxyBrush build with v27 support, change a member, update the
   model and save. Import the saved recipe again. Check the group range,
   mask, colors, count-one setting and disabled 16-count modifier.
4. Compare the baked result with explicit copies. Verify that converting
   the group preserves its member arrays and undo restores the group.
