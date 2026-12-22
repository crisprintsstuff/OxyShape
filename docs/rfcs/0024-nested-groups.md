# RFC 0024 · Nested groups

**Status** · Implemented with [OxyBrush-Beta #412](https://github.com/crisprintsstuff/OxyBrush-Beta/pull/412).

## Stack editing

Allow three levels of groups, including the outermost. Group two siblings
with **Group with next** or a center drop on a row header. Keep their order
and put the new header at the target. Edge drops reorder whole subtrees.
A group evaluates its children independently, then combines their result
with the preceding field in its parent. As in flat grouping, transfer the
first operand's Boolean operation, blend profile and paint mode to the
new header. Its first child seeds with Add. Shell cannot start a group.

Use a path of sibling indices within each snapshot. A click on a surface
or guide reveals the source shape through every folded ancestor.
Shift-click selects its immediate parent. Hovering alone preserves all
folds. Duplicate copies a whole subtree with independent labels and fold
controls. Moving out promotes one level, applying the former parent's
transform to the promoted pivot or shape, rotation, scale and distances.
Reject unrepresentable transforms. Parent-level modifiers remain behind.
Removing the last child also removes its empty parent. Structural changes
are single undo steps.

## Storage, limits and exchange

Store native rows recursively. Keep the original flat member encoding
for leaf shapes. Only projects containing a subgroup use v21. Never
write derived indices into the native headers. Compile groups in preorder,
with contiguous ranges of descendant primitives and an explicit immediate
parent. On import, use parent indices even when two spans are identical.
Keep original style slots for both enabled and disabled rows.

Use the shared engine for transforms, validation, expansion and rendering.
The stack can expand to 64 primitive slots and 64 group records, with at most
16 copies per array and 192 symmetry evaluations. Disabled operands still
occupy slots. Refuse an over-budget change before recording it. Arrays
stay editable until explicitly converted. Keep world spacing independent
of ancestor scales. Map prepared shapes to their original paths using the
engine's source indices. Traverse prepared subtrees when tracing the
pointer ray, preserving the actual color and mask slots.

Nested editable OxyBrush exchange requires SDFM v29. Unnested models
keep their minimum versions. Names and references remain local to the
native project. The optional Blender add-on 1.3.0 reads the recursive
rows in the same order when building controls and submitting edits.
Reinstall the add-on before linking a nested project. Structural edits
remain in OxyShape.

## Checks and sources

The [nested plate fixture](../../crates/oxyshape-core/tests/data/nested-groups-v29.oxb)
comes from [OxyBrush-Beta at the pinned revision](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-app/tests/data/nested-groups-v29.oxb)
under the [MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
The shared [hierarchy and transform API](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/hierarchy.rs)
is available under MIT or Apache-2.0. The README screenshot and the
nested drill test use original OxyShape models.

Import the plate, pick either elliptical hole, rotate the middle group
and move the cutter. Save and reopen, then export an editable copy.
Check both holes, the color mask and the disabled row. The tests also
cover equal spans, excessive depth, group and symmetry budgets,
subgroup gizmos, folding, promotion, duplication and undo.

Run the optional front and oblique silhouette comparison on a wgpu adapter.

```sh
cargo test --locked -p oxyshape-core --test modeling nested_groups_preview_matches_glb -- --ignored --nocapture
```
