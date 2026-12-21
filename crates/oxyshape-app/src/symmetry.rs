//! World-space operand symmetry and screen-space guides.
use eframe::egui::{self, Color32, Painter, Rect, Stroke};
use glam::{Mat3, Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    Axis, MirrorPlane, Project, Row, instance_count, operand_symmetry,
    sdf::{
        BlendProfile, Group, MAX_POSITION, MAX_RADIAL_REPETITIONS, MAX_SIZE,
        MAX_SYMMETRY_EVALUATIONS, OperandSymmetry,
    },
};

use crate::{editor::Selection, gizmo::COLORS, session::Snapshot};

const PLANES: [MirrorPlane; 3] = [MirrorPlane::X, MirrorPlane::Y, MirrorPlane::Z];
const LABELS: [&str; 3] = ["X", "Y", "Z"];

/// Move only along the plane normal. A member stores its center in group space.
fn centered(center: Vec3, parent: Option<&Group>, axis: usize) -> Option<Vec3> {
    let mut next = center;
    if let Some(group) = parent {
        let distance = group.to_world(center)[axis];
        // A round trip through the parent rotation can leave a tiny residual.
        if distance.abs() <= 4.0 * f32::EPSILON * group.center[axis].abs().max(1.0) {
            return None;
        }
        let offset = Vec3::AXES[axis] * distance;
        next -= group.rotation().conjugate() * offset / group.scale;
    } else {
        next[axis] = 0.0;
    }
    (next != center && next.is_finite() && next.abs().max_element() <= MAX_POSITION).then_some(next)
}

/// Split the active stack cost into fixed work and work per selected copy.
/// The shared engine validates the entire stack again when an edit commits.
pub fn copy_limit(project: &Project, selection: Selection) -> u8 {
    let mut fixed = 0;
    let mut per_copy = 0;
    for (row, operand) in project.rows.iter().enumerate() {
        let outer_instances = instance_count(operand.array());
        let mut count = |child, copies, parent_copies, instances| {
            let factor = outer_instances * instances;
            if selection == Selection(row, child) {
                per_copy += parent_copies * factor;
            } else if selection == Selection(row, None) {
                per_copy += copies * factor;
            } else {
                fixed += copies * parent_copies * factor;
            }
        };
        match operand {
            Row::Shape {
                primitive, mirror, ..
            } if primitive.enabled => {
                count(
                    None,
                    usize::from(operand_symmetry(primitive.symmetry, *mirror).copies()),
                    1,
                    1,
                );
            }
            Row::Group {
                group,
                members,
                mirror,
                ..
            } if group.enabled => {
                let outer = usize::from(operand_symmetry(group.symmetry, *mirror).copies());
                for (index, m) in members
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.primitive.enabled)
                {
                    count(
                        Some(index),
                        usize::from(operand_symmetry(m.primitive.symmetry, m.mirror).copies()),
                        outer,
                        instance_count(m.array),
                    );
                }
            }
            _ => {}
        }
    }
    MAX_SYMMETRY_EVALUATIONS
        .saturating_sub(fixed)
        .checked_div(per_copy)
        .unwrap_or(usize::MAX)
        .clamp(1, usize::from(MAX_RADIAL_REPETITIONS)) as u8
}

pub fn controls(
    ui: &mut egui::Ui,
    legacy: &mut Option<MirrorPlane>,
    symmetry: &mut OperandSymmetry,
    center: &mut Vec3,
    parent: Option<&Group>,
    limit: u8,
) {
    use OperandSymmetry::{Mirror, Radial};
    let before = operand_symmetry(*symmetry, *legacy);
    let mut value = before;
    ui.horizontal_wrapped(|ui| {
        ui.label("Symmetry");
        ui.selectable_value(&mut value, OperandSymmetry::None, "Off");
        let mirror = matches!(value, Mirror { .. });
        let radial = matches!(value, Radial { .. });
        if ui
            .add_enabled(limit >= 2, egui::Button::selectable(mirror, "Mirror"))
            .on_hover_text("Reflect across a world plane through the origin.")
            .on_disabled_hover_text("Reduce other copies to make room for a reflection.")
            .clicked()
            && !mirror
        {
            let axis = if let Radial { axis, .. } = value {
                axis
            } else {
                Axis::X
            };
            value = Mirror {
                axis,
                width: 0.0,
                profile: BlendProfile::Smooth,
            };
        }
        let tip = "Repeat around a world axis through the origin. \
                   Move the pivot off the axis to spread copies apart.";
        if ui
            .selectable_label(radial, "Radial")
            .on_hover_text(tip)
            .clicked()
            && !radial
        {
            let axis = if let Mirror { axis, .. } = value {
                axis
            } else {
                Axis::Y
            };
            value = Radial {
                axis,
                repetitions: 6.min(limit),
            };
        }
    });
    match &mut value {
        OperandSymmetry::None => {}
        Radial { axis, repetitions } => {
            ui.horizontal_wrapped(|ui| {
                axis_controls(ui, axis);
                ui.label("Copies");
                ui.add(
                    egui::DragValue::new(repetitions)
                        .range(1..=limit)
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .speed(0.1),
                )
                .on_hover_text("Total around a full turn, including the original.");
                if limit < MAX_RADIAL_REPETITIONS {
                    ui.weak(format!("≤ {limit}")).on_hover_text(format!(
                        "Member and group copies multiply. The active stack allows {MAX_SYMMETRY_EVALUATIONS} primitive evaluations."
                    ));
                }
            });
        }
        Mirror {
            axis,
            width,
            profile,
        } => {
            ui.horizontal_wrapped(|ui| {
                let index = axis_controls(ui, axis);
                let next = centered(*center, parent, index);
                if ui
                    .add_enabled(next.is_some(), egui::Button::new("Center"))
                    .on_hover_text(format!(
                        "Move the pivot onto world {} = 0. Keep the other world coordinates.",
                        LABELS[index]
                    ))
                    .on_disabled_hover_text(
                        "The pivot is already on the plane or the move exceeds the position limit.",
                    )
                    .clicked()
                    && let Some(next) = next
                {
                    *center = next;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Seam");
                let tip = "Blend the reflected copies in model units. \
                           Zero keeps a sharp join. The Boolean blend is separate.";
                ui.add(
                    egui::DragValue::new(width)
                        .range(0.0..=MAX_SIZE)
                        .update_while_editing(false)
                        .speed(0.005)
                        .max_decimals(3),
                )
                .on_hover_text(tip);
                ui.selectable_value(profile, BlendProfile::Smooth, "Smooth");
                ui.selectable_value(profile, BlendProfile::Chamfer, "Chamfer");
            });
        }
    }
    if value != before {
        // Keep ordinary hard mirrors readable by earlier versions.
        (*legacy, *symmetry) = match value {
            Mirror {
                axis,
                width: 0.0,
                profile: BlendProfile::Smooth,
            } => (
                PLANES.into_iter().find(|p| p.axis() == axis),
                OperandSymmetry::None,
            ),
            _ => (None, value),
        };
    }
}

fn axis_controls(ui: &mut egui::Ui, axis: &mut Axis) -> usize {
    ui.label("Axis");
    for (plane, label) in PLANES.into_iter().zip(LABELS) {
        ui.selectable_value(axis, plane.axis(), label);
    }
    axis_index(*axis)
}

fn axis_index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

// The engine transforms samples into operand space. Its orthogonal
// inverse maps a point on the original back to the visible copy.
fn placement(symmetry: OperandSymmetry, copy: u8) -> Mat3 {
    let [x, y, z] = Vec3::AXES.map(|v| symmetry.sample(v, Vec3::ZERO, copy));
    Mat3::from_cols(x, y, z).transpose()
}

pub fn copies(member: OperandSymmetry, group: OperandSymmetry) -> impl Iterator<Item = Mat3> {
    let repeated_plane = matches!((member, group),
        (OperandSymmetry::Mirror { axis: a, .. }, OperandSymmetry::Mirror { axis: b, .. }) if a == b);
    let count = if repeated_plane { 1 } else { group.copies() };
    (0..count).flat_map(move |g| {
        let outer = placement(group, g);
        (0..member.copies()).map(move |m| outer * placement(member, m))
    })
}

struct Guides {
    pivot: Vec3,
    own: OperandSymmetry,
    inherited: OperandSymmetry,
}

impl Guides {
    fn selected(doc: &Snapshot) -> Option<Self> {
        let selection @ Selection(row, child) = doc.selected?;
        if !selection.has_geometry(&doc.project) {
            return None;
        }
        match doc.project.rows.get(row)? {
            Row::Shape {
                primitive, mirror, ..
            } if primitive.enabled => Some(Self {
                pivot: primitive.center,
                own: operand_symmetry(primitive.symmetry, *mirror),
                inherited: OperandSymmetry::None,
            }),
            Row::Group {
                group,
                members,
                mirror,
                ..
            } if group.enabled => {
                if let Some(index) = child {
                    let member = members.get(index)?;
                    member.primitive.enabled.then(|| Self {
                        pivot: group.to_world(member.primitive.center),
                        own: operand_symmetry(member.primitive.symmetry, member.mirror),
                        inherited: operand_symmetry(group.symmetry, *mirror),
                    })
                } else {
                    Some(Self {
                        pivot: group.center,
                        own: operand_symmetry(group.symmetry, *mirror),
                        inherited: OperandSymmetry::None,
                    })
                }
            }
            _ => None,
        }
    }

    fn axes(&self) -> impl Iterator<Item = usize> {
        PLANES.into_iter().enumerate().filter_map(|(axis, plane)| {
            [self.own, self.inherited]
                .into_iter()
                .any(|sym| matches!(sym, OperandSymmetry::Mirror {axis: a,..} if a == plane.axis()))
                .then_some(axis)
        })
    }
}

pub fn paint(painter: &Painter, rect: Rect, camera: &Camera, doc: &Snapshot) {
    let Some(guides) = Guides::selected(doc) else {
        return;
    };
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return;
    }
    let painter = painter.with_clip_rect(rect);
    let project = |p| {
        camera
            .project(p, vec2(rect.width(), rect.height()))
            .filter(|p| p.is_finite())
            .map(|p| rect.min + egui::vec2(p.x, p.y))
    };
    for sym in [guides.own, guides.inherited] {
        if let OperandSymmetry::Radial { axis, repetitions } = sym {
            draw_orbit(&painter, project, guides.pivot, axis, repetitions);
        }
    }
    for axis in guides.axes() {
        let mut middle = guides.pivot;
        middle[axis] = 0.0;
        let radius =
            camera.world_per_pixel(middle, rect.height()) * (rect.height() * 0.22).min(142.0);
        let u = Vec3::AXES[(axis + 1) % 3] * radius;
        let v = Vec3::AXES[(axis + 2) % 3] * radius;
        let [Some(a), Some(b), Some(c), Some(d)] = [
            middle - u - v,
            middle + u - v,
            middle + u + v,
            middle - u + v,
        ]
        .map(project) else {
            continue;
        };
        let color = COLORS[axis];
        let corners = [a, b, c, d];
        // Keep the guide legible on a surface close to the axis color.
        let shadow = Stroke::new(3.0, Color32::from_black_alpha(115));
        painter.add(egui::Shape::closed_line(corners.to_vec(), shadow));
        painter.add(egui::Shape::convex_polygon(
            corners.to_vec(),
            color.gamma_multiply(0.09),
            Stroke::new(1.4, color),
        ));
        let top = corners
            .into_iter()
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        let label = Rect::from_center_size(top - egui::vec2(0., 12.), egui::vec2(46., 19.));
        painter.rect_filled(label, 4., Color32::from_black_alpha(195));
        painter.text(
            label.center(),
            egui::Align2::CENTER_CENTER,
            format!("{} = 0", LABELS[axis]),
            egui::FontId::proportional(12.),
            color,
        );
        if let [Some(start), Some(end)] = [guides.pivot, middle * 2.0 - guides.pivot].map(project)
            && start.distance(end) > 12.0
        {
            painter.line_segment([start, end], shadow);
            painter.line_segment([start, end], Stroke::new(1.2, color));
            painter.circle(
                end,
                4.5,
                Color32::from_black_alpha(150),
                Stroke::new(1.6, color),
            );
        }
    }
}

fn draw_orbit(
    painter: &Painter,
    project: impl Fn(Vec3) -> Option<egui::Pos2>,
    pivot: Vec3,
    axis: Axis,
    repetitions: u8,
) {
    let color = COLORS[axis_index(axis)];
    let normal = axis.vector();
    let center = pivot * normal;
    let Some(origin) = project(center) else {
        return;
    };
    let ring: Option<Vec<_>> = (0..64)
        .map(|i| {
            let turn = std::f32::consts::TAU * i as f32 / 64.;
            project(Quat::from_axis_angle(normal, turn) * pivot)
        })
        .collect();
    let Some(ring) = ring else { return };
    if ring.iter().all(|p| p.distance(origin) < 6.) {
        return;
    }
    let shadow = Color32::from_black_alpha(160);
    painter.add(egui::Shape::closed_line(
        ring.clone(),
        Stroke::new(2.8, shadow),
    ));
    painter.add(egui::Shape::closed_line(ring, Stroke::new(1.2, color)));
    painter.circle(origin, 3., shadow, Stroke::new(1., color));
    let radial = OperandSymmetry::Radial { axis, repetitions };
    for copy in 1..repetitions {
        if let Some(pos) = project(placement(radial, copy) * pivot) {
            painter.circle(pos, 4.5, shadow, Stroke::new(1.6, color));
        }
    }
}

#[cfg(test)]
mod tests;
