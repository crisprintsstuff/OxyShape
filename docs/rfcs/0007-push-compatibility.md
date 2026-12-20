# RFC 0007 · Push compatibility

**Status** · The inspector uses **Clearance cut** for the original operation.
The proposed retained insert depends on a new shared SDF operation.

## Two different results

An eye placed in a head should stay visible, with an adjustable gap
around it. In alpha.2, Push cuts an enlarged socket and leaves it empty.
Reinterpreting that operation would fill holes in existing projects.

The [original operation](0001-companion-editor.md) keeps its `push` file
encoding. **Clearance cut** and its tooltip identify the empty result.
The control stays beside **Intersect** at the default inspector width.

| Alpha.2 | Updated inspector |
| --- | --- |
| ![Push with 0.10 clearance](../images/clearance-before.png) | ![Clearance cut with the same setting](../images/clearance-after.png) |

Reserve **Push** for the retained insert. Give it a distinct identity in
the engine, the project file and OxyBrush recipes. Switching between the
two operations should be an explicit, undoable edit.

## Shared engine requirements

- Apply the gap to the socket around the transformed operand. Preserve
  the insert's surface and color. Blend the socket rim independently of
  the gap. A group acts as one insert, including any holes in it.
- Keep a group's own gap in model units. Scale a member's gap with its
  parent. Account for parts of the insert outside the original solid
  when computing bounds and framing the model.
- Use the same geometry and color rules in CPU evaluation, ray marching
  and baking. Check smooth and chamfer blends, mirrored copies, local
  scale and rotated groups.
- Preserve the existing `Operation::Push { clearance }` and its SDFM
  encoding. Agree on the new Rust variant, zero-gap behavior and SDFM
  version with the shared engine before pinning a revision in OxyShape.

## Project compatibility and acceptance

Use a new minimum project version for retained inserts, including disabled
steps. Continue writing the earliest compatible version for other recipes.
Legacy `{"push":{"clearance":0.12}}` must remain an empty cut even when
the project also contains newer features.

The [version 9 fixture](../../crates/oxyshape-core/tests/modeling/push-v9.oxyshape)
contains one standalone cutter and a rotated, scaled group of two cutters.
The [modeling checks](../MODELING_CHECKS.md) sample each center, the
clearance band and the surrounding plate after save, reopen and GLB
reimport. Keep that fixture unchanged when adding the new operation.

For a matching retained-insert case, check for material at each center,
empty space in the gap and material in the plate. Also verify the
insert's color and protruding surface, undo and redo, a mixed project
with both operations, and import of both old and new OxyBrush recipes.
