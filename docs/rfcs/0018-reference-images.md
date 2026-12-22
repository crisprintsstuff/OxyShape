# RFC 0018 · Reference images

**Status** · Implemented

## Alignment and modeling

Use one image per [standard view](0016-standard-views.md), including
Isometric. The reference panel selects the view and orthographic
projection together. A dot identifies views that have an image. Import
from free orbit targets Front. Leave the camera and existing image
unchanged if picking or decoding fails.

| Image hidden | Front reference locked for modeling |
| --- | --- |
| ![Front view without guide](../images/reference-hidden.png) | ![Front view with a translucent drawing over the model](../images/reference-visible.png) |

Place the center in the view's right and up axes relative to the world
origin. Store width in model units and derive height from the image
aspect ratio. Use the camera's world units per screen point to keep
the image aligned during pan, zoom and resize. Fit centers the image
at the current target and uses 85% of the available width or height,
whichever constrains it first. Hide the overlay outside the matching
orthographic view.

While the panel is open, an unlocked visible image takes over the
modeling handles. Drag the interior to move and drag a corner to resize
about the center. Use the initial snapshot throughout the gesture.
Escape cancels and releasing commits one undo step. Closing the panel
or locking the image restores modeling. A lock leaves visibility
available and protects placement, opacity, replacement and removal.

Composite a single active texture over the preview and under the
modeling guides. Image edits never add rows, change bounds, consume
shape slots or enter the SDF recipe. Only the camera and the model
determine the rendered surface.

## Native files and limits

A project with references requires version 19. Store a map keyed by
standard view with a base64 PNG, center, width, opacity, visibility and
lock for each entry. Reject duplicate keys, invalid placement, corrupt
images and v19 documents without references. Removing the last image
restores the model's minimum version. Older documents default to an
empty map. OxyBrush import starts with no references. Neither editable
exchange nor a baked mesh contains the guides.

Read PNG or JPEG on a worker. Limit source files to 16 MiB, 8192 pixels
per edge and 24 megapixels. Apply orientation and shrink images with
a long edge over 2048 pixels. Encode RGBA pixels as PNG, preserving
transparency and omitting file paths and source metadata. Limit all
embedded PNGs together to 24 MiB before base64 encoding. Extend the
native file allowance by the encoded payload and metadata only.

Share immutable pixels and PNG data across snapshots. Replacing many
large images can trim the oldest undo entries when the image data in
history exceeds 160 MiB. Always keep the most recent undo.

## Checks

- Compare the projected center and right edge with known world points
  in all seven views after pan, zoom and resize.
- Try a blank project, fit, move, resize, undo, redo and lock. Check
  that a locked image passes input through to the modeling tools.
- Save two views, remove the original files and reopen. Verify each
  image, placement, opacity and lock. Remove both and check the older
  format. Reject invalid input without changing a saved file.
- Compare GLB triangles with and without a reference. Reimport the
  editable OxyBrush project and compare its model with the original.
