//! Screen-space construction guides for picking and cutters, independent of the ray-march target.
use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};
use glam::{Mat3, Mat4, Quat, Vec3};
use oxy_render::Camera;
use oxyshape_core::{
    Aabb, Row, operand_symmetry,
    sdf::{EdgeProfile, OperandSymmetry, Operation, Primitive, Shape},
};

use crate::{editor::Selection, session::Snapshot, symmetry::copies};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outlines {
    Selected,
    All,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Convex,
    Rim,
    Sweep,
}

struct Guide {
    primitive: Primitive,
    rotation: Quat,
    placement: Mat3,
    selected: bool,
}

fn cuts(op: Operation) -> bool {
    matches!(
        op,
        Operation::Subtract | Operation::Push { .. } | Operation::Engrave { .. }
    )
}

#[derive(Clone, Copy)]
enum Scope {
    Cutters(Outlines),
    Operand(Selection),
}

impl Scope {
    fn visit(self, doc: &Snapshot, mut draw: impl FnMut(Selection, Guide)) {
        let focus = match self {
            Self::Cutters(Outlines::Off) => return,
            Self::Cutters(Outlines::Selected) => {
                let Some(selected) = doc.selected else { return };
                Some(selected)
            }
            Self::Cutters(Outlines::All) => None,
            Self::Operand(target) => Some(target),
        };
        let cutters_only = matches!(self, Self::Cutters(_));
        for (row, operand) in doc
            .project
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| focus.is_none_or(|id| id.0 == *i))
            .flat_map(|(i, row)| row.instances().map(move |instance| (i, instance)))
        {
            let header = doc.selected == Some(Selection(row, None));
            match operand.as_ref() {
                Row::Shape {
                    primitive,
                    mirror,
                    style,
                    ..
                } => {
                    if primitive.enabled
                        && !style.paint_only
                        && !matches!(primitive.operation, Operation::Shell { .. })
                        && (!cutters_only || cuts(primitive.operation))
                    {
                        for placement in copies(
                            operand_symmetry(primitive.symmetry, *mirror),
                            OperandSymmetry::None,
                        ) {
                            draw(
                                Selection(row, None),
                                Guide {
                                    primitive: *primitive,
                                    rotation: primitive.shape.rotation(),
                                    placement,
                                    selected: header,
                                },
                            );
                        }
                    }
                }
                Row::Group {
                    group,
                    members,
                    mirror,
                    style,
                    ..
                } => {
                    if !group.enabled
                        || style.paint_only
                        || matches!(group.operation, Operation::Shell { .. })
                    {
                        continue;
                    }
                    for (child, member) in members
                        .iter()
                        .enumerate()
                        .flat_map(|(i, m)| m.instances(group).map(move |instance| (i, instance)))
                    {
                        let selected = header || doc.selected == Some(Selection(row, Some(child)));
                        let p = member.primitive;
                        if focus.and_then(|id| id.1).is_some_and(|i| i != child)
                            || !p.enabled
                            || member.style.paint_only
                            || matches!(p.operation, Operation::Shell { .. })
                            || (cutters_only && !cuts(group.operation) && !cuts(p.operation))
                        {
                            continue;
                        }
                        let (primitive, rotation) = group.transform_shape(p);
                        for placement in copies(
                            operand_symmetry(p.symmetry, member.mirror),
                            operand_symmetry(group.symmetry, *mirror),
                        ) {
                            draw(
                                Selection(row, Some(child)),
                                Guide {
                                    primitive,
                                    rotation,
                                    placement,
                                    selected,
                                },
                            );
                        }
                    }
                }
            }
        }
    }
}

impl Outlines {
    pub fn paint(
        self,
        painter: &Painter,
        rect: Rect,
        camera: &Camera,
        doc: &Snapshot,
        pointer: Option<Pos2>,
    ) -> Option<Selection> {
        let mut hit = None;
        let mut best = 4.0;
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return None;
        }
        let painter = painter.with_clip_rect(rect);
        let matrix = camera.view_projection(rect.aspect_ratio());
        Scope::Cutters(self).visit(doc, |id, cutter| {
            let color = if cutter.selected {
                Color32::from_rgb(255, 200, 129)
            } else {
                Color32::from_rgba_unmultiplied(146, 220, 248, 185)
            };
            let width = if cutter.selected { 1.8 } else { 1.2 };
            cutter.paths(camera, |points, path| {
                let Some(points) = project(points, path, matrix, rect) else {
                    return;
                };
                if points.len() < 3 {
                    return;
                }
                if let Some(pointer) = pointer {
                    let mut previous = points[points.len() - 1];
                    for &point in &points {
                        let edge = point - previous;
                        let t = (pointer - previous).dot(edge) / edge.length_sq().max(f32::EPSILON);
                        let distance = pointer.distance(previous + edge * t.clamp(0., 1.));
                        if distance < best {
                            best = distance;
                            hit = Some(id);
                        }
                        previous = point;
                    }
                }
                let line = |path, width, color| {
                    eframe::egui::Shape::closed_line(path, Stroke::new(width, color))
                };
                if path == Path::Rim {
                    painter.add(line(points, 1.0, color.gamma_multiply(0.7)));
                } else {
                    painter.add(line(
                        points.clone(),
                        width + 2.0,
                        Color32::from_black_alpha(160),
                    ));
                    painter.add(line(points, width, color));
                }
            });
        });
        hit
    }
}

pub fn highlight(
    painter: &Painter,
    rect: Rect,
    camera: &Camera,
    doc: &Snapshot,
    target: Selection,
) {
    let painter = painter.with_clip_rect(rect);
    let matrix = camera.view_projection(rect.aspect_ratio());
    Scope::Operand(target).visit(doc, |_, guide| {
        guide.paths(camera, |points, path| {
            if path != Path::Rim
                && let Some(line) = project(points, path, matrix, rect)
                && line.len() >= 3
            {
                let closed_line = eframe::egui::Shape::closed_line;
                painter.add(closed_line(
                    line.clone(),
                    Stroke::new(4., Color32::from_black_alpha(140)),
                ));
                painter.add(closed_line(line, Stroke::new(2., crate::ACCENT)));
            }
        });
    });
}

pub fn selection_bounds(doc: &Snapshot) -> Option<Aabb> {
    let mut bounds = Aabb::EMPTY;
    Scope::Operand(doc.selected?).visit(doc, |_, g| {
        let half = g.primitive.local_half_size();
        let axes = g.placement * Mat3::from_quat(g.rotation);
        let extent =
            axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
        let center = g.placement * g.primitive.center;
        bounds.grow(center - extent);
        bounds.grow(center + extent);
    });
    (!bounds.is_empty()).then_some(bounds)
}

// Project all samples through one camera matrix. A path crossing the eye plane
// has no closed screen-space loop, so don't connect unrelated visible pieces.
fn project(points: Vec<Vec3>, path: Path, matrix: Mat4, rect: Rect) -> Option<Vec<Pos2>> {
    let mut projected = Vec::with_capacity(points.len());
    for p in points {
        let clip = matrix * p.extend(1.0);
        if clip.w <= 0.0 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        let point = pos2(
            rect.center().x + ndc.x * rect.width() * 0.5,
            rect.center().y - ndc.y * rect.height() * 0.5,
        );
        if !point.is_finite() {
            return None;
        }
        projected.push(point);
    }
    Some(if path == Path::Convex {
        hull(projected)
    } else {
        projected
    })
}

// The projected silhouette of a convex solid is the convex hull of its projected
// surface. The two chains discard interior points and collinear samples.
fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let mut result: Vec<Pos2> = Vec::new();
    for _ in 0..2 {
        let start = result.len();
        for &point in &points {
            while result.len() >= start + 2 {
                let b = result[result.len() - 1];
                let a = result[result.len() - 2];
                if (b - a).rot90().dot(point - a) > 0.0 {
                    break;
                }
                result.pop();
            }
            result.push(point);
        }
        result.pop();
        points.reverse();
    }
    result
}

const STEPS: usize = 64;

fn ring(center: Vec3, x: Vec3, y: Vec3) -> impl Iterator<Item = Vec3> {
    static CIRCLE: std::sync::LazyLock<[(f32, f32); STEPS]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| (TAU * i as f32 / STEPS as f32).sin_cos())
    });
    CIRCLE
        .iter()
        .map(move |&(sin, cos)| center + x * cos + y * sin)
}

// The perspective silhouette is tangent to the sphere, slightly nearer the eye
// than the great circle through its center.
fn horizon(view: Vec3, orthographic: bool, center: Vec3, radius: f32) -> (Vec3, Vec3, f32) {
    if orthographic {
        return (center, view.normalize(), radius);
    }
    let delta = view - center;
    let axis = delta.normalize_or_zero();
    let inset = radius * (radius / delta.length()).min(1.0);
    (
        center + axis * inset,
        axis,
        (radius * radius - inset * inset).max(0.0).sqrt(),
    )
}

impl Guide {
    fn world(&self, point: Vec3) -> Vec3 {
        self.placement
            * (self.primitive.center + self.rotation * (point * self.primitive.local_scale))
    }

    fn paths(&self, camera: &Camera, mut emit: impl FnMut(Vec<Vec3>, Path)) {
        // Inverse-transform the eye (or orthographic view direction) so
        // tangent circles are computed before scaling into ellipses.
        let view = if camera.orthographic {
            self.placement.transpose() * -camera.forward()
        } else {
            self.placement.transpose() * camera.eye() - self.primitive.center
        };
        let view = self.rotation.conjugate() * view / self.primitive.local_scale;
        let mut points = Vec::new();
        let ball = |points: &mut Vec<Vec3>, center, radius| {
            let (center, axis, radius) = horizon(view, camera.orthographic, center, radius);
            if radius > 0.0 {
                let x = axis.any_orthonormal_vector() * radius;
                points.extend(ring(center, x, axis.cross(x)).map(|p| self.world(p)));
            }
        };
        let shape = self.primitive.shape;
        match shape {
            Shape::Sphere { radius } => ball(&mut points, Vec3::ZERO, radius),
            Shape::Capsule { radius, length, .. } => {
                ball(&mut points, -Vec3::Y * length * 0.5, radius);
                ball(&mut points, Vec3::Y * length * 0.5, radius);
            }
            Shape::Box { size, .. }
            | Shape::RoundedBox { size, .. }
            | Shape::ChamferedBox { size, .. } => {
                for index in 0..8 {
                    let sign = |bit| if index & bit == 0 { -1.0 } else { 1.0 };
                    let corner = Vec3::new(sign(1), sign(2), sign(4));
                    match shape {
                        Shape::RoundedBox { rounding, .. } if rounding > 0.0 => {
                            ball(&mut points, corner * (size * 0.5 - rounding), rounding);
                        }
                        Shape::ChamferedBox { width, .. } => {
                            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                                points
                                    .push(self.world(corner * (size * 0.5 - width + axis * width)));
                            }
                        }
                        _ => points.push(self.world(corner * size * 0.5)),
                    }
                }
            }
            Shape::Cylinder { height, .. }
            | Shape::ProfiledCylinder { height, .. }
            | Shape::TaperedCylinder { height, .. } => {
                let (bottom, top, width, steps) = match shape {
                    Shape::TaperedCylinder {
                        bottom_radius,
                        top_radius,
                        ..
                    } => (bottom_radius, top_radius, 0.0, 0),
                    Shape::ProfiledCylinder {
                        radius,
                        width,
                        profile,
                        ..
                    } => (
                        radius,
                        radius,
                        width,
                        if profile == EdgeProfile::Fillet { 6 } else { 1 },
                    ),
                    _ => (shape.half_size().x, shape.half_size().x, 0.0, 0),
                };
                for (sign, radius) in [(-1.0, bottom), (1.0, top)] {
                    for step in 0..=steps {
                        let angle = FRAC_PI_2 * step as f32 / steps.max(1) as f32;
                        let y = sign * (height * 0.5 - width * (1.0 - angle.cos()));
                        let r = radius - width * (1.0 - angle.sin());
                        let rim: Vec<_> = ring(Vec3::Y * y, Vec3::X * r, Vec3::Z * r)
                            .map(|p| self.world(p))
                            .collect();
                        points.extend_from_slice(&rim);
                        if step == 0 && r > 0.0 {
                            emit(rim, Path::Rim);
                        }
                    }
                }
            }
            Shape::Spline {
                controls, radius, ..
            } => {
                let (centers, radii) = controls.sweep_samples(radius);
                let uniform = controls.radius_at(0, radius).unwrap();
                let mut samples: Vec<(Vec3, f32)> = Vec::with_capacity(centers.len());
                for (i, center) in centers.into_iter().enumerate() {
                    let r = radii.as_ref().map_or(uniform, |rs| rs[i]);
                    // A steep taper or coincident controls can put one
                    // sample entirely inside the neighboring ball.
                    while samples
                        .last()
                        .is_some_and(|&(p, prev)| center.distance(p) + prev <= r)
                    {
                        samples.pop();
                    }
                    if samples
                        .last()
                        .is_none_or(|&(p, prev)| center.distance(p) + r > prev)
                    {
                        samples.push((center, r));
                    }
                }
                if let &[(center, r)] = samples.as_slice() {
                    ball(&mut points, center, r);
                } else {
                    let outline = sweep(view, camera.orthographic, &samples);
                    emit(
                        outline.into_iter().map(|p| self.world(p)).collect(),
                        Path::Sweep,
                    );
                    return;
                }
            }
        }
        emit(points, Path::Convex);
    }
}

// Follow the sampled curve rather than spanning bends with a convex hull.
fn sweep(view: Vec3, orthographic: bool, samples: &[(Vec3, f32)]) -> Vec<Vec3> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for (i, &(p, radius)) in samples.iter().enumerate() {
        let before = samples[i.saturating_sub(1)].0;
        let after = samples[(i + 1).min(samples.len() - 1)].0;
        let (center, axis, r) = horizon(view, orthographic, p, radius);
        let side = axis
            .cross(after - before)
            .try_normalize()
            .unwrap_or_else(|| axis.any_orthonormal_vector())
            * r;
        let forward = side.cross(axis);
        if i == 0 {
            left.extend(ring(center, -side, -forward).take(STEPS / 2));
        }
        left.push(center + side);
        if i + 1 == samples.len() {
            left.extend(ring(center, side, forward).take(STEPS / 2).skip(1));
        }
        right.push(center - side);
    }
    left.extend(right.into_iter().rev());
    left
}

#[cfg(test)]
mod tests;
