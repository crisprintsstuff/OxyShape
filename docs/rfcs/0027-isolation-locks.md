# RFC 0027 · Viewport isolation and edit locks

**Status** · Implemented in the OxyShape desktop editor.

## Inspect a selection

A cutter can be hard to see inside a larger assembly. Toggle isolation
with **I** or **View → Isolate selection**. Follow the current selection,
including [search results](0026-stack-search.md), without moving the
camera. Show a reminder in the viewport and a **Show all** button in
the stack. Exit when no selected source has enabled geometry.

Derive a temporary scene for rendering, picking, outlines and framing.
Keep the original row addresses, transforms, symmetry and array settings.
Disable unrelated branches and omit the converted base and volume strokes.
Show each selected operand as a solid with a hard union, including
cutters and color masks. Retain the operations inside a selected group
so the user can inspect the group's actual result. A Shell step needs
a preceding field and cannot be inspected alone. Reset preview caches
when switching scenes so old mesh pages cannot obscure an isolated shape.

All edits still target the original rows. Saving, baking, editable exchange
and Blender publication use the full recipe. Selection changes, isolation
and locks create no document changes or undo entries. Reopening starts
with the full view and no locks.

## Protect a row

Keep locked rows selectable for inspection, framing and unlocking.
Replace the drag grip with an orange padlock for a direct lock or a
neutral one for protection through a relative. A group lock protects its
subtree. A member lock also prevents editing its ancestors, since moving
or deleting a parent would affect that member. Siblings remain editable.
Block a mixed selection as a whole. Users can unlock the original row
or clear all current locks.

Keep one editor handle per source in stack order. History snapshots share
handles for surviving rows. Insertions and copies get fresh handles.
Reordering and promotion move the handles along with their rows. Undo
and redo remain available for earlier model edits. A Blender pull that
would replace stack rows requires unlocking first. Pulling a changed
mesh base alone can preserve the existing rows and locks.

## Checks and sources

Exercise an isolated cutter, a group with an internal cut, multiple
selections, a converted base, volume strokes, a full stack and disabled
rows. Check editing, history and reopening while isolated and locked.
Check search across locked and unlocked groups at desktop and minimum
window sizes.

Original OxyShape interaction, padlock drawing and screenshot. Uses
the existing [egui controls](https://docs.rs/egui/0.37.0/egui/) and
[muda check items](https://docs.rs/muda/0.21.2/muda/struct.CheckMenuItem.html)
under MIT or Apache-2.0 and the existing
[nested stack](0024-nested-groups.md). No dependency or format changes.
