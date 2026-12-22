# RFC 0021 · Optional Blender live sync

**Status** · Implemented

## Consent and scope

[Live sync](../../README.md#live-sync) automates the existing
[tandem commands](0020-blender-tandem.md) for one linked pair. The user
starts a link in Blender and explicitly pulls it into an open OxyShape
project. Each app then has its own session-only switch. Starting live
sync authorizes that app to read, update and publish for this link until
stopped. The manual commands and independent copies remain available
without live sync. Use one dedicated local folder per pair.

The switches, directory and worker state stay out of the documents.
Loading another document, changing folders or disconnecting ends the
local session. Closing the bridge panel leaves it running. Stop it from
the OxyShape status bar or Blender sidebar. No socket, external service,
startup script, new packet version or shared SDF dependency is involved.
Saving the documents remains an explicit user action.

## From Blender

On activation check the scene's current ticket against the request on
disk and send a fresh revision. The dependency graph handler flags
source updates. A main-thread timer checks stack controls and result
file changes every 250 ms. Wait about 450 ms after the last observed
edit and skip updates outside Object Mode and during playback. Reuse
the encoded source for parameter changes and suppress unchanged geometry.
Keep the original object separate from the generated result.

A result must carry the current link and revision. Refresh the same
object with the existing undoable update operator. If a second parameter
edit arrives while the first is baking, hold it until the previous edit
is acknowledged. Compare returned numeric parameters at engine precision.
Use the acknowledged rows as the baseline for the queued changes. Stop
if the return differs from the submitted stack. This avoids replacing
locally edited controls with an older reply.

## From OxyShape

Poll the bounded request envelope at most four times per second. A new
ticket triggers normal tandem validation, including the checks for a
different link, source mode or conflicting rows. Apply a pull as one
undo step. Preserve framing during live source changes. Defer updates
during gestures, focused text input, dialogs and manual bakes.

Schedule a contour after the project has been stable for about 400 ms.
One live worker at a time prepares the result in memory. A later edit
supersedes the previous work, even when the later request contains
identical geometry and requires a fresh acknowledgement. Only the active
session can publish a completed snapshot. Check the ticket again before
atomic replacement. Dropping the receiver discards a pending bake. It
can finish computing without writing to the folder.

## Recovery

Each app pauses locally for undo or redo so that synchronization cannot
immediately replay an undone change. Validation failures, conflicts or
invalid transfers stop the affected side. Keep the last good result.
Stop both sides to resolve a conflict manually. Save a separate copy
before discarding edits. A stopped or closed peer can leave the other
side waiting for a result. No timeout takes ownership of the link.

This workflow still uses full evaluated source meshes and full result
bakes. Large transfers can briefly block Blender during conversion.
The existing 250,000-vertex and 250,000-triangle limits apply. Choose
a lower bake resolution while iterating.

## Verification and references

Run the locked workspace checks and the three optional Blender tests.

```sh
cargo test --locked -p oxyshape-core --test blender -- --ignored --nocapture --test-threads=1
```

The [live add-on test](../../integrations/blender/check_live.py) uses
Blender with a controlled clock and local replies to exercise rapid edits,
stale tickets, source movement, conflicts and handler cleanup. On a
desktop, link a cube under the starter stack, turn off the cylinder in
Blender, move the source while baking and re-enable the cutter in
OxyShape. Check the result object identity and hole in each app.
Undo in each window and check that live sync pauses there.

Original MIT-licensed add-on code. Public API references include Blender's
[application timers](https://docs.blender.org/api/current/bpy.app.timers.html),
[handlers](https://docs.blender.org/api/current/bpy.app.handlers.html) and
[dependency graph updates](https://docs.blender.org/api/current/bpy.types.DepsgraphUpdate.html).
