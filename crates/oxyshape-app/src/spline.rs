use eframe::egui;
use glam::{Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    Project, Row,
    sdf::{MAX_SIZE, MAX_SPLINE_CONTROLS, Shape, SplinePoints},
};

use crate::editor::{Item, Selection, item};

pub struct SplinePlacement {
    controls: SplinePoints,
    radius: f32,
    center: Vec3,
    rotation: Quat,
    scale: Vec3,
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
        let Shape::Spline {
            controls, radius, ..
        } = primitive.shape
        else {
            return None;
        };
        let rotation = primitive.shape.rotation();
        Some(Self {
            controls,
            radius,
            center: parent.map_or(primitive.center, |group| group.to_world(primitive.center)),
            rotation: parent.map_or(rotation, |group| group.rotation() * rotation),
            scale: primitive.local_scale * parent.map_or(1.0, |group| group.scale),
        })
    }

    pub fn point_shortcut(&self, ctx: &egui::Context) -> Option<usize> {
        use egui::Key::*;
        let keys: [_; MAX_SPLINE_CONTROLS] = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8];
        ctx.input_mut(|input| {
            keys[..self.controls.as_slice().len()]
                .iter()
                .position(|&key| input.consume_key(egui::Modifiers::NONE, key))
        })
    }

    fn world(&self, control: Vec3) -> Vec3 {
        self.center + self.rotation * (control * self.scale)
    }

    fn project(&self, camera: &Camera, rect: egui::Rect, local: Vec3) -> Option<egui::Pos2> {
        camera
            .project(self.world(local), vec2(rect.width(), rect.height()))
            .map(|pixel| rect.min + egui::vec2(pixel.x, pixel.y))
    }

    pub fn overlay(&self, camera: &Camera, rect: egui::Rect) -> Overlay {
        let project = |p| self.project(camera, rect, p);
        let samples = self.controls.samples(self.radius);
        let points: Vec<_> = self
            .controls
            .as_slice()
            .iter()
            .copied()
            .map(project)
            .collect();
        let mut inserts: Vec<(Insertion, egui::Pos2)> = Vec::new();
        for insert in midpoints(&self.controls, &samples) {
            let Some(pos) = project(insert.local) else {
                continue;
            };
            // Numbered controls always have priority in a crowded view.
            if points.iter().flatten().all(|p| p.distance(pos) >= 24.0)
                && inserts.iter().all(|(_, p)| p.distance(pos) >= 20.0)
            {
                inserts.push((insert, pos));
            }
        }
        Overlay {
            points,
            path: samples.iter().copied().map(project).collect(),
            inserts,
        }
    }

    pub fn drag(
        &self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: egui::Pos2,
        selected: usize,
    ) -> Option<PointDrag> {
        let Target::Point(index) = self.overlay(camera, rect).hit(pointer, selected)? else {
            return None;
        };
        let local = self.controls.as_slice()[index];
        let scale = self.scale.recip() * camera.world_per_pixel(self.world(local), rect.height());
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insertion {
    index: usize,
    local: Vec3,
}

// The shared sampler retains each distinct interval endpoint, even at its
// sample limit. Walk them in order so repeated controls don't shift indices.
fn midpoints<'a>(
    controls: &'a SplinePoints,
    mut samples: &'a [Vec3],
) -> impl Iterator<Item = Insertion> + 'a {
    let points = controls.as_slice();
    points.windows(2).enumerate().filter_map(move |(i, pair)| {
        if points.len() == MAX_SPLINE_CONTROLS || pair[0] == pair[1] {
            return None;
        }
        let end = samples.iter().position(|&p| p == pair[1])?;
        let span = &samples[..=end];
        samples = &samples[end..];
        // Adaptive samples are denser near bends. Measure distance, not sample count.
        let mut remaining = span.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>() * 0.5;
        for edge in span.windows(2) {
            let length = edge[0].distance(edge[1]);
            if length > 0.0 && remaining <= length {
                let limit = Vec3::splat(MAX_SIZE);
                let local = edge[0]
                    .lerp(edge[1], remaining / length)
                    .clamp(-limit, limit);
                return Some(Insertion {
                    index: i + 1,
                    local,
                });
            }
            remaining -= length;
        }
        None
    })
}

impl Insertion {
    pub fn after(controls: &SplinePoints, radius: f32, selected: usize) -> Option<Self> {
        let points = controls.as_slice();
        if points.len() == MAX_SPLINE_CONTROLS {
            return None;
        }
        let index = selected + 1;
        if index < points.len() {
            return midpoints(controls, &controls.samples(radius))
                .find(|target| target.index == index);
        }
        let last = *points.get(selected)?;
        let previous = points[..selected].iter().rev().find(|&&p| p != last)?;
        let limit = Vec3::splat(MAX_SIZE);
        let local = (last + (last - *previous) * 0.5).clamp(-limit, limit);
        (local != last).then_some(Self { index, local })
    }

    pub fn apply(self, controls: &mut SplinePoints, selected: &mut usize) {
        if controls.insert(self.index, self.local) {
            *selected = self.index;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Point(usize),
    Insert(Insertion),
}

impl Target {
    pub fn activate(self, current: &mut crate::session::Snapshot) {
        match self {
            Self::Point(index) => current.spline_point = index,
            Self::Insert(insert) => {
                if let Some(selection) = current.selected
                    && let Some(Item::Shape(p, ..)) = item(&mut current.project, selection)
                    && let Shape::Spline { controls, .. } = &mut p.shape
                {
                    insert.apply(controls, &mut current.spline_point);
                }
            }
        }
    }
}

pub struct Overlay {
    points: Vec<Option<egui::Pos2>>,
    path: Vec<Option<egui::Pos2>>,
    inserts: Vec<(Insertion, egui::Pos2)>,
}

impl Overlay {
    pub fn hit(&self, pointer: egui::Pos2, selected: usize) -> Option<Target> {
        let point = self
            .points
            .iter()
            .enumerate()
            .filter_map(|(i, point)| point.map(|p| (i, p.distance_sq(pointer))))
            .filter(|&(_, distance)| distance <= 12.0 * 12.0)
            .min_by(|a, b| {
                a.1.total_cmp(&b.1)
                    .then_with(|| (a.0 != selected).cmp(&(b.0 != selected)))
            });
        if let Some((i, _)) = point {
            return Some(Target::Point(i));
        }
        self.inserts
            .iter()
            .find(|(_, pos)| pos.distance(pointer) <= 10.0)
            .map(|&(insert, _)| Target::Insert(insert))
    }

    pub fn paint(&self, painter: &egui::Painter, selected: usize, hover: Option<Target>) {
        let blue = egui::Color32::from_rgb(146, 212, 241);
        let ink = egui::Color32::from_rgb(22, 30, 40);
        for pair in self.path.windows(2) {
            if let [Some(first), Some(second)] = pair {
                painter.line_segment([*first, *second], egui::Stroke::new(1.5, blue));
            }
        }
        for &(insert, pos) in &self.inserts {
            let hot = hover == Some(Target::Insert(insert));
            let color = if hot { egui::Color32::WHITE } else { blue };
            painter.circle(
                pos,
                if hot { 9.0 } else { 8.0 },
                ink,
                egui::Stroke::new(1.5, color),
            );
            for axis in [egui::Vec2::X, egui::Vec2::Y] {
                painter.line_segment(
                    [pos - axis * 4.0, pos + axis * 4.0],
                    egui::Stroke::new(1.5, color),
                );
            }
        }
        // Draw the selected number last so coincident controls remain editable.
        let indices = 0..self.points.len();
        for i in indices.filter(|&i| i != selected).chain([selected]) {
            let Some(&Some(pos)) = self.points.get(i) else {
                continue;
            };
            let fill = if i == selected { crate::ACCENT } else { blue };
            if i == selected || hover == Some(Target::Point(i)) {
                painter.circle_stroke(pos, 11.0, egui::Stroke::new(1.5, egui::Color32::WHITE));
            }
            painter.circle(pos, 9.5, fill, egui::Stroke::new(1.5, ink));
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional(13.0),
                ink,
            );
        }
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

#[cfg(test)]
mod tests;
