//! Mirror editing and screen-space guides. Mirrors always use world axes.
use eframe::egui::{self, Color32, Painter, Rect, Stroke};
use glam::{Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    MirrorPlane, Row,
    sdf::{Group, MAX_POSITION},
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

pub fn controls(
    ui: &mut egui::Ui,
    mirror: &mut Option<MirrorPlane>,
    center: &mut Vec3,
    parent: Option<&Group>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Mirror")
            .on_hover_text("Reflect this operand across a world plane through the origin.");
        ui.selectable_value(mirror, None, "Off")
            .on_hover_text("Disable this operand’s mirror.");
        for (plane, label) in PLANES.into_iter().zip(LABELS) {
            ui.selectable_value(mirror, Some(plane), label)
                .on_hover_text(format!("Mirror across world {label} = 0"));
        }
        if let Some(axis) = PLANES.iter().position(|p| Some(*p) == *mirror) {
            let next = centered(*center, parent, axis);
            if ui
                .add_enabled(next.is_some(), egui::Button::new("Center"))
                .on_hover_text(format!(
                    "Move the pivot onto world {} = 0. Keep the other world coordinates.",
                    LABELS[axis]
                ))
                .on_disabled_hover_text(
                    "The pivot is already on the plane or the move exceeds the position limit.",
                )
                .clicked()
                && let Some(next) = next
            {
                *center = next;
            }
        }
    });
}

struct Guides {
    pivot: Vec3,
    own: Option<MirrorPlane>,
    inherited: Option<MirrorPlane>,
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
                own: *mirror,
                inherited: None,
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
                        own: member.mirror,
                        inherited: *mirror,
                    })
                } else {
                    Some(Self {
                        pivot: group.center,
                        own: *mirror,
                        inherited: None,
                    })
                }
            }
            _ => None,
        }
    }

    fn axes(&self) -> impl Iterator<Item = usize> {
        PLANES.into_iter().enumerate().filter_map(|(axis, plane)| {
            (Some(plane) == self.own || Some(plane) == self.inherited).then_some(axis)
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
    for axis in guides.axes() {
        let mut middle = guides.pivot;
        middle[axis] = 0.0;
        let radius =
            camera.world_per_pixel(middle, rect.height()) * (rect.height() * 0.22).min(142.0);
        let u = Vec3::AXES[(axis + 1) % 3] * radius;
        let v = Vec3::AXES[(axis + 2) % 3] * radius;
        let project = |p| {
            camera
                .project(p, vec2(rect.width(), rect.height()))
                .filter(|p| p.is_finite())
                .map(|p| rect.min + egui::vec2(p.x, p.y))
        };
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

#[cfg(test)]
mod tests;
