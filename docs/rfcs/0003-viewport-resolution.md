# RFC 0003 · Viewport resolution

**Status** · Implemented

## Intent

Keep navigation responsive as the stack grows. Give the user an explicit
choice between faster redraws and fine detail. Keep the editable stack,
bake resolution and camera framing independent of the display settings.

## View menu

| Before | With preview settings |
| --- | --- |
| ![Original View menu](../images/view-before.png) | ![View menu with resolution and motion options](../images/view-after.png) |

The current session starts at 100% resolution. Users can select 75% or
50% for sustained savings on high-density displays. Apply the same scale
to both dimensions after accounting for display density and the device's
maximum texture size. Round each dimension to the nearest pixel with a
minimum of one. Stretch the result over the same viewport with linear
filtering. Draw and hit-test the gizmo and spline controls in UI points.

During orbit, pan, zoom and continuous edits, choose one of three paths.

- **Half resolution** renders directly to half the selected width and
  height. This cuts the pixel count by about 75%. It avoids running a
  second coarse trace on the already reduced target.
- **Adaptive** retains the original engine's interactive pass and its
  resolve at the selected dimensions.
- **Full detail** keeps the ordinary ray march at the selected dimensions,
  with no deferred redraw.

Each movement extends the existing 140 ms settle delay. On expiry, restore
the selected dimensions and ordinary rendering. Only resize the texture
when its dimensions change. Reuse the renderer's prepared scene across
camera movements. Replace it when the recipe changes or the adaptive pass
switches on or off. Changing a bake setting alone needs no viewport work.

## Ambient occlusion

**View → Ambient occlusion** starts checked and uses the shared renderer's
default strength. Unchecking it sets the strength to zero, which skips the
ambient occlusion pass. Cavity shading and anti-aliasing keep their existing
settings. Redraw the cached scene immediately without uploading the stack
again, resizing the target or changing the motion timer.

| Before | With the shading toggle |
| --- | --- |
| ![View menu before the toggle](../images/ao-before.png) | ![View menu with Ambient occlusion enabled](../images/ao-after.png) |

Check the inner wall of the starter cylinder cut. It should brighten when
unchecked and return to the original shading when checked again. Open
another project in the same session and verify that the choice carries
over. Toggling the setting leaves the recipe and its undo history intact.

## Tradeoffs and verification

Half resolution is the default during motion. Its lower pixel count can
hide thin features while moving. Adaptive and Full detail let users trade
speed for visibility. Performance also depends on the graphics driver and
the cost of reallocating render targets when motion starts and stops.

The [modeling checks](../MODELING_CHECKS.md) compare the three paths
against the same baked meshes. Settings follow the session across files
and do not enter the recipe, dirty state or undo history.

## References

The original controls follow the [suite design guide](../DESIGN.md).
Rendering uses the existing [OxyBrush SDF preview](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/dc704190706a911725bb954b228d538c63eaac16/crates/oxy-render/src/sdf_preview.rs)
and [egui repaint scheduling](https://docs.rs/egui/0.37.0/egui/struct.Context.html#method.request_repaint_after),
both available under MIT or Apache-2.0. The comparison uses OxyShape's
original modeling fixtures.
