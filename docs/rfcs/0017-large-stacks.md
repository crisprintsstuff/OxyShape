# RFC 0017 · Larger shape stacks

**Status** · Implemented with [OxyBrush-Beta #395](https://github.com/crisprintsstuff/OxyBrush-Beta/pull/395).

## Counting shapes

Use the shared engine's 64 primitive slots. Count every member of every
group instance, including disabled rows and color masks. A group header
costs no additional slot. A converted source and volume strokes also
cost no slots. Use the same count for the counter and edit validation.
Reject an invalid edit before it reaches history or preview.

Limit each array to the engine's `MAX_ARRAY_COUNT` of 16, including
disabled settings. A group with four members can repeat 16 times in an
otherwise empty stack. Increasing one member's array to two would need
80 slots, so reduce the group count first. Keep the separate limit of
192 active symmetry evaluations.

## Compatibility

Write native v18 and SDFM v28 only for 17–64 slots. Keep source arrays,
group ranges, styles and disabled settings editable. The layout is
unchanged. The version tells older readers that their capacity is too
small. Saving a smaller stack uses the earliest version for its features.
Reject a large native recipe claiming an older version and a v18 recipe
with 16 or fewer slots.

Allow 512 KiB for large analytic projects, four times the existing
128 KiB limit. Keep the 32 MiB limit for converted sources and stroke
projects. Check the temporary file against the read limit before replacing
the destination.

## Verification

The [24-slot fixture](../../crates/oxyshape-core/tests/data/large-stack-v28.oxb)
comes from [OxyBrush-Beta](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/c2a7b1cb6314138dda98d0125accbe49f0ebfb1d/crates/oxy-app/tests/data/large-stack-v28.oxb)
under the [MIT license](../../crates/oxyshape-core/tests/data/LICENSE-MIT).
The locked tests change its group rotation and spline swatch, save and
reopen the native project, export an editable OxyBrush project and
reimport it. They also exercise the last style slot, slot 65 rejection
and the 192/193 symmetry boundary.

Run the opt-in comparison with a wgpu adapter.

```sh
cargo test --locked -p oxyshape-core --test modeling large_stack_preview_matches_glb -- --ignored --nocapture
```

The test saves and reopens a plate with 63 through-holes, imports the
baked GLB and checks each hole. It compares moving and settled viewport
silhouettes with the bake from the front and at an angle.
