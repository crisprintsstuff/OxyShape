# Modeling checks

Run the CPU checks with the normal `cargo test --locked --workspace` suite.
They save and reopen each original project, bake at resolution 64 and
raycast the reimported GLB. Import can weld nearby vertices and remove
collapsed faces, so the baked and reimported triangle counts can differ.
At both resolutions, the checks reject open edges, non-manifold edges and
repeated-index triangles. The probes check for open cuts and measure
surface positions to within 0.02 model units.

| Model | What to look for |
| --- | --- |
| Starter | The rounded box retains its front face after the cylinder cut. |
| Dense | All 15 holes pass through the plate. Material remains between holes in the 16-shape stack. |
| Thin cut | A 0.08-unit slot stays open between two solid sides. |
| Blends | Three overlapping spheres have distinct smooth and chamfer joins around a central bore. |
| Shell | A rotated, scaled group has a 0.12-unit wall. Section cuts expose the left cavity and open the right side through the back. |
| [Legacy Push](../crates/oxyshape-core/tests/modeling/push-v9.oxyshape) | All three holes stay open through the plate. The rotated group has half scale and the same 0.12 clearance as the standalone cutter. |
| Retained Push | The same three cylinders protrude to Z = 0.5. The clearance band stays open and the surrounding plate stays solid. |
| Tapered spline | A rotated group cuts the plate with a locally stretched sweep. Its wide middle pierces both faces. Material remains above the two narrow ends. |
| Mirrored drills | A rotated, scaled group cuts the plate on both sides of X = 0. Only the outer drill mirrors across Y = 0. Look for four holes above the centerline and two below. |
| Radial group | A quarter turn repeats a transformed subtractive group. Eight outer holes and four inner holes pierce the plate. Material stays at the center and between each pair of outer holes. |
| Hard mirror | Two spheres remain separate with an open center. |
| Smooth seam | A width of 0.4 joins the two spheres. The surface on the centerline reaches Z ≈ 0.196. |
| Chamfer seam | The same width produces a beveled join reaching Z ≈ 0.385 on the centerline. |

## Editable color round trip

With a wgpu adapter, run the color check separately.

```sh
cargo test --locked --workspace editable_color_preview -- --ignored --nocapture
```

The test exports a red rounded box with a mirrored blue **Color only**
cylinder to an editable OxyBrush project. It imports the saved stack and
checks the left stripe, the center and the right stripe in both moving
and settled previews against the embedded mesh. The checks use dominant
color channels so matcap shading can change brightness. They do not
measure exact display color or frame time.

## Measure redraws and bakes

On a machine with a wgpu adapter, run the opt-in test by itself.

```sh
cargo test --locked --release -p oxyshape-core --test modeling -- --ignored --nocapture viewport::preview_and_bake
```

Close competing workloads and keep the adapter, driver, CPU, power
settings and build profile constant when comparing revisions. Record the
commit, platform and adapter line with the output. A CPU adapter such as
llvmpipe measures software rendering. Repeat on the target GPU before
drawing conclusions about desktop responsiveness.

Each column reports the median of five wall-clock samples after one
warm-up per model and mode.

- **Interactive** uses Adaptive mode at 384 × 384. The camera yaw
  advances by 0.01 radians per redraw.
- **Half** repeats that same camera path at 192 × 192 with the ordinary
  ray march. Each dimension is half of the selected resolution.
- **Settled** redraws the final view at full quality at 384 × 384.
- **Bake GLB** measures the editor's bake and file export at resolution
  128 with adaptive detail off. Project I/O and GLB reimport run outside
  the measurement.

The offscreen test includes recipe preparation on every draw, draw
submission and the wait for completion. In the app, camera-only motion
can reuse the prepared scene. Target resizing, pixel readback, display
scaling, window presentation, UI event handling and the settle delay are
outside the timed samples. The checks set no machine-dependent limits.

## Compare the result

The test renders the reimported mesh from the same oblique and front
views as all three preview modes. Each half-size silhouette sample
covers a 2 × 2 block of the full-size reference. This tests ray coverage
before display filtering. A flat magenta background distinguishes
the model from empty pixels. Each pair must overlap by at least 95%
of the union of its silhouettes. This allows for contour discretization
and antialiasing. The front view also checks each probe in both images
so a missing small hole cannot pass on overall area alone. The GLB
raycasts check depth separately. Silhouettes alone cannot verify surface
shading, color, or hidden geometry.

For the desktop checks, follow the [first milestone checklist](rfcs/0001-companion-editor.md#first-milestone-verification)
on Windows, macOS and Linux. Record those results separately from these
offscreen measurements.

## Linux software-rendering baseline for 0.1.0-alpha.1

One optimized run on Debian 13, Rust 1.99.1, AMD EPYC 9V74 with a
four-CPU quota, Vulkan llvmpipe (LLVM 19.1.7, 256 bits) and
`GALLIVM_PERF=nopt`. The test process peaked at 576 MiB resident memory,
including software rendering and shader compilation. The last column is
the lowest silhouette overlap across both views and preview modes.

| Model | Interactive ms | Settled ms | Bake GLB ms | Minimum overlap |
| --- | ---: | ---: | ---: | ---: |
| Starter | 582 | 427 | 390 | 99.76% |
| Dense | 443 | 475 | 470 | 97.90% |
| Thin cut | 110 | 153 | 143 | 97.90% |
| Blends | 395 | 430 | 130 | 99.53% |
| Shell | 478 | 735 | 164 | 96.94% |

All 20 comparisons passed. Shell baked 67,080 triangles and reimported
67,078 after welding one short edge. The surface stayed closed and the
wall and opening probes passed. The other four counts were unchanged.

These timings are sensitive to CPU contention. On this run even the starter
took longer in motion than at rest. Use a target GPU to assess frame
latency before changing the interactive quality settings.

## Viewport resolution comparison

One optimized Linux run of the [viewport resolution change](rfcs/0003-viewport-resolution.md)
based on `8bdf7bc`. Debian 13, Rust 1.99.1, AMD EPYC 9V74 with a four-CPU
quota, Vulkan llvmpipe (LLVM 19.1.7, 256 bits) and `GALLIVM_PERF=nopt`.
Compare the two moving modes within this run. The last column gives the
lower of the two half-resolution overlaps with the full-size mesh.

| Model | Adaptive ms | Half ms | Settled ms | Bake GLB ms | Half overlap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Starter | 457 | 139 | 600 | 484 | 98.21% |
| Dense | 534 | 205 | 215 | 333 | 97.28% |
| Thin cut | 267 | 61 | 211 | 316 | 97.91% |
| Blends | 597 | 168 | 818 | 113 | 98.68% |
| Shell | 881 | 196 | 669 | 148 | 96.54% |

All 30 silhouette comparisons and the front-view probes passed. Half
resolution took less time than Adaptive on all five models on this CPU
adapter. Measure hardware GPU frame times and the cost of transitions on
the target machine before extrapolating these results.

## Converted mesh source

With a wgpu adapter, compare the sampled surfaces of a converted block
and a model with volume strokes against their reimported GLBs at resolution
64 from front and oblique views. Check the opening and the material around
it. For the desktop round trip, follow [Keep volume strokes](../README.md#keep-volume-strokes).

```sh
cargo test --locked --release -p oxyshape-core --test modeling -- --ignored --nocapture preview_matches_glb --test-threads=1
```
