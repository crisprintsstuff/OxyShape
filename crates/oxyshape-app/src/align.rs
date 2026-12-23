//! Align editable sources in world space. Generated copies follow their
//! source, just as they do during a shared gizmo drag.
use crate::{
    editor::{Selection, primitive_name},
    selection::SelectionSet,
    session::Snapshot,
};
use eframe::egui::{self, emath::Rangef};
use glam::Vec3;
use oxyshape_core::{
    Aabb, Project, Row,
    sdf::{EdgeProfile, GroupTransform, Operation, Shape},
};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Target {
    #[default]
    Selection,
    Active,
}

// Include the one-based stack path so identical or unnamed rows remain distinct.
fn active_label(project: &Project, id: Selection) -> Option<String> {
    let row = id.get(project)?;
    let name = row
        .name()
        .unwrap_or_else(|| row.primitive().map_or("Group", primitive_name));
    let mut path: Vec<_> = std::iter::once(id)
        .chain(id.ancestors())
        .map(|id| (id.index() + 1).to_string())
        .collect();
    path.reverse();
    Some(format!("{} · {name}", path.join(".")))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Min,
    Center,
    Max,
    Distribute,
    EqualGaps,
    ExactGap(f32),
}

impl Mode {
    fn coordinate(self, span: Rangef) -> f32 {
        match self {
            Self::Min | Self::EqualGaps | Self::ExactGap(_) => span.min,
            Self::Center | Self::Distribute => span.center(),
            Self::Max => span.max,
        }
    }
}

pub struct Command {
    axis: Vec3,
    mode: Mode,
}

pub fn controls(
    ui: &mut egui::Ui,
    project: &Project,
    selected: &SelectionSet,
    target: &mut Target,
    gap: &mut f32,
) -> Option<Command> {
    let count = selected.len();
    let mut command = None;
    let axes = [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)];
    ui.heading("Align & distribute");
    ui.weak("World axes · Source bounds").on_hover_text(
        "Measure each source before arrays and symmetry. Groups include enabled members and cutters.",
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Align to");
        ui.selectable_value(target, Target::Selection, "Selection")
            .on_hover_text("Use the combined bounds of all selected objects.");
        ui.selectable_value(target, Target::Active, "Active")
            .on_hover_text("Min, Center and Max keep the last selected object fixed.");
    });
    let active = *target == Target::Active;
    if active && let Some(label) = selected.active().and_then(|id| active_label(project, id)) {
        ui.add(egui::Label::new(format!("Reference  {label}")).truncate())
            .on_hover_text("Select the reference last. Distribution uses the whole selection.");
    }
    let reference = if active { "active object" } else { "selection" };
    egui::Grid::new("align")
        .min_col_width(0.)
        .spacing([5., 3.])
        .show(ui, |ui| {
            for (name, axis) in axes {
                ui.strong(name);
                for (mode, label, hint) in [
                    (
                        Mode::Min,
                        "Min",
                        format!("Align low edges to the {reference} minimum"),
                    ),
                    (
                        Mode::Center,
                        "Center",
                        format!("Align centers to the {reference} center"),
                    ),
                    (
                        Mode::Max,
                        "Max",
                        format!("Align high edges to the {reference} maximum"),
                    ),
                    (
                        Mode::Distribute,
                        "Distribute",
                        "Space all selected centers evenly. Keep the outermost centers fixed"
                            .into(),
                    ),
                ] {
                    if ui
                        .add_enabled(
                            count >= 3 || mode != Mode::Distribute,
                            egui::Button::new(label),
                        )
                        .on_hover_text(format!("{hint} along {name}."))
                        .on_disabled_hover_text("Select at least three rows to distribute centers.")
                        .clicked()
                    {
                        command = Some(Command { axis, mode });
                    }
                }
                ui.end_row();
            }
        });
    ui.separator();
    let mut gap_buttons = |ui: &mut egui::Ui, mode: Mode, hint: &str| {
        for (name, axis) in axes {
            if ui
                .add_enabled(
                    count >= 3 || mode != Mode::EqualGaps,
                    egui::Button::new(name).min_size(egui::vec2(28., 20.)),
                )
                .on_hover_text(format!("{hint} along {name}."))
                .on_disabled_hover_text("Select at least three rows to equalize gaps.")
                .clicked()
            {
                command = Some(Command { axis, mode });
            }
        }
        ui.end_row();
    };
    egui::Grid::new("edge_spacing")
        .min_col_width(0.)
        .spacing([5., 3.])
        .show(ui, |ui| {
            ui.label("Equal gaps");
            gap_buttons(
                ui,
                Mode::EqualGaps,
                "Keep both ends fixed and equalize the gaps",
            );
            ui.horizontal(|ui| {
                ui.label("Gap");
                ui.add_sized(
                    [66., 20.],
                    egui::DragValue::new(gap)
                        .speed(0.01)
                        .max_decimals(4)
                        .update_while_editing(false),
                )
                .on_hover_text("Edge gap in model units. Zero places adjacent bounds in contact.");
            });
            gap_buttons(
                ui,
                Mode::ExactGap(*gap),
                "Keep the first object fixed and apply this gap",
            );
        });
    command
}

impl Command {
    pub fn apply(self, doc: &mut Snapshot, target: Target) -> Result<String, String> {
        if doc.protected() {
            return Err("Unlock the selection before arranging it.".into());
        }
        let fixed_ends = matches!(self.mode, Mode::Distribute | Mode::EqualGaps);
        if !doc.selected.multi() || (fixed_ends && doc.selected.len() < 3) {
            return Err("Select two rows to align or set a gap, or three to distribute.".into());
        }
        let reference = match (target, self.mode) {
            (Target::Active, Mode::Min | Mode::Center | Mode::Max) => doc.selected.active(),
            _ => None,
        };
        let project = &doc.project;
        let mut rows = Vec::new();
        let mut bounds = Rangef::NOTHING;
        for id in doc.selected.iter() {
            let Some(span) = source_span(project, id, self.axis) else {
                return Err(
                    "Select enabled shapes or groups with geometry. Deselect Shell steps.".into(),
                );
            };
            if reference == Some(id) {
                // Keep the reference out of the move list, even under transformed parents.
                bounds = span;
                continue;
            }
            if reference.is_none() {
                bounds = bounds.union(span);
            }
            rows.push((id, span));
        }

        if fixed_ends || matches!(self.mode, Mode::ExactGap(_)) {
            // Break ties in stack order without changing either stack or selection.
            rows.sort_by(|(a, x), (b, y)| x.center().total_cmp(&y.center()).then(a.cmp(b)));
        }
        let last = rows.len() - 1;
        let first = rows[0].1;
        let end = rows[last].1;
        let gap = match self.mode {
            Mode::EqualGaps => equal_gap(&rows, bounds)?,
            Mode::ExactGap(value) if value.is_finite() && value >= 0. => f64::from(value),
            Mode::ExactGap(_) => return Err("Enter a finite gap of zero or more.".into()),
            _ => 0.,
        };
        let mut next = project.clone();
        let mut edge = f64::from(first.max);
        for (i, (id, span)) in rows.into_iter().enumerate() {
            let offset = match self.mode {
                Mode::Distribute if i == 0 || i == last => continue,
                Mode::Distribute => {
                    first.center() + (end.center() - first.center()) * (i as f32 / last as f32)
                        - span.center()
                }
                Mode::EqualGaps | Mode::ExactGap(_) => {
                    if i == 0 || (fixed_ends && i == last) {
                        continue;
                    }
                    // Accumulate target edges in double precision across a long stack.
                    let offset = edge + gap - f64::from(span.min);
                    edge = f64::from(span.max) + offset;
                    offset as f32
                }
                mode => mode.coordinate(bounds) - mode.coordinate(span),
            };
            // Avoid history entries for roundoff on a repeated command.
            if offset.abs() <= tolerance(span) {
                continue;
            }
            let delta = id.transform(project).inverse_delta(self.axis * offset);
            match id.get_mut(&mut next).unwrap() {
                Row::Shape { primitive, .. } => primitive.center += delta,
                Row::Group { group, .. } => group.center += delta,
            }
        }
        if next == *project {
            return Ok("Selection already arranged.".into());
        }
        if !next.valid() {
            return Err("Placement exceeds the model limits. No rows moved.".into());
        }
        doc.project = next;
        Ok(match self.mode {
            Mode::Distribute => "Distributed centers.".into(),
            Mode::EqualGaps | Mode::ExactGap(_) => format!("Edge gap: {gap:.4} model units."),
            _ => "Aligned selection.".into(),
        })
    }
}

// Overlaps subtract from the space between the two fixed end objects.
fn equal_gap(rows: &[(Selection, Rangef)], bounds: Rangef) -> Result<f64, String> {
    let free: f64 = rows
        .windows(2)
        .map(|pair| f64::from(pair[1].1.min) - f64::from(pair[0].1.max))
        .sum();
    if free < -f64::from(tolerance(bounds)) {
        return Err("Not enough room between the ends. Set a gap to move the last row too.".into());
    }
    Ok(free.max(0.) / (rows.len() - 1) as f64)
}

fn tolerance(span: Rangef) -> f32 {
    4. * f32::EPSILON * span.min.abs().max(span.max.abs()).max(1.)
}

pub fn source_bounds(project: &Project, id: Selection) -> Option<Aabb> {
    let [x, y, z] = Vec3::AXES.map(|axis| source_span(project, id, axis));
    let (x, y, z) = (x?, y?, z?);
    Some(Aabb {
        min: Vec3::new(x.min, y.min, z.min),
        max: Vec3::new(x.max, y.max, z.max),
    })
}

// Use identical geometry and eligibility for alignment and viewport dimensions.
fn source_span(project: &Project, id: Selection, axis: Vec3) -> Option<Rangef> {
    let row = id.get(project)?;
    if !id.has_geometry(project)
        || !id
            .ancestors()
            .all(|a| a.get(project).is_some_and(Row::enabled))
    {
        return None;
    }
    let span = measure(row, id.transform(project), axis);
    (span.min <= span.max).then_some(span)
}

fn measure(row: &Row, world: GroupTransform, axis: Vec3) -> Rangef {
    if !row.enabled() || matches!(row.operation(), Operation::Shell { .. }) {
        return Rangef::NOTHING;
    }
    match row {
        Row::Group { group, members, .. } => {
            let parent = world.child(*group);
            members
                .iter()
                .map(|member| measure(member, parent, axis))
                .fold(Rangef::NOTHING, Rangef::union)
        }
        Row::Shape { primitive, .. } => {
            let (p, rotation) = world.transform_shape(*primitive);
            let center = p.center.dot(axis);
            let local = projection(p.shape, (rotation.conjugate() * axis) * p.local_scale);
            Rangef::new(center + local.min, center + local.max)
        }
    }
}

// Project onto one world axis in shape coordinates. Projecting the corners
// of a local bounding box would leave gaps on rotated cylinders and fillets.
fn projection(shape: Shape, direction: Vec3) -> Rangef {
    let d = direction.abs();
    let radial = d.x.hypot(d.z);
    let ball = d.length();
    let half = match shape {
        Shape::Sphere { radius } => radius * ball,
        Shape::Capsule { radius, length, .. } => radius * ball + d.y * length * 0.5,
        Shape::Box { size, .. } => d.dot(size * 0.5),
        Shape::RoundedBox { size, rounding, .. } => d.dot(size * 0.5 - rounding) + rounding * ball,
        Shape::ChamferedBox { size, width, .. } => {
            d.dot(size * 0.5 - width) + width * d.max_element()
        }
        Shape::Cylinder { radius, height, .. } => radial * radius + d.y * height * 0.5,
        Shape::ProfiledCylinder {
            radius,
            height,
            profile,
            width,
            ..
        } => {
            let edge = match profile {
                EdgeProfile::Fillet => ball,
                EdgeProfile::Chamfer => radial.max(d.y),
            };
            radial * (radius - width) + d.y * (height * 0.5 - width) + width * edge
        }
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            ..
        } => {
            let y = direction.y * height * 0.5;
            return Rangef::point(-y)
                .expand(bottom_radius * radial)
                .union(Rangef::point(y).expand(top_radius * radial));
        }
        Shape::Spline {
            controls, radius, ..
        } => {
            let (points, radii) = controls.sweep_samples(radius);
            let uniform = controls.radius_at(0, radius).unwrap();
            return points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let r = radii.as_ref().map_or(uniform, |rs| rs[i]);
                    Rangef::point(p.dot(direction)).expand(r * ball)
                })
                .fold(Rangef::NOTHING, Rangef::union);
        }
    };
    Rangef::new(-half, half)
}

#[cfg(test)]
mod tests;
