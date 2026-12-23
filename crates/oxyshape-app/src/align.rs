//! Align editable sources in world space. Generated copies follow their
//! source, just as they do during a shared gizmo drag.
use crate::{editor::Selection, session::Snapshot};
use eframe::egui::{self, emath::Rangef};
use glam::Vec3;
use oxyshape_core::{
    Aabb, Project, Row,
    sdf::{EdgeProfile, GroupTransform, Operation, Shape},
};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Min,
    Center,
    Max,
    Distribute,
}

impl Mode {
    fn coordinate(self, span: Rangef) -> f32 {
        match self {
            Self::Min => span.min,
            Self::Center | Self::Distribute => span.center(),
            Self::Max => span.max,
        }
    }
}

pub struct Command {
    axis: Vec3,
    mode: Mode,
}

pub fn controls(ui: &mut egui::Ui, count: usize) -> Option<Command> {
    let mut command = None;
    ui.heading("Align & distribute");
    ui.weak("World axes · Source bounds").on_hover_text(
        "Measure each source before arrays and symmetry. Groups include enabled members and cutters.",
    );
    egui::Grid::new("align")
        .min_col_width(0.)
        .spacing([5., 3.])
        .show(ui, |ui| {
            for (name, axis) in [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)] {
                ui.strong(name);
                for (mode, label, hint) in [
                    (
                        Mode::Min,
                        "Min",
                        "Align minimum edges to the selection minimum",
                    ),
                    (
                        Mode::Center,
                        "Center",
                        "Align centers to the middle of the selection bounds",
                    ),
                    (
                        Mode::Max,
                        "Max",
                        "Align maximum edges to the selection maximum",
                    ),
                    (
                        Mode::Distribute,
                        "Distribute",
                        "Space centers evenly. Keep the outermost centers fixed",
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
    command
}

impl Command {
    pub fn apply(self, doc: &mut Snapshot) -> Result<String, String> {
        if doc.protected() {
            return Err("Unlock the selection before arranging it.".into());
        }
        let distribute = self.mode == Mode::Distribute;
        if !doc.selected.multi() || (distribute && doc.selected.len() < 3) {
            return Err("Select two rows to align or three to distribute.".into());
        }
        let project = &doc.project;
        let mut rows = Vec::new();
        let mut bounds = Rangef::NOTHING;
        for id in doc.selected.iter() {
            let Some(span) = source_span(project, id, self.axis) else {
                return Err(
                    "Select enabled shapes or groups with geometry. Deselect Shell steps.".into(),
                );
            };
            bounds = bounds.union(span);
            rows.push((id, span));
        }

        if distribute {
            // Break ties in stack order without changing either stack or selection.
            rows.sort_by(|(a, x), (b, y)| x.center().total_cmp(&y.center()).then(a.cmp(b)));
        }
        let last = rows.len() - 1;
        let centers = Rangef::new(rows[0].1.center(), rows[last].1.center());
        let mut next = project.clone();
        for (i, (id, span)) in rows.into_iter().enumerate() {
            let target = if distribute {
                if i == 0 || i == last {
                    continue;
                }
                centers.min + centers.span() * (i as f32 / last as f32)
            } else {
                self.mode.coordinate(bounds)
            };
            let offset = target - self.mode.coordinate(span);
            // Avoid history entries for roundoff on a repeated command.
            if offset.abs() <= 4. * f32::EPSILON * span.min.abs().max(span.max.abs()).max(1.) {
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
        Ok(if distribute {
            "Distributed centers."
        } else {
            "Aligned selection."
        }
        .into())
    }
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
