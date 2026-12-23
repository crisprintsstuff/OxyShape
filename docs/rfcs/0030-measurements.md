# RFC 0030 · Viewport measurements

**Status** · Implemented in the desktop editor.

## Two-point ruler

Press M outside text fields and dialogs to place two endpoints. Use
primary click release, reserve drags for camera navigation and suspend
selection, spline editing and transform handles while placing points.
An unlocked reference in its editor keeps priority. Misses leave the
current endpoint pending. Preview the second endpoint under the cursor.

Reuse the camera ray and [picking field](0022-viewport-selection.md)
with a tighter tolerance for the first surface. Ignore construction
outlines. For a sampled scene, wait for the settled contour and accept
the nearest triangle even if a mesh base or stroke owns it. A finite
ray budget and the contour resolution limit accuracy. Three decimal
places describe the readout precision.

With the grid visible, Shift intersects its [active plane](0029-grid-snap.md)
and rounds the in-plane coordinates to the configured spacing. Keep
the plane offset. Reject rays parallel to the plane, hits behind the
eye and hits outside the grid radius. Surface and grid endpoints can
be combined.

Store a finished segment as two world positions to keep a reference
during subsequent edits. Report Euclidean length and signed world
offsets. Resume normal editing immediately. Escape cancels or clears
the ruler. M starts over after completion. Drop endpoints when replacing
the document. No measurement state enters undo or project data.

## Live overlays

Use the same [source intervals](0028-align-distribute.md) as alignment
for all three world axes, including nested parent transforms. Show the
union of the selected bounds and the displacement of its center during
a move drag. For exactly two rows, also offer a separate distance from
the first bounds center to the second. Group pivots can be offset from
these centers. Reject incomplete selections to avoid reporting a partial
size. Locked rows can still be measured.

## Checks and sources

Try the [starter and grouped examples](../../README.md#measure-in-the-viewport).
Scale a shape, undo, measure a cut wall, orbit between clicks, and toggle
the overlays independently. Check an orthographic grid and a stroke-only
project. Verify that opening a project clears the ruler.

Original controls, tests and Linux screenshots. Reuse OxyShape's
alignment and picker, [egui 0.37](https://docs.rs/egui/0.37.0/egui/)
and the pinned [oxy-render camera](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-render/src/camera.rs)
under MIT or Apache-2.0. No engine or file version changes.
