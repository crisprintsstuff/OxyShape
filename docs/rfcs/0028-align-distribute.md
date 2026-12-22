# RFC 0028 · Align and distribute

**Status** · Implemented in the OxyShape desktop editor.

## Placement

Use the [multi-selection](0025-multi-selection.md) panel to align two
or more source rows along world X, Y or Z. Place each minimum at the
smallest selected minimum, each maximum at the largest selected maximum,
or each center at the midpoint of the combined bounds. Measure all rows
before moving any of them. The local gizmo toggle has no effect.

For three or more rows, **Distribute** sorts their projected centers
along the chosen axis. Use stack order for ties. Keep both endpoints
fixed and interpolate the interior centers at equal intervals. A zero
span leaves the selection in place. The stack order, selection order and
active row stay intact.

## Source bounds

A cutter may have no visible surface, and a group's pivot may be well
outside its members. Measure the uncombined source geometry, including
enabled cutters and paint volumes. Take the union of member intervals
for a group. Omit disabled branches and unary Shell steps. Follow the
gizmo's source convention for arrays and symmetry. Repeated and mirrored
instances follow their source without contributing extra intervals.

Project the world axis into each primitive's rotated, scaled coordinates.
Use the projected extent of the shape, including rounded or chamfered
edges. Tapered cylinders use the union of the two projected end disks.
For a spline use the shared sweep samples and their radii. The extremes
of each linearly tapered segment occur on its endpoint balls.

Convert each world offset through the inverse parent rotation and scale
and change only the selected center. Validate the complete candidate
before recording one edit. Reject a selection containing a protected
row, a disabled source, a Shell step or a group without measurable
members. Existing undo, preview, project and interchange paths handle
the result. No new dependency, setting or format version is required.

## Verification and sources

Check all axes with unequal sizes, nested transforms, a stretched
rotated cutter, array and mirror settings, overlapping centers and a
full 64-row stack. Verify locks, invalid placements, undo and redo.
Save and reopen four aligned groups, export an editable OxyBrush project
and compare the reimported group transforms, primitives, styles and GLB.

Original OxyShape controls, projection calculations, test models and
screenshot. Uses [egui 0.37](https://docs.rs/egui/0.37.0/egui/) and
the existing OxyBrush [group transforms](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/hierarchy.rs)
and [sweep sampling](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/a2bde7c0435551b2bf8a82b45b0309c8a070f4c7/crates/oxy-mesh/src/sdf/spline.rs)
under MIT or Apache-2.0.
