# RFC 0013 · Duplicate a stack item

**Status** · Implemented

Use [Duplicate](../../README.md#organize-the-stack) in the stack panel or
Edit menu. The shortcut is Command+D on macOS and Ctrl+D on Windows and
Linux. A text edit, modal or active drag takes priority.

Insert the copy as the next sibling, with no offset. A group header
copies its owned member list once. A member stays in the same group.
The editor identifies operands by their row and optional child index
within a snapshot. Each copy gets a separate address and widget scope.
These IDs are positional and can change on reordering. No new file IDs
or format version are needed. Group ranges are rebuilt at evaluation.

Keep transforms, operations, blends, colors, symmetry, disabled flags
and spline points and radii. Evaluate copies in normal stack order,
including coincident operands. A copied Shell still operates on the
preceding field and has no transform gizmo.

Validate the whole candidate against both the [64-slot limit](0017-large-stacks.md) and the
192-evaluation symmetry budget. A failed copy leaves selection and
history alone. Record the successful copy and selection together.
Moving the copy is a separate undo step.

![The second group moved with its own gizmo](../images/duplicate-group.png)

## Verification

Duplicate the starter cutter, undo and redo. Group the original pair,
duplicate the header, move the new group and reopen the project. Check
that the original stays in place. Run the workspace tests and compare
the rotated cutter group against its GLB in two views on a wgpu adapter.

```sh
cargo test --locked --release -p oxyshape-core --test modeling duplicate -- --include-ignored --test-threads=1
```
