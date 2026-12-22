# RFC 0025 · Multi-selection

**Status** · Implemented in OxyShape. No recipe, engine or file version change.

## Interaction

Use Ctrl-click (Command-click on macOS) to toggle a source row from
the stack, a surface or a cutter guide. Shift-click in the viewport
still targets the immediate group. In the stack it extends a visible
range from a fixed anchor. A selected header covers its subtree once.
An explicit member pick replaces a selected ancestor. Folding replaces
hidden selections with their visible header and keeps other picks.

Selection belongs to the open editor. A plain click replaces it.
Selection alone never changes the saved project or creates history.
Undoing a model edit restores the selected paths from its snapshot.
Rename, stack dragging and the property inspector work on a single row.

## Shared transforms

Use the mean of the source pivots in world space. Local mode uses the
last selected operand's world orientation. Convert each drag from its
starting snapshot through the row's parent transform. Snap motion in
model units. Rotate both offsets and orientations about one axis.
Scale offsets and existing scales by the same positive factor, avoiding
shear across differently oriented frames. Reject an invalid drag sample
as a whole. Shell has no spatial target and prevents a shared drag.

Apply the same source edits as the single gizmo. Preserve array settings,
symmetry, blends and member transforms inside selected groups. Pattern
instances follow their source. A sphere has no orientation field, so
rotation of a nonuniform sphere or a sphere with a local array uses the
same zero-length capsule representation as moving out of a rotated group.

## Stack edits

Duplicate and delete in reverse stack order to keep paths valid. Adjust
copy addresses for insertions among siblings and ancestors. Copy group
folds independently and prune empty parents on delete. Enable and disable
only the selected rows, retaining child settings. Validate the entire
edit against the existing stack budgets before recording it.

Grouping requires siblings. Gather them in stack order at the earliest
selected position and use [the existing seed rules](0024-nested-groups.md).
This can move a Boolean across intervening rows. Keep the three-level
limit and reject a leading Shell.

## Checks and sources

Use the starter box and cutter to test toggles, ranges, duplication,
snapping and undo. Select two subgroups, move and rotate them, then
save and reopen. Compare the resulting group transforms, primitives,
styles and GLB bake after editable OxyBrush export and import. Exercise
a member and a group in different parent frames, over-budget copies,
folding, nonconsecutive grouping and empty parent deletion.

The controls and screenshot use original OxyShape work. Input uses
[egui modifiers](https://docs.rs/egui/0.37.0/egui/struct.Modifiers.html).
World transforms use the existing [OxyBrush hierarchy API](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/hierarchy.rs).
Both dependencies are available under MIT or Apache-2.0.
