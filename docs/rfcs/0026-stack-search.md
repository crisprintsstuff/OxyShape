# RFC 0026 · Find in stack

**Status** · Implemented in the OxyShape desktop editor.

## Navigation

Open **Find** beside **Shapes**, choose **Edit → Find in stack…** or use
Ctrl+F on Windows and Linux or Command+F on macOS. Leave the working
stack in place so its order and the effect of each Boolean stay visible
after a jump. A separate result list can show members of folded groups
without expanding them while the user types.

Start with all editable rows in stack order. Match every whitespace-separated
term as a case-insensitive substring of the result's label or numbered
path. Include the automatic type alongside a custom name, the operation,
array status and a disabled indicator that accounts for ancestors. A
group name also matches its members through their path. Each source
appears once regardless of array or symmetry copies. Fixed mesh bases
and volume strokes have no selectable stack path and are omitted.

Browse with the arrow keys, wrapping at either end. Click or press Enter
to select one result, reveal its ancestors and scroll to the row. Hold
Ctrl (Command on macOS) to toggle a result using the same ancestor
and descendant rules as [stack selection](0025-multi-selection.md). Keep
the camera fixed so users can choose whether to frame the selection.
Escape and Cancel leave the stack alone. No query, selection or fold
updates enter the recipe, undo history, file formats or live sync.

## Checks and sources

Test a 64-row stack, two similarly named cutters in folded subgroups,
a renamed primitive, a disabled group, an array, a color mask and Shell.
Check keyboard and pointer selection, cancellation, an empty result and
the minimum desktop window size.

Original OxyShape interaction and screenshot. Uses the existing
[egui modal and text input](https://docs.rs/egui/0.37.0/egui/) and
[muda menu accelerators](https://docs.rs/muda/0.21.2/muda/accelerator/)
under MIT or Apache-2.0. No new dependencies.
