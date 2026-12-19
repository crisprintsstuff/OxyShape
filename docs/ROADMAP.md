# OxyShape roadmap

The development shell establishes the suite's desktop build, tests, and
package rehearsal. [Contributing](../CONTRIBUTING.md)

## First modeling milestone

- Share the primitive and group evaluator, bake engine, and ray-marched
  preview from OxyBrush.
- Open an existing SDF recipe. Add, reorder, disable, and group shapes, and
  edit their transforms with one gizmo and numeric controls.
- Save and reopen an editable OxyShape project. Bake a sculptable mesh and
  open it in OxyBrush as a separate piece.
- Measure interactive redraw and bake time separately. Compare silhouettes
  for supported CPU, GPU, and baked recipes.

## After the first handoff

- Add symmetry, cylinder taper, primitive fillets and chamfers, and
  chamfer blends between shapes.
- Add editable swept splines and per-shape color with color-only operands.
  Bake the result as vertex colors.
- Add Emboss, Engrave, Push, and Shell with dimensions in model units.
- Add local handoff commands and list OxyShape in OxyStudio after a tested
  prerelease is available.

The workflow and compatibility decisions are in the
[companion editor RFC](rfcs/0001-companion-editor.md).
