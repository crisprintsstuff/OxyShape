# RFC 0023 · Stack names

**Status** · Implemented

## Editing

Double-click a row or use F2, Edit → Rename… or the Rename… button
below the stack. Select the existing name for replacement. Enter commits
a changed name as one undo step. Cancel, Escape and unchanged input leave
the project and redo history alone. Suspend incoming live edits while
the dialog is open so the target cannot move under the draft.

![A named group with a housing and a subtractive bolt hole after reopening the project](../images/stack-names.png)

Names are optional labels. Duplicate names are allowed. Selection, dragging
and viewport picking still use the source row and member positions.
When two shapes become a group, both keep their names and the new header
starts with its automatic label. Moving a member out keeps its name.
Duplicating rows and making arrays independent copy the source labels.
Editing a copy leaves the original untouched.

## Storage and exchange

Trim surrounding whitespace. A blank field restores the automatic type
label. Store a custom name as an optional JSON `name` on the shape,
group or member. Allow up to 64 Unicode scalar values and reject control
characters and Unicode line and paragraph separators. Validate saved
names on load as well as before writing.

Use native project version 20 when any custom name exists, including on
a disabled member. This prevents older builds from silently dropping
names on save. With no names, omit the fields and use the minimum version
required by the other features.

Keep names out of SDF evaluation, GLB and editable OxyBrush recipes.
The OxyBrush piece retains its own name. The Blender tandem link already
exchanges native rows, so editing a parameter in Blender preserves the
labels. A confirmed rename counts as a stack edit for live publication
and conflict detection. The Blender add-on has no rename control.

## Verification and sources

Name the starter shapes, group them, name the header and reopen the saved
file. Rename the cutter, undo, redo and clear its name. Verify independent
copies, disabled members, malformed files, Blender parameter edits and
an editable OxyBrush export. The fixture and screenshot use OxyShape's
starter model. The dialog uses the existing
[egui modal](https://docs.rs/egui/0.37.0/egui/struct.Modal.html) and
[text editor](https://docs.rs/egui/0.37.0/egui/struct.TextEdit.html)
under MIT or Apache-2.0.
