# RFC 0035 · Bake quality and mesh health

**Status** · Implemented in Mesh bake.

## Presets

Set the existing resolution and adaptive detail controls in a single
edit. Draft uses 64 with adaptive detail to reduce triangle density on
smooth areas. Standard keeps the new project defaults of 128 and uniform
detail. High and Ultra use 256 and 512 with uniform detail. All four are
shortcuts. Choosing one neither starts a bake nor changes the camera.

Derive the label from both settings. When no pair matches, show Custom
and preserve the exact input, including imported resolutions outside
the menu. User edits, undo, redo and file loading use the same rule.
Do not store a preset name or change the file format. Keep the editable
OxyBrush limit visible above 128 and leave export validation in place.

## Diagnostics

Run the shared [topology inspection](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/4883c4e3e8862ed885dcb9dcdd6acd9ae3e01cb7/crates/oxy-mesh/src/topo.rs)
(MIT or Apache-2.0) once on the [baked preview](0034-baked-mesh-preview.md)
worker. Use the mesh before GLB conversion. Keep the report and mesh in
one result. Changes to bake settings or the field retire both together.
Camera movement and toggling the wireframe reuse both.

Report the counts without altering the mesh or blocking export.

| Finding | Definition |
| --- | --- |
| Open edge | One incident triangle |
| Non-manifold edge | More than two incident triangles |
| Degenerate triangle | Repeated vertex index or zero area with distinct indices |
| Duplicate triangle | Extra face using the same three indices |
| Winding conflict | Two faces traverse their shared edge in the same direction |

A passing report means these counts are all zero. A warning shows advice
for the reported findings. Self-intersections, wall thickness and print
suitability remain outside these checks.

The [desktop example](../images/baked-mesh.png) uses the original colored
emboss from RFC 0034 with Draft selected. The tests use a tetrahedron,
a triangle fan, a collinear triangle and pairs of faces with controlled
winding. See the [modeling checks](../MODELING_CHECKS.md#bake-quality-and-mesh-health).
