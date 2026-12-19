use eframe::egui;
use glam::{EulerRot, Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    Project, Row,
    sdf::{Group, MAX_POSITION, MAX_SIZE, MIN_SIZE, Shape},
};

use crate::editor::{Item, Selection, item};

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
const COLORS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(238, 104, 99),
    egui::Color32::from_rgb(143, 210, 118),
    egui::Color32::from_rgb(104, 175, 242),
];

#[derive(Clone, Copy)]
enum Mode {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy)]
pub struct Handle {
    mode: Mode,
    axis: usize,
    direction: egui::Vec2,
    units: f32,
}

pub struct Gizmo {
    origin: egui::Pos2,
    handles: Vec<Grip>,
}

struct Grip {
    handle: Handle,
    path: Vec<egui::Pos2>,
}

impl Gizmo {
    pub fn new(
        project: &Project,
        selection: Selection,
        camera: &Camera,
        rect: egui::Rect,
        local: bool,
    ) -> Option<Self> {
        let (parent, shape, center, rotation) = match (&project.rows[selection.0], selection.1) {
            (Row::Shape { primitive, .. }, _) => (
                None,
                Some(primitive.shape),
                primitive.center,
                primitive.shape.rotation(),
            ),
            (Row::Group { group, .. }, None) => (None, None, group.center, group.rotation()),
            (Row::Group { group, members, .. }, Some(index)) => {
                let p = members[index].primitive;
                (
                    Some(*group),
                    Some(p.shape),
                    group.to_world(p.center),
                    group.rotation() * p.shape.rotation(),
                )
            }
        };
        let can_rotate = !matches!(shape, Some(Shape::Sphere { .. }));
        let frame = if local { rotation } else { Quat::IDENTITY };
        let project = |p| {
            camera
                .project(p, vec2(rect.width(), rect.height()))
                .map(|p| rect.min + egui::vec2(p.x, p.y))
        };
        let origin = project(center)?;
        let scale = camera.world_per_pixel(center, rect.height());
        let mut handles = Vec::new();
        for (axis, unit) in AXES.into_iter().enumerate() {
            let direction = frame * unit;
            let scale_direction = rotation * unit;
            if let (Some(tip), Some(end)) = (
                project(center + direction * scale * 60.0),
                project(center + scale_direction * scale * 88.0),
            ) {
                let screen = tip - origin;
                if screen.length() > 9.0 {
                    let handle = Handle {
                        mode: Mode::Move,
                        axis,
                        direction: screen.normalized(),
                        units: scale * 60.0 / screen.length() / parent.map_or(1.0, |g| g.scale),
                    };
                    handles.push(Grip {
                        handle,
                        path: vec![tip],
                    });
                }
                if end.distance(origin) > 13.0 {
                    let handle = Handle {
                        mode: Mode::Scale,
                        axis,
                        direction: (end - origin).normalized(),
                        units: 1.0 / 88.0,
                    };
                    handles.push(Grip {
                        handle,
                        path: vec![end],
                    });
                }
            }
            if can_rotate {
                let other = frame * AXES[(axis + 1) % 3];
                let direction2 = direction.cross(other);
                let path: Vec<_> = (0..=12)
                    .filter_map(|index| {
                        let angle = 0.25 + index as f32 * 0.09;
                        let radial = other * angle.cos() + direction2 * angle.sin();
                        project(center + radial * scale * 44.0)
                    })
                    .collect();
                if path.len() >= 2 {
                    let handle = Handle {
                        mode: Mode::Rotate,
                        axis,
                        direction: egui::Vec2::ZERO,
                        units: 1.0 / 44.0,
                    };
                    handles.push(Grip { handle, path });
                }
            }
        }
        Some(Self { origin, handles })
    }

    pub fn hit(&self, point: egui::Pos2) -> Option<Handle> {
        let mut nearest = 9.0;
        let mut result = None;
        for grip in &self.handles {
            let mut handle = grip.handle;
            if grip.path.len() == 1 {
                let distance = point.distance(grip.path[0]);
                if distance < nearest {
                    nearest = distance;
                    result = Some(handle);
                }
            } else {
                for segment in grip.path.windows(2) {
                    let edge = segment[1] - segment[0];
                    if edge.length_sq() < 0.001 {
                        continue;
                    }
                    let p = segment[0]
                        + edge
                            * ((point - segment[0]).dot(edge) / edge.length_sq()).clamp(0.0, 1.0);
                    let distance = point.distance(p);
                    if distance < nearest {
                        nearest = distance;
                        handle.direction = edge.normalized();
                        handle.units = 0.09 / edge.length();
                        result = Some(handle);
                    }
                }
            }
        }
        result
    }

    pub fn paint(&self, painter: &egui::Painter) {
        for grip in &self.handles {
            let color = COLORS[grip.handle.axis];
            let stroke = egui::Stroke::new(2.0, color);
            let tip = grip.path[0];
            match grip.handle.mode {
                Mode::Move => {
                    painter.line_segment([self.origin, tip], stroke);
                    let d = grip.handle.direction;
                    let base = tip - d * 11.0;
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip, base + d.rot90() * 4.5, base - d.rot90() * 4.5],
                        color,
                        egui::Stroke::NONE,
                    ));
                }
                Mode::Rotate => {
                    painter.add(egui::Shape::line(grip.path.clone(), stroke));
                }
                Mode::Scale => {
                    painter.rect_filled(
                        egui::Rect::from_center_size(tip, egui::Vec2::splat(9.0)),
                        1.0,
                        color,
                    );
                }
            }
        }
    }
}

impl Handle {
    pub fn transform(
        self,
        project: &mut Project,
        selection: Selection,
        drag: egui::Vec2,
        local: bool,
        snap: bool,
    ) {
        let parent = match (&project.rows[selection.0], selection.1) {
            (Row::Group { group, .. }, Some(_)) => group.rotation(),
            _ => Quat::IDENTITY,
        };
        let amount = drag.dot(self.direction) * self.units;
        let unit = AXES[self.axis];
        let world_axis = parent.conjugate() * unit;
        let snap_to = |value: f32, step: f32| {
            if snap {
                (value / step).round() * step
            } else {
                value
            }
        };
        let Some(target) = item(project, selection) else {
            return;
        };
        match target {
            Item::Shape(p, ..) => match self.mode {
                Mode::Move => {
                    let axis = if local {
                        p.shape.rotation() * unit
                    } else {
                        world_axis
                    };
                    p.center = (p.center + axis * snap_to(amount, 0.1))
                        .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION));
                }
                Mode::Rotate => {
                    if let Some(degrees) = p.shape.degrees_mut() {
                        rotate(
                            degrees,
                            if local { unit } else { world_axis },
                            snap_to(amount, std::f32::consts::PI / 12.0),
                            local,
                        );
                    }
                }
                Mode::Scale => scale_shape(&mut p.shape, self.axis, 1.0 + snap_to(amount, 0.1)),
            },
            Item::Group(g, ..) => match self.mode {
                Mode::Move => {
                    let axis = if local { g.rotation() * unit } else { unit };
                    g.center = (g.center + axis * snap_to(amount, 0.1))
                        .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION));
                }
                Mode::Rotate => rotate(
                    &mut g.degrees,
                    unit,
                    snap_to(amount, std::f32::consts::PI / 12.0),
                    local,
                ),
                Mode::Scale => {
                    g.scale = (g.scale * (1.0 + snap_to(amount, 0.1)))
                        .clamp(*Group::SCALE_RANGE.start(), *Group::SCALE_RANGE.end())
                }
            },
        }
    }
}

fn rotate(degrees: &mut Vec3, axis: Vec3, radians: f32, local: bool) {
    if radians == 0.0 {
        return;
    }
    let d = *degrees * (std::f32::consts::PI / 180.0);
    let before = Quat::from_euler(EulerRot::ZYX, d.z, d.y, d.x);
    let turn = Quat::from_axis_angle(axis, radians);
    let after = (if local { before * turn } else { turn * before }).normalize();
    let (z, y, x) = after.to_euler(EulerRot::ZYX);
    *degrees = (Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI))
        .clamp(Vec3::splat(-180.0), Vec3::splat(180.0));
}

fn scale_shape(shape: &mut Shape, axis: usize, factor: f32) {
    let resize = |value: &mut f32, min| *value = (*value * factor).clamp(min, MAX_SIZE);
    match shape {
        Shape::Sphere { radius } => resize(radius, MIN_SIZE),
        Shape::Spline {
            controls, radius, ..
        } => controls.resize(radius, factor),
        Shape::Box { size, .. } => resize(&mut size[axis], MIN_SIZE),
        Shape::RoundedBox { size, rounding, .. }
        | Shape::ChamferedBox {
            size,
            width: rounding,
            ..
        } => {
            resize(&mut size[axis], MIN_SIZE);
            *rounding = rounding.min(size.min_element() * 0.5);
        }
        Shape::Cylinder { radius, height, .. } => {
            if axis == 1 {
                resize(height, MIN_SIZE);
            } else {
                resize(radius, MIN_SIZE);
            }
        }
        Shape::ProfiledCylinder {
            radius,
            height,
            width,
            ..
        } => {
            if axis == 1 {
                resize(height, MIN_SIZE);
            } else {
                resize(radius, MIN_SIZE);
            }
            *width = width.min(radius.min(*height * 0.5));
        }
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            ..
        } => {
            if axis == 1 {
                resize(height, MIN_SIZE);
            } else {
                oxyshape_core::sdf::scale_cylinder_radii(bottom_radius, top_radius, factor);
            }
        }
        Shape::Capsule { radius, length, .. } => {
            if axis == 1 {
                resize(length, 0.0);
            } else {
                resize(radius, MIN_SIZE);
            }
        }
    }
}
