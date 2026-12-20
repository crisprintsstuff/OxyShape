# RFC 0002 · Editing the shape stack

**Status** · Implemented

## Intent

A cut acts on the field above it. Inserting a shape at the end of a long
recipe can put it on the wrong side of several cuts. Insert at the current
selection instead. Keep the existing one-level stack and project format
from [RFC 0001](0001-companion-editor.md).

| Before | With draggable rows |
| --- | --- |
| ![Original shape stack](../images/stack-before.png) | ![Full-width shape rows with drag grips](../images/stack-after.png) |

## Insertion and movement

Insert after the selected shape in its own stack. With no selection,
append to the root. A group header still appends inside that group.
**Add shell** keeps its distinct rule of hollowing the selected result,
so selecting a group header puts Shell after the group.

Dragging a row near another row's edge shows an insertion line. Move
the row there on release. Treat a group and its members as a single
block for top-level movement. Member drags reorder siblings. Keep the
move buttons for precise steps. Cancel with Escape or drop outside
the stack. Hovering does not change the recipe or its history.

Dropping on the center of a second top-level shape shows **Group**.
Move the source next to the target and apply **Group with next** in
the original relative order of the pair. This keeps the first shape as
the seed and preserves a later cutter regardless of drag direction.
Intervening rows retain their relative order. Shell has no independent
solid, and existing groups cannot be nested. Neither is a grouping
target for this gesture.

| Drag the cylinder onto the box | Select the cutter in the new group |
| --- | --- |
| ![Highlighted group target](../images/stack-hover.png) | ![Selected cylinder and Move out of group button](../images/stack-member.png) |

## Moving out of a group

Place the member after its group, replacing the group if it becomes
empty. Use the engine's group transform to preserve the member's
world-space geometry, including composed rotation, scaled blend width
and operation distances. For a Shell step only the thickness matters.
Reject an out-of-range transform before removing the member.

The member keeps its own operation, enabled flag, mirror and color.
Group overrides and the outer Boolean belong to the group. Extracting
a member can therefore change the result. Record the project and
selection together for undo and redo.

## References

The controls use the [suite design guide](../DESIGN.md) and
[egui drag and drop](https://docs.rs/egui/0.37.0/egui/struct.DragAndDrop.html).
Transform conventions come from the pinned
[OxyBrush SDF engine](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-mesh/src/sdf.rs).
Both libraries are available under MIT or Apache-2.0.
