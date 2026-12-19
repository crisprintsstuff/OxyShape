# OxyShape roadmap

The development shell establishes the suite's desktop build, tests, and
package rehearsal. [Contributing](../CONTRIBUTING.md)

## First modeling milestone

OxyShape shares Beta’s analytic evaluator, bake engine, and adaptive
ray-marched preview. The editor supports primitive stacks, one level of
groups, gizmo and numeric transforms, undo and redo, and versioned
`.oxyshape` projects. Import a saved analytic recipe from `.oxb` or bake
a GLB for OxyBrush. [Modeling and handoff](../README.md#first-modeling-milestone)

Measure viewport redraw and bake time separately before the first package
release. Extend preview and bake comparisons to dense stacks, thin cuts,
and complex blends.

## After the first handoff

- Import sampled mesh fields and volume brush strokes and preview editable volume tiles.

- Add chamfer blends between operands. Boxes and straight cylinders
  support adjustable fillets and chamfers. Cylinder taper and shape and
  group mirrors across world X, Y, and Z planes are implemented.
- Add editable swept splines and per-shape color with color-only operands.
  Bake the result as vertex colors.
- Add Emboss, Engrave, Push, and Shell with dimensions in model units.
- Add local handoff commands and list OxyShape in OxyStudio after a tested
  prerelease is available.

The workflow and compatibility decisions are in the
[companion editor RFC](rfcs/0001-companion-editor.md).
