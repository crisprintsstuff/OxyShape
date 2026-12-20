use eframe::egui;
use glam::{Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    Project, Row,
    sdf::{MAX_SIZE, Shape, SplinePoints},
};

use crate::editor::{Item, Selection, item};

pub struct SplinePlacement {
    controls: SplinePoints,
    center: Vec3,
    rotation: Quat,
    scale: f32,
}

impl SplinePlacement {
    pub fn selected(project: &Project, selection: Selection) -> Option<Self> {
        if !selection.has_geometry(project) {
            return None;
        }
        let Selection(row, child) = selection;
        let (primitive, parent) = match (project.rows.get(row)?, child) {
            (Row::Shape { primitive, .. }, None) => (*primitive, None),
            (Row::Group { group, members, .. }, Some(index)) => {
                (members.get(index)?.primitive, Some(*group))
            }
            _ => return None,
        };
        let Shape::Spline { controls, .. } = primitive.shape else {
            return None;
        };
        let rotation = primitive.shape.rotation();
        Some(Self {
            controls,
            center: parent.map_or(primitive.center, |group| group.to_world(primitive.center)),
            rotation: parent.map_or(rotation, |group| group.rotation() * rotation),
            scale: parent.map_or(1.0, |group| group.scale),
        })
    }

    fn world(&self, control: Vec3) -> Vec3 {
        self.center + self.rotation * (control * self.scale)
    }

    fn projected(&self, camera: &Camera, rect: egui::Rect) -> Vec<Option<egui::Pos2>> {
        self.controls
            .as_slice()
            .iter()
            .map(|&point| {
                camera
                    .project(self.world(point), vec2(rect.width(), rect.height()))
                    .map(|pixel| rect.min + egui::vec2(pixel.x, pixel.y))
            })
            .collect()
    }

    pub fn paint(&self, ui: &egui::Ui, camera: &Camera, rect: egui::Rect, selected: usize) {
        let painter = ui.painter().with_clip_rect(rect);
        let points = self.projected(camera, rect);
        let line = egui::Stroke::new(1.5, egui::Color32::from_rgb(133, 202, 230));
        for pair in points.windows(2) {
            if let [Some(first), Some(second)] = pair {
                painter.line_segment([*first, *second], line);
            }
        }
        for (index, point) in points.into_iter().enumerate() {
            if let Some(point) = point {
                let fill = if index == selected {
                    crate::ACCENT
                } else {
                    line.color
                };
                painter.circle_filled(point, 5.0, fill);
                painter.circle_stroke(
                    point,
                    5.0,
                    egui::Stroke::new(1.0, egui::Color32::from_black_alpha(160)),
                );
            }
        }
    }

    pub fn hit(&self, camera: &Camera, rect: egui::Rect, pointer: egui::Pos2) -> Option<PointDrag> {
        let (index, _) = self
            .projected(camera, rect)
            .into_iter()
            .enumerate()
            .filter_map(|(i, point)| point.map(|p| (i, p.distance_sq(pointer))))
            .filter(|&(_, distance)| distance < 9.0 * 9.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let local = self.controls.as_slice()[index];
        let scale = camera.world_per_pixel(self.world(local), rect.height()) / self.scale;
        let inverse = self.rotation.conjugate();
        let up = camera.up();
        let right = camera.forward().cross(up);
        Some(PointDrag {
            index,
            local,
            horizontal: inverse * right * scale,
            vertical: inverse * -up * scale,
        })
    }
}

#[derive(Clone, Copy)]
pub struct PointDrag {
    pub index: usize,
    local: Vec3,
    horizontal: Vec3,
    vertical: Vec3,
}

impl PointDrag {
    pub fn apply(self, project: &mut Project, selection: Selection, delta: egui::Vec2) {
        let Some(Item::Shape(primitive, ..)) = item(project, selection) else {
            return;
        };
        if let Shape::Spline { controls, .. } = &mut primitive.shape
            && let Some(point) = controls.as_mut_slice().get_mut(self.index)
        {
            let limit = Vec3::splat(MAX_SIZE);
            *point = (self.local + self.horizontal * delta.x + self.vertical * delta.y)
                .clamp(-limit, limit);
        }
    }
}
