mod batch;
mod planes;

use eframe::egui;
use glam::{EulerRot, Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{
    Project, Row,
    sdf::{Group, MAX_POSITION, Primitive, Shape},
};

use crate::editor::{Item, Selection, item};
use crate::precision::Snap;

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
pub(crate) const COLORS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(238, 104, 99),
    egui::Color32::from_rgb(143, 210, 118),
    egui::Color32::from_rgb(104, 175, 242),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy)]
pub enum Handle {
    Axis(AxisHandle),
    Plane(planes::PlaneDrag),
}

#[derive(Clone, Copy)]
pub struct AxisHandle {
    mode: Mode,
    axis: usize,
    direction: egui::Vec2,
    units: f32,
}

pub struct Gizmo {
    origin: egui::Pos2,
    handles: Vec<Grip>,
    frame: planes::Frame,
    pads: Vec<planes::Pad>,
}

struct Grip {
    handle: AxisHandle,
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
        if !selection.has_geometry(project) {
            return None;
        }
        let parent = selection.transform(project);
        let (shape, center, rotation) = match selection.get(project)? {
            Row::Shape { primitive: p, .. } => (
                Some(p.shape),
                parent.point(p.center),
                parent.rotation * p.shape.rotation(),
            ),
            Row::Group { group: g, .. } => {
                (None, parent.point(g.center), parent.rotation * g.rotation())
            }
        };
        let can_rotate = !matches!(shape, Some(Shape::Sphere { .. }));
        Self::at(
            center,
            rotation,
            can_rotate,
            parent.scale,
            camera,
            rect,
            local,
        )
    }

    fn at(
        center: Vec3,
        rotation: Quat,
        can_rotate: bool,
        parent_scale: f32,
        camera: &Camera,
        rect: egui::Rect,
        local: bool,
    ) -> Option<Self> {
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
                    let handle = AxisHandle {
                        mode: Mode::Move,
                        axis,
                        direction: screen.normalized(),
                        units: scale * 60.0 / screen.length() / parent_scale,
                    };
                    handles.push(Grip {
                        handle,
                        path: vec![tip],
                    });
                }
                if end.distance(origin) > 13.0 {
                    let handle = AxisHandle {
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
                    let handle = AxisHandle {
                        mode: Mode::Rotate,
                        axis,
                        direction: egui::Vec2::ZERO,
                        units: 1.0 / 44.0,
                    };
                    handles.push(Grip { handle, path });
                }
            }
        }
        let frame = planes::Frame {
            camera: *camera,
            rect,
            center,
            rotation: frame,
        };
        Some(Self {
            origin,
            handles,
            frame,
            pads: frame.pads(scale),
        })
    }

    pub fn for_pivot(mut self) -> Self {
        self.handles.retain(|grip| grip.handle.mode == Mode::Move);
        self
    }

    pub fn mark_pivot(&self, painter: &egui::Painter) {
        painter.circle(self.origin, 6., egui::Color32::BLACK, (2., crate::ACCENT));
        painter.circle_filled(self.origin, 2., egui::Color32::WHITE);
    }

    pub fn hit(&self, point: egui::Pos2) -> Option<Handle> {
        const HIT_RADIUS: f32 = 9.0;
        const SHAFT_RADIUS: f32 = 4.0;
        let mut nearest = HIT_RADIUS;
        let mut result = None;
        for grip in &self.handles {
            let mut handle = grip.handle;
            if grip.path.len() == 1 {
                let tip = grip.path[0];
                let mut distance = point.distance(tip);
                if matches!(handle.mode, Mode::Move) {
                    let offset = point - self.origin;
                    let along = offset.dot(handle.direction);
                    if (HIT_RADIUS..self.origin.distance(tip)).contains(&along) {
                        // Give the shaft a narrower hit area and favor arcs and
                        // squares that project across it.
                        let across = offset.dot(handle.direction.rot90()).abs();
                        distance = distance.min(across + (HIT_RADIUS - SHAFT_RADIUS));
                    }
                }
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
        // Keep the actual strokes and tips usable. A pad takes priority
        // over the larger invisible hit margins around those controls.
        if nearest > 2.5
            && let Some(pad) = self.pads.iter().find(|pad| pad.contains(point))
            && let Some(drag) = self.frame.start(pad.normal, point)
        {
            return Some(Handle::Plane(drag));
        }
        result.map(Handle::Axis)
    }

    pub fn paint(&self, painter: &egui::Painter, active: Option<usize>) {
        for pad in &self.pads {
            pad.paint(painter, active == Some(pad.normal));
        }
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
    pub fn moves(self) -> bool {
        matches!(
            self,
            Self::Plane(_)
                | Self::Axis(AxisHandle {
                    mode: Mode::Move,
                    ..
                })
        )
    }

    pub fn plane(self) -> Option<usize> {
        match self {
            Self::Plane(drag) => Some(drag.normal),
            Self::Axis(_) => None,
        }
    }

    pub fn hint(self) -> Option<&'static str> {
        self.plane().map(|index| planes::NAMES[index])
    }

    pub fn move_pivot(
        self,
        project: &mut Project,
        id: Selection,
        drag: egui::Vec2,
        local: bool,
        snap: Option<Snap>,
    ) -> bool {
        let Some(Row::Group { group, .. }) = id.get(project) else {
            return false;
        };
        let parent = id.transform(project);
        let start = parent.point(group.center);
        // The existing handles report world directions in parent units.
        let delta = match self {
            Self::Plane(plane) => {
                let Some(delta) = plane.movement(drag, snap, parent.scale) else {
                    return false;
                };
                delta
            }
            Self::Axis(axis) if axis.mode == Mode::Move => {
                let mut unit = AXES[axis.axis];
                if local {
                    unit = parent.child(*group).rotation * unit;
                }
                unit * axis.amount(drag, snap, start, parent.scale)
            }
            _ => return false,
        };
        id.set_group_pivot(project, start + delta * parent.scale)
    }

    pub fn transform(
        self,
        project: &mut Project,
        selection: Selection,
        drag: egui::Vec2,
        local: bool,
        snap: Option<Snap>,
    ) -> bool {
        match self {
            Self::Plane(plane) => plane.transform(project, selection, drag, snap),
            Self::Axis(axis) => {
                axis.transform(project, selection, drag, local, snap);
                true
            }
        }
    }
}

impl AxisHandle {
    fn amount(self, drag: egui::Vec2, snap: Option<Snap>, pivot: Vec3, scale: f32) -> f32 {
        let value = drag.dot(self.direction) * self.units;
        let Some(snap) = snap else { return value };
        let step = match self.mode {
            Mode::Move => return snap.movement(value, pivot[self.axis], scale),
            Mode::Rotate => snap.degrees.to_radians(),
            Mode::Scale => snap.percent / 100.,
        };
        (value / step).round() * step
    }

    fn transform(
        self,
        project: &mut Project,
        selection: Selection,
        drag: egui::Vec2,
        local: bool,
        snap: Option<Snap>,
    ) {
        let parent = selection.transform(project);
        let unit = AXES[self.axis];
        let world_axis = parent.rotation.conjugate() * unit;
        let Some(target) = item(project, selection) else {
            return;
        };
        let center = match &target {
            Item::Shape(p, ..) => p.center,
            Item::Group(g, ..) => g.center,
        };
        let amount = self.amount(drag, snap, parent.point(center), parent.scale);
        match target {
            Item::Shape(p, ..) => match self.mode {
                Mode::Move => {
                    let axis = if local {
                        p.shape.rotation() * unit
                    } else {
                        world_axis
                    };
                    p.center = (p.center + axis * amount)
                        .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION));
                }
                Mode::Rotate => {
                    if let Some(degrees) = p.shape.degrees_mut() {
                        rotate(
                            degrees,
                            if local { unit } else { world_axis },
                            amount,
                            local,
                        );
                    }
                }
                Mode::Scale => {
                    let range = Primitive::LOCAL_SCALE_RANGE;
                    p.local_scale[self.axis] = (p.local_scale[self.axis] * (1.0 + amount))
                        .clamp(*range.start(), *range.end());
                }
            },
            Item::Group(g, ..) => match self.mode {
                Mode::Move => {
                    let axis = if local {
                        g.rotation() * unit
                    } else {
                        world_axis
                    };
                    g.center = (g.center + axis * amount)
                        .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION));
                }
                Mode::Rotate => rotate(
                    &mut g.degrees,
                    if local { unit } else { world_axis },
                    amount,
                    local,
                ),
                Mode::Scale => {
                    g.scale = (g.scale * (1.0 + amount))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use oxyshape_core::sdf::Operation;

    fn gizmo(project: &Project, selection: Selection, camera: &Camera) -> Gizmo {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0));
        Gizmo::new(project, selection, camera, rect, false).unwrap()
    }

    #[test]
    fn pivot_mode_snaps_only_the_origin_and_undo_restores_it() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        let id = Selection::root(0);
        let Row::Group { group, .. } = &mut p.rows[0] else {
            unreachable!()
        };
        group.degrees = Vec3::new(15., 25., 30.);
        group.center = Vec3::new(0.11, 0.17, -0.22);
        group.scale = 1.5;
        let pivot = gizmo(&p, id, &Camera::default()).for_pivot();
        assert!(!pivot.handles.is_empty());
        assert!(pivot.handles.iter().all(|g| g.handle.mode == Mode::Move));
        let start = id.child(0).transform(&p);
        let mut doc = Session::new(p, None, "Pivot".into(), false);
        let before = doc.current.clone();
        let arrow = Handle::Axis(AxisHandle {
            mode: Mode::Move,
            axis: 0,
            direction: egui::Vec2::X,
            units: 1.,
        });
        let snap = Snap {
            distance: 0.25,
            grid: true,
            ..Snap::default()
        };
        assert!(arrow.move_pivot(
            &mut doc.current.project,
            id,
            egui::vec2(0.18, 0.),
            false,
            Some(snap)
        ));
        let placed = id.child(0).transform(&doc.current.project);
        assert_eq!(placed.center, Vec3::new(0.25, 0.17, -0.22));
        assert!(
            placed
                .point(Vec3::X)
                .abs_diff_eq(start.point(Vec3::X), 1e-5)
        );
        doc.record(before.clone());
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.current.project, before.project);
        assert!(doc.redo());
        assert_eq!(
            id.child(0).transform(&doc.current.project).center,
            placed.center
        );
    }

    #[test]
    fn custom_increments_apply_to_signed_drag_amounts() {
        let snap = Some(Snap {
            degrees: 30.,
            percent: 25.,
            distance: 0.4,
            ..Snap::default()
        });
        let amount = |mode, drag| {
            AxisHandle {
                mode,
                axis: 0,
                direction: egui::Vec2::X,
                units: 1.,
            }
            .amount(egui::vec2(drag, 0.), snap, Vec3::splat(0.12), 1.8)
        };
        assert_eq!(amount(Mode::Move, -0.24), -0.4);
        assert_eq!(amount(Mode::Scale, 0.32), 0.25);
        assert!((amount(Mode::Rotate, -0.6).to_degrees() + 30.).abs() < 1e-5);
    }

    #[test]
    fn snap_off_grid_member_to_world_axis_under_rotated_scaled_group() {
        let mut doc = Session::new(Project::default(), None, "Grid".into(), false);
        let p = &mut doc.current.project;
        assert!(p.group_with_next(0));
        let Row::Group { group, .. } = &mut p.rows[0] else {
            unreachable!()
        };
        group.degrees = Vec3::new(13., 27., 16.);
        group.center = Vec3::new(-0.12, 0.17, -0.22);
        group.scale = 1.8;
        let id = Selection::root(0).child(1);
        let center = |p: &Project| {
            id.transform(p)
                .point(id.get(p).unwrap().primitive().unwrap().center)
        };
        let start = center(p);
        let before = doc.current.clone();
        let snap = Snap {
            grid: true,
            distance: 0.25,
            ..Snap::default()
        };
        AxisHandle {
            mode: Mode::Move,
            axis: 0,
            direction: egui::Vec2::X,
            units: 1.,
        }
        .transform(
            &mut doc.current.project,
            id,
            egui::vec2(0.18, 0.),
            false,
            Some(snap),
        );
        let mut expected = start;
        expected.x = ((start.x + 0.18 * 1.8) / 0.25).round() * 0.25;
        assert!(center(&doc.current.project).abs_diff_eq(expected, 1e-5));
        doc.record(before.clone());
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.current.project, before.project);
        assert!(doc.redo());
        assert!(center(&doc.current.project).abs_diff_eq(expected, 1e-5));
    }

    #[test]
    fn subgroup_world_axes_account_for_both_ancestors() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../oxyshape-core/tests/data/nested-groups-v29.oxb");
        let mut p = oxyshape_core::open_brush_recipes(&path)
            .unwrap()
            .remove(0)
            .project;
        let root = Selection::root(0);
        let id = root.child(0).child(1);
        let Row::Group { group, .. } = root.get_mut(&mut p).unwrap() else {
            unreachable!()
        };
        group.scale = 2.;
        group.degrees.y = 25.;
        let original = id.child(0).transform(&p);
        let drag = |p: &mut Project, mode, amount| {
            let parent = id.transform(p);
            let units = if mode == Mode::Move {
                1. / parent.scale
            } else {
                1.
            };
            AxisHandle {
                mode,
                axis: 0,
                direction: egui::Vec2::X,
                units,
            }
            .transform(p, id, egui::vec2(amount, 0.), false, None);
        };
        drag(&mut p, Mode::Move, 0.35);
        drag(&mut p, Mode::Rotate, 0.2);
        drag(&mut p, Mode::Scale, 0.25);
        let moved = id.child(0).transform(&p);
        assert!(
            moved
                .center
                .abs_diff_eq(original.center + Vec3::X * 0.35, 1e-5)
        );
        assert!((moved.scale - original.scale * 1.25).abs() < 1e-5);
        assert!(
            moved
                .rotation
                .dot(Quat::from_rotation_x(0.2) * original.rotation)
                .abs()
                > 0.99999
        );
        assert!(p.valid());
    }

    #[test]
    fn arrow_shafts_are_draggable_without_stealing_other_handles() {
        let camera = Camera {
            yaw: 0.58,
            pitch: 0.45,
            ..Camera::default()
        };
        let gizmo = gizmo(&Project::default(), Selection::new(0, None), &camera);
        assert!(gizmo.hit(gizmo.origin).is_none());
        assert!(gizmo.hit(gizmo.origin - egui::vec2(45.0, 0.0)).is_none());
        for grip in &gizmo.handles {
            let point = grip.path[grip.path.len() / 2];
            let Some(Handle::Axis(hit)) = gizmo.hit(point) else {
                panic!("expected axis grip")
            };
            assert_eq!(hit.axis, grip.handle.axis);
            assert_eq!(hit.mode, grip.handle.mode);
            if matches!(hit.mode, Mode::Move) {
                let shaft = gizmo.origin.lerp(point, 0.5);
                let Some(Handle::Axis(hit)) = gizmo.hit(shaft) else {
                    panic!("expected arrow shaft")
                };
                assert_eq!(hit.mode, Mode::Move);
                assert_eq!(hit.axis, grip.handle.axis);
            }
        }
    }

    #[test]
    fn inserting_shell_keeps_the_cutter_and_has_no_transform_handles() {
        let mut session = Session::new(Project::default(), None, "Shell".into(), false);
        let before = session.current.clone();
        let (row, child) = session
            .current
            .project
            .insert_shell_after(0, None, 0.1)
            .unwrap();
        let selected = Selection::new(row, child);
        session.current.selected = Some(selected).into();
        session.record(before.clone());
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        assert!(
            Gizmo::new(
                &session.current.project,
                selected,
                &Camera::default(),
                rect,
                false
            )
            .is_none()
        );
        assert_eq!(session.current.project.rows[2], before.project.rows[1]);
        assert!(!session.current.project.group_with_next(row));
        assert!(session.undo());
        assert_eq!(session.current.project, before.project);
        assert!(session.redo());
        assert_eq!(session.current.selected.single(), Some(selected));
        assert_eq!(
            session.current.project.recipe().primitives[row].operation,
            Operation::Shell { thickness: 0.1 }
        );
    }

    #[test]
    fn scaling_a_rotated_group_member_changes_one_local_factor() {
        let mut project = Project::default();
        assert!(project.group_with_next(0));
        let Row::Group { group, members, .. } = &mut project.rows[0] else {
            unreachable!()
        };
        group.degrees = Vec3::Y * 27.0;
        group.scale = 1.4;
        let p = members[1].primitive_mut().unwrap();
        *p.shape.degrees_mut().unwrap() = Vec3::Z * 15.0;
        p.local_scale = Vec3::new(1.5, 0.8, 0.6);
        let selection = Selection::new(0, Some(1));
        let mut expected = project.clone();
        let Row::Group { members, .. } = &mut expected.rows[0] else {
            unreachable!()
        };
        members[1].primitive_mut().unwrap().local_scale.z *= 1.5;
        let gizmo = gizmo(&project, selection, &Camera::default());
        let handle = gizmo
            .handles
            .iter()
            .map(|grip| grip.handle)
            .find(|h| h.axis == 2 && h.mode == Mode::Scale)
            .unwrap();
        handle.transform(
            &mut project,
            selection,
            handle.direction * 44.0,
            false,
            Some(Snap::default()),
        );
        assert_eq!(project, expected);
        for (distance, limit) in [(-200.0, 0.05), (4000.0, 20.0)] {
            let mut trial = project.clone();
            handle.transform(
                &mut trial,
                selection,
                handle.direction * distance,
                true,
                None,
            );
            assert_eq!(trial.recipe().primitives[1].local_scale.z, limit);
        }
    }

    #[test]
    fn snapped_drags_are_reversible_on_a_shape_and_a_subtractive_group() {
        let mut project = Project::default();
        project
            .add(
                Primitive::new(
                    Shape::Sphere { radius: 0.25 },
                    Vec3::new(-0.4, 0.6, 0.0),
                    Operation::Add,
                ),
                None,
            )
            .unwrap();
        assert!(project.group_with_next(1));
        let mut session = Session::new(project, None, "Test".into(), false);
        let camera = Camera {
            orthographic: true,
            ..Camera::default()
        };
        for row in [0, 1] {
            let selected = Selection::new(row, None);
            session.current.selected = Some(selected).into();
            let start = session.current.project.clone();
            // Front view: X arrow, X scale square, then the Z arc near 45°.
            for (offset, delta) in [
                (
                    egui::vec2(60.0, 0.0),
                    egui::vec2(0.1 / camera.world_per_pixel(Vec3::ZERO, 600.0), 0.0),
                ),
                (egui::vec2(88.0, 0.0), egui::vec2(18.0, 0.0)),
                (egui::vec2(31.0, -31.0), egui::vec2(-8.0, -8.0)),
            ] {
                let before = session.current.clone();
                let gizmo = gizmo(&before.project, selected, &camera);
                let handle = gizmo.hit(gizmo.origin + offset).unwrap();
                handle.transform(
                    &mut session.current.project,
                    selected,
                    delta,
                    false,
                    Some(Snap::default()),
                );
                assert_ne!(session.current.project, before.project);
                session.record(before.clone());
                assert!(session.undo());
                assert_eq!(session.current.project, before.project);
                assert!(session.redo());
            }
            let end = &session.current.project;
            assert!(end.valid());
            assert_eq!(start.rows[1 - row], end.rows[1 - row]);
            let (center, rotation) = match &end.rows[row] {
                Row::Shape { primitive, .. } => {
                    let Shape::RoundedBox { size, .. } = primitive.shape else {
                        unreachable!()
                    };
                    assert_eq!(size, Vec3::new(1.9, 1.35, 1.65));
                    assert_eq!(primitive.local_scale, Vec3::new(1.2, 1.0, 1.0));
                    assert!(
                        (primitive.local_half_size() * 2.0)
                            .abs_diff_eq(Vec3::new(2.28, 1.35, 1.65), 1e-5)
                    );
                    (primitive.center, primitive.shape.rotation())
                }
                Row::Group { group, members, .. } => {
                    let Row::Group {
                        members: original, ..
                    } = &start.rows[row]
                    else {
                        unreachable!()
                    };
                    assert_eq!(members, original);
                    assert_eq!(group.operation, Operation::Subtract);
                    assert_eq!(group.scale, 1.2);
                    (group.center - group.pivot, group.rotation())
                }
            };
            assert!(center.abs_diff_eq(Vec3::X * 0.1, 1e-5));
            assert!(rotation.abs_diff_eq(Quat::from_rotation_z(15_f32.to_radians()), 1e-5));
        }
    }
}
