//! Plane grips and ray intersections use viewport points, independent of preview resolution.
use eframe::egui::{self, Pos2, Rect};
use glam::{Quat, Vec3, vec2};
use oxy_render::Camera;
use oxyshape_core::{Project, sdf::MAX_POSITION};

use super::{AXES, COLORS, Item, Selection, Snap, item};

pub const NAMES: [&str; 3] = ["Move in YZ", "Move in XZ", "Move in XY"];

pub(super) struct Pad {
    pub normal: usize,
    corners: [Pos2; 4],
}

impl Pad {
    pub fn contains(&self, point: Pos2) -> bool {
        let mut sides = (0..4).map(|i| {
            let a = self.corners[i];
            let b = self.corners[(i + 1) % 4];
            (b - a).rot90().dot(point - a)
        });
        sides.clone().all(|side| side >= 0.0) || sides.all(|side| side <= 0.0)
    }

    pub fn paint(&self, painter: &egui::Painter, active: bool) {
        let color = COLORS[self.normal];
        let fill = color.gamma_multiply(if active { 0.95 } else { 0.62 });
        let edge = if active { egui::Color32::WHITE } else { color };
        painter.add(egui::Shape::closed_line(
            self.corners.to_vec(),
            egui::Stroke::new(3.0, egui::Color32::from_black_alpha(150)),
        ));
        painter.add(egui::Shape::convex_polygon(
            self.corners.to_vec(),
            fill,
            egui::Stroke::new(1.4, edge),
        ));
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub camera: Camera,
    pub rect: Rect,
    pub center: Vec3,
    pub rotation: Quat,
}

impl Frame {
    pub fn pads(self, scale: f32) -> Vec<Pad> {
        let toward_eye = if self.camera.orthographic {
            -self.camera.forward()
        } else {
            (self.camera.eye() - self.center).normalize_or_zero()
        };
        let view = self.rotation.conjugate() * toward_eye;
        // Choose the camera-facing octant so projected pads stay on separate
        // sides of their shared axes, including when orbiting behind a shape.
        let offset =
            |i: usize| self.rotation * AXES[i] * if view[i] < 0.0 { -scale } else { scale };
        (0..3)
            .filter_map(|normal| {
                if view[normal].abs() < 0.20 {
                    return None;
                }
                let a = offset((normal + 1) % 3);
                let b = offset((normal + 2) % 3);
                let project = |u, v| {
                    let p = self.center + a * u + b * v;
                    let xy = self
                        .camera
                        .project(p, vec2(self.rect.width(), self.rect.height()))?;
                    Some(self.rect.min + egui::vec2(xy.x, xy.y))
                };
                let corners = [
                    project(10., 10.)?,
                    project(26., 10.)?,
                    project(26., 26.)?,
                    project(10., 26.)?,
                ];
                Some(Pad { normal, corners })
            })
            .collect()
    }

    pub fn start(self, normal: usize, press: Pos2) -> Option<PlaneDrag> {
        Some(PlaneDrag {
            frame: self,
            normal,
            press,
            anchor: self.intersect(normal, press)?,
        })
    }

    fn intersect(self, normal: usize, pointer: Pos2) -> Option<Vec3> {
        let Frame {
            camera,
            rect,
            center,
            rotation,
        } = self;
        let pixel = pointer - rect.min;
        let (origin, ray) = camera.ray(vec2(pixel.x, pixel.y), vec2(rect.width(), rect.height()));
        let normal = rotation * AXES[normal];
        let dot = ray.dot(normal);
        if dot.abs() < 0.02 {
            return None;
        }
        let depth = (center - origin).dot(normal) / dot;
        (depth >= 0.0 && depth.is_finite()).then_some(origin + ray * depth)
    }
}

#[derive(Clone, Copy)]
pub struct PlaneDrag {
    frame: Frame,
    pub normal: usize,
    press: Pos2,
    anchor: Vec3,
}

impl PlaneDrag {
    pub(super) fn movement(
        self,
        delta: egui::Vec2,
        snap: Option<Snap>,
        scale: f32,
    ) -> Option<Vec3> {
        let hit = self.frame.intersect(self.normal, self.press + delta)?;
        // Snap in the two active axes, in the same units as a single-axis
        // drag. The parent scale converts world distances to member units.
        let basis = self.frame.rotation;
        let mut movement = basis.conjugate() * (hit - self.anchor) / scale;
        movement[self.normal] = 0.0;
        if let Some(snap) = snap {
            for i in 0..3 {
                if i != self.normal {
                    movement[i] = snap.movement(movement[i], self.frame.center[i], scale);
                }
            }
        }
        Some(basis * movement)
    }
    pub fn transform(
        self,
        project: &mut Project,
        selection: Selection,
        delta: egui::Vec2,
        snap: Option<Snap>,
    ) -> bool {
        let parent = selection.transform(project);
        let Some(movement) = self.movement(delta, snap, parent.scale) else {
            return false;
        };
        let movement = parent.rotation.conjugate() * movement;
        let center = match item(project, selection) {
            Some(Item::Shape(p, ..)) => &mut p.center,
            Some(Item::Group(g, ..)) => &mut g.center,
            None => return false,
        };
        let next = *center + movement;
        // Clamping individual components could push a local move off its plane.
        if !next.is_finite() || next.abs().max_element() > MAX_POSITION {
            return false;
        }
        *center = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gizmo::{Gizmo, Handle};
    use crate::session::Session;
    use oxyshape_core::Row;
    use oxyshape_core::sdf::{Operation, Primitive, Shape};

    fn view() -> Camera {
        Camera {
            yaw: 0.58,
            pitch: 0.45,
            ..Camera::default()
        }
    }

    fn make(project: &Project, selection: Selection, camera: &Camera, local: bool) -> Gizmo {
        let rect = Rect::from_min_size(egui::pos2(27., 35.), egui::vec2(800., 600.));
        Gizmo::new(project, selection, camera, rect, local).unwrap()
    }

    fn pick(gizmo: &Gizmo, normal: usize) -> PlaneDrag {
        let pad = gizmo.pads.iter().find(|p| p.normal == normal).unwrap();
        let press = pad.corners[0].lerp(pad.corners[2], 0.5);
        let Some(Handle::Plane(drag)) = gizmo.hit(press) else {
            panic!("missed {}", NAMES[normal])
        };
        assert_eq!(drag.normal, normal);
        drag
    }

    fn pixels(drag: PlaneDrag, offset: Vec3) -> egui::Vec2 {
        let Frame { camera, rect, .. } = drag.frame;
        let end = camera
            .project(drag.anchor + offset, vec2(rect.width(), rect.height()))
            .unwrap();
        rect.min + egui::vec2(end.x, end.y) - drag.press
    }

    #[test]
    fn all_planes_follow_the_pointer_and_keep_the_third_coordinate() {
        let p = Project::default();
        let s = Selection::new(1, None);
        for camera in [
            view(),
            Camera {
                yaw: -0.73,
                pitch: -0.54,
                ..view()
            },
            Camera {
                orthographic: true,
                ..view()
            },
        ] {
            let gizmo = make(&p, s, &camera, false);
            for normal in 0..3 {
                let drag = pick(&gizmo, normal);
                let mut offset = Vec3::new(0.15, -0.21, 0.19);
                offset[normal] = 0.;
                let mut moved = p.clone();
                assert!(drag.transform(&mut moved, s, pixels(drag, offset), None));
                let before = p.recipe().primitives[1];
                let after = moved.recipe().primitives[1];
                assert_eq!(before.center[normal], after.center[normal]);
                assert!(after.center.abs_diff_eq(before.center + offset, 1e-4));
                assert_eq!(after.shape, before.shape);
                assert_eq!(after.operation, Operation::Subtract);
                assert_eq!(moved.rows[0], p.rows[0]);
            }
        }
    }

    #[test]
    fn local_move_snaps_in_the_rotated_groups_axes_and_undo_restores_the_group() {
        let mut p = Project::default();
        p.add(
            Primitive::new(Shape::Sphere { radius: 0.2 }, Vec3::ZERO, Operation::Add),
            None,
        )
        .unwrap();
        assert!(p.group_with_next(1));
        let Row::Group { group, .. } = &mut p.rows[1] else {
            unreachable!()
        };
        group.scale = 1.8;
        group.degrees = Vec3::new(12., -20., 17.);
        let before_group = *group;
        let s = Selection::new(1, None);
        let mut doc = Session::new(p, None, "Plane".into(), false);
        doc.current.selected = Some(s).into();
        let before = doc.current.clone();
        let drag = pick(&make(&before.project, s, &view(), true), 2);
        let delta = pixels(drag, before_group.rotation() * Vec3::new(0.12, -0.17, 0.0));
        assert!(drag.transform(&mut doc.current.project, s, delta, Some(Snap::default())));
        let moved = doc.current.project.clone();
        let Row::Group { group, .. } = moved.rows[1] else {
            unreachable!()
        };
        assert!(group.center.abs_diff_eq(
            before_group.center + before_group.rotation() * Vec3::new(0.1, -0.2, 0.),
            1e-5
        ));
        assert_eq!(group.operation, Operation::Subtract);
        assert_eq!(group.scale, before_group.scale);
        doc.record(before.clone());
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.current.project, before.project);
        assert!(doc.redo());
        assert_eq!(doc.current.project, moved);
    }

    #[test]
    fn member_drag_inverts_parent_rotation_and_scale_in_both_frames() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        let Row::Group { group, members, .. } = &mut p.rows[0] else {
            unreachable!()
        };
        group.scale = 1.7;
        group.degrees = Vec3::new(15., -18., 8.);
        let member = members[1].primitive_mut().unwrap();
        *member.shape.degrees_mut().unwrap() = Vec3::new(5., 10., -11.);
        let start = group.to_world(member.center);
        let local_frame = group.rotation() * member.shape.rotation();
        let s = Selection::new(0, Some(1));
        for local in [true, false] {
            let frame = if local { local_frame } else { Quat::IDENTITY };
            let drag = pick(&make(&p, s, &view(), local), 2);
            let offset = frame * Vec3::new(-0.25, 0.19, 0.);
            let mut moved = p.clone();
            assert!(drag.transform(&mut moved, s, pixels(drag, offset), None));
            let Row::Group { group, members, .. } = &moved.rows[0] else {
                unreachable!()
            };
            assert!(
                group
                    .to_world(members[1].primitive().unwrap().center)
                    .abs_diff_eq(start + offset, 1e-4)
            );
            assert_eq!(
                members[1].primitive().unwrap().operation,
                Operation::Subtract
            );
        }
    }

    #[test]
    fn edge_on_planes_are_omitted_and_invalid_drags_leave_the_project_intact() {
        let mut p = Project::default();
        let s = Selection::new(0, None);
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..view()
        };
        let g = make(&p, s, &camera, false);
        assert_eq!(g.pads.len(), 1);
        let drag = pick(&g, 2);
        assert!(!drag.transform(&mut p, s, egui::Vec2::splat(f32::NAN), None));
        let drag = pick(&make(&p, s, &view(), false), 1);
        assert!(!drag.transform(&mut p, s, egui::vec2(0., -10000.), None));
        assert_eq!(p, Project::default());
    }

    #[test]
    fn local_pivot_pad_tracks_world_distance_under_a_scaled_parent() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        p.rows.push(p.rows[0].clone());
        assert!(p.group_with_next(0));
        let root = Selection::root(0);
        let id = root.child(0);
        for (path, angle, scale) in [(root, 12., 1.7), (id, -18., 0.6)] {
            let Row::Group { group, .. } = path.get_mut(&mut p).unwrap() else {
                unreachable!()
            };
            group.degrees.y = angle;
            group.scale = scale;
        }
        let start = id.child(0).transform(&p);
        let drag = pick(&make(&p, id, &view(), true).for_pivot(), 2);
        let offset = start.rotation * Vec3::new(-0.24, 0.42, 0.);
        let delta = pixels(drag, offset);
        assert!(Handle::Plane(drag).move_pivot(&mut p, id, delta, true, None));
        let placed = id.child(0).transform(&p);
        assert!(placed.center.abs_diff_eq(start.center + offset, 1e-5));
        assert!(
            placed
                .point(Vec3::Y)
                .abs_diff_eq(start.point(Vec3::Y), 1e-5)
        );
    }

    #[test]
    fn grid_steps_keep_the_local_plane_and_ignore_parent_scale() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        let Row::Group { group, .. } = &mut p.rows[0] else {
            unreachable!()
        };
        group.degrees.y = 18.;
        group.scale = 2.5;
        group.center = Vec3::new(0.07, -0.13, 0.18);
        let s = Selection::root(0).child(1);
        let center = |p: &Project| {
            s.transform(p)
                .point(s.get(p).unwrap().primitive().unwrap().center)
        };
        let drag = pick(&make(&p, s, &view(), true), 2);
        let frame = drag.frame.rotation;
        let delta = pixels(drag, frame * Vec3::new(-0.24, 0.42, 0.));
        let snap = Snap {
            grid: true,
            local: true,
            distance: 0.25,
            ..Snap::default()
        };
        let before = center(&p);
        assert!(drag.transform(&mut p, s, delta, Some(snap)));
        assert!((center(&p) - before).abs_diff_eq(frame * Vec3::new(-0.25, 0.5, 0.), 1e-5));
    }

    #[test]
    fn shared_grid_snaps_the_midpoint_and_preserves_spacing_and_depth() {
        use crate::selection::SelectionSet;
        let mut p = Project::default();
        p.rows[0].primitive_mut().unwrap().center = Vec3::new(-0.32, 0.12, 0.73);
        p.rows[1].primitive_mut().unwrap().center = Vec3::new(0.48, 0.04, -0.51);
        let mut set = SelectionSet::from(Some(Selection::root(0)));
        set.pick(Some(Selection::root(1)), true);
        let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.));
        let gizmo = Gizmo::many(&p, &set, &view(), rect, false).unwrap();
        let drag = pick(&gizmo, 2);
        let delta = pixels(drag, Vec3::new(0.22, -0.31, 0.));
        let original = p.clone();
        let snap = Snap {
            grid: true,
            distance: 0.25,
            ..Snap::default()
        };
        assert!(Handle::Plane(drag).transform_many(&mut p, &set, delta, false, Some(snap)));
        for id in set.iter() {
            let center = |p: &Project| id.get(p).unwrap().primitive().unwrap().center;
            assert!((center(&p) - center(&original)).abs_diff_eq(Vec3::new(0.17, -0.33, 0.), 1e-5));
        }
    }

    #[test]
    fn shared_plane_preserves_world_depth_and_snaps_both_rows() {
        use crate::selection::SelectionSet;
        let mut p = Project::default();
        let mut set = SelectionSet::from(Some(Selection::root(0)));
        set.pick(Some(Selection::root(1)), true);
        let rect = Rect::from_min_size(egui::pos2(27., 35.), egui::vec2(800., 600.));
        let gizmo = Gizmo::many(&p, &set, &view(), rect, false).unwrap();
        let drag = pick(&gizmo, 2);
        let delta = pixels(drag, Vec3::new(0.199, -0.31, 0.));
        let original = p.clone();
        assert!(Handle::Plane(drag).transform_many(
            &mut p,
            &set,
            delta,
            false,
            Some(Snap::default())
        ));
        for id in set.iter() {
            let center = |p: &Project| id.get(p).unwrap().primitive().unwrap().center;
            assert!((center(&p) - center(&original)).abs_diff_eq(Vec3::new(0.2, -0.3, 0.), 1e-5));
        }
    }
}
