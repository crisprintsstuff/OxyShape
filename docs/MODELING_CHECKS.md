# Modeling checks for the first prerelease

Run the CPU checks with the normal `cargo test --locked --workspace` suite.
They save and reopen each original project, bake at resolution 64 and
raycast the reimported GLB. The probes check for open cuts and measure
surface positions to within 0.02 model units.

| Model | What to look for |
| --- | --- |
| Starter | The rounded box retains its front face after the cylinder cut. |
| Dense | All 15 holes pass through the plate. Material remains between holes in the 16-shape stack. |
| Thin cut | A 0.08-unit slot stays open between two solid sides. |
| Blends | Three overlapping spheres have distinct smooth and chamfer joins around a central bore. |
| Shell | A rotated, scaled group has a 0.12-unit wall. Section cuts expose the left cavity and open the right side through the back. |

## Measure redraws and bakes

On a machine with a wgpu adapter, run the opt-in test by itself.

```sh
cargo test --locked --release -p oxyshape-core --test modeling -- --ignored --nocapture
```

Close competing workloads and keep the adapter, driver, CPU, power
settings and build profile constant when comparing revisions. Record the
commit, platform and adapter line with the output. A CPU adapter such as
llvmpipe measures software rendering. Repeat on the target GPU before
drawing conclusions about desktop responsiveness.

Each column reports the median of five wall-clock samples after one
warm-up per model and mode.

- **Interactive** advances the camera yaw by 0.01 radians per redraw.
- **Settled** redraws the final view at full quality.
- **Bake GLB** measures the editor's bake and file export at resolution
  128 with adaptive detail off. Project I/O and GLB reimport run outside
  the measurement.

The offscreen viewport is 384 × 384. Timing includes recipe preparation,
draw submission and the wait for completion. It excludes pixel readback,
window presentation, UI event handling and the editor's settle delay.
The checks set no machine-dependent timing limits.

## Compare the result

The test renders the reimported mesh from the same oblique and front
views as both preview modes. A flat magenta background distinguishes
the model from empty pixels. Each pair must overlap by at least 95%
of the union of its silhouettes. This allows for contour discretization
and antialiasing. The front view also checks each probe in both images
so a missing small hole cannot pass on overall area alone. The GLB
raycasts check depth separately. Silhouettes alone cannot verify surface
shading, color, or hidden geometry.

For the desktop checks, follow the [first milestone checklist](rfcs/0001-companion-editor.md#first-milestone-verification)
on Windows, macOS and Linux. Record those results separately from these
offscreen measurements.
