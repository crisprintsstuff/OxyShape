//! Shared gizmo for disjoint rows. Work in world space so two members
//! under different group transforms still move by the same distance.
use super::*;
use crate::selection::SelectionSet;

fn frame(project: &Project, rows: &SelectionSet, local: bool) -> Option<(Vec3, Quat)> {
    let active = rows.active()?;
    let mut pivot = Vec3::ZERO;
    let mut rotation = Quat::IDENTITY;
    for id in rows.iter() {
        if !id.has_geometry(project) {
            return None;
        }
        let parent = id.transform(project);
        let (point, own) = match id.get(project)? {
            Row::Shape { primitive: p, .. } => (p.center, p.shape.rotation()),
            Row::Group { group: g, .. } => (g.center, g.rotation()),
        };
        pivot += parent.point(point);
        if local && id == active {
            rotation = parent.rotation * own
        }
    }
    Some((pivot / rows.len() as f32, rotation))
}

impl Gizmo {
    pub fn many(
        project: &Project,
        rows: &SelectionSet,
        camera: &Camera,
        rect: egui::Rect,
        local: bool,
    ) -> Option<Self> {
        let (center, rotation) = frame(project, rows, local)?;
        Self::at(center, rotation, true, 1., camera, rect, local)
    }
}

impl Handle {
    /// The caller passes a disposable drag-start snapshot and commits it
    /// only if every row stays inside the engine's transform limits.
    pub fn transform_many(
        self,
        project: &mut Project,
        rows: &SelectionSet,
        drag: egui::Vec2,
        local: bool,
        snap: Option<Snap>,
    ) -> bool {
        let Some((pivot, basis)) = frame(project, rows, local) else {
            return false;
        };
        let mut offset = Vec3::ZERO;
        let mut axis = Vec3::X;
        let mut angle = 0.;
        let mut factor = 1.;
        match self {
            Handle::Plane(plane) => {
                let Some(movement) = plane.movement(drag, snap, 1.) else {
                    return false;
                };
                offset = movement;
            }
            Handle::Axis(handle) => {
                axis = basis * AXES[handle.axis];
                let amount = handle.amount(drag, snap, pivot, 1.);
                match handle.mode {
                    Mode::Move => offset = axis * amount,
                    Mode::Rotate => angle = amount,
                    Mode::Scale => factor += amount,
                }
            }
        }
        let turn = Quat::from_axis_angle(axis, angle);
        for id in rows.iter() {
            let parent = id.transform(project);
            let axis = parent.rotation.conjugate() * axis;
            let center = match id.get_mut(project) {
                Some(Row::Shape {
                    primitive: p,
                    array,
                    ..
                }) => {
                    p.local_scale *= factor;
                    if angle != 0.
                        && let Some(degrees) = oxyshape_core::rotation_degrees_mut(p, *array)
                    {
                        rotate(degrees, axis, angle, false);
                    }
                    &mut p.center
                }
                Some(Row::Group { group: g, .. }) => {
                    g.scale *= factor;
                    rotate(&mut g.degrees, axis, angle, false);
                    &mut g.center
                }
                None => return false,
            };
            let radial = parent.point(*center) - pivot;
            *center += parent.inverse_delta(offset + (turn * radial * factor - radial));
        }
        project.valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use oxyshape_core::sdf::Operation;

    fn pair() -> (Project, SelectionSet) {
        let mut p = Project::default();
        let cutter = p.rows[1].primitive_mut().unwrap();
        cutter.local_scale = Vec3::new(1.5, 0.7, 0.9);
        *cutter.shape.degrees_mut().unwrap() = Vec3::X * 27.;
        assert!(p.group_with_next(0));
        p.rows.push(p.rows[0].clone());
        let Row::Group { group, .. } = &mut p.rows[0] else {
            unreachable!()
        };
        group.degrees.y = 35.;
        group.scale = 1.6;
        let Row::Group { group, .. } = &mut p.rows[1] else {
            unreachable!()
        };
        group.center.x = 2.;
        group.degrees.x = 15.;
        let mut set = SelectionSet::from(Some(Selection::root(1)));
        set.pick(Some(Selection::root(0).child(1)), true);
        (p, set)
    }

    fn axis(mode: Mode, axis: usize) -> Handle {
        Handle::Axis(AxisHandle {
            mode,
            axis,
            direction: egui::Vec2::X,
            units: 1.,
        })
    }

    fn pose(p: &Project, id: Selection) -> (Vec3, Quat) {
        let set = SelectionSet::from(Some(id));
        frame(p, &set, true).unwrap()
    }

    #[test]
    fn group_and_cutter_share_world_pivot_and_undo_as_one() {
        let (p, set) = pair();
        let mut doc = Session::new(p.clone(), None, "Pair".into(), false);
        doc.current.selected = set.clone();
        let before = doc.current.clone();
        let (pivot, _) = frame(&p, &set, false).unwrap();
        let angle = std::f32::consts::FRAC_PI_2;
        let turn = Quat::from_rotation_z(angle);
        let next = &mut doc.current.project;
        assert!(axis(Mode::Rotate, 2).transform_many(
            next,
            &set,
            egui::vec2(angle, 0.),
            false,
            None
        ));
        for id in set.iter() {
            let (center, rotation) = pose(&p, id);
            let (after, orientation) = pose(next, id);
            assert!(after.abs_diff_eq(pivot + turn * (center - pivot), 1e-5));
            assert!((orientation.dot(turn * rotation).abs() - 1.).abs() < 1e-5);
        }
        assert_eq!(p.rows[1].members(), next.rows[1].members());
        assert_eq!(p.rows[0].members()[0], next.rows[0].members()[0]);
        let edited = next.clone();
        doc.record(before);
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.current.project, p);
        assert!(doc.redo());
        assert_eq!(doc.current.project, edited);
        assert_eq!(doc.current.selected, set);
    }

    #[test]
    fn move_snaps_on_active_member_axes_and_scale_keeps_aspect_and_offsets() {
        let (p, set) = pair();
        let mut moved = p.clone();
        let active = set.active().unwrap();
        let step = pose(&p, active).1 * Vec3::Y * 0.3;
        assert!(axis(Mode::Move, 1).transform_many(
            &mut moved,
            &set,
            egui::vec2(0.31, 0.),
            true,
            Some(Snap::default())
        ));
        let mut scaled = p.clone();
        let (pivot, _) = frame(&p, &set, false).unwrap();
        assert!(axis(Mode::Scale, 0).transform_many(
            &mut scaled,
            &set,
            egui::vec2(0.5, 0.),
            false,
            None
        ));
        for id in set.iter() {
            let center = pose(&p, id).0;
            assert!(pose(&moved, id).0.abs_diff_eq(center + step, 1e-5));
            assert!(
                pose(&scaled, id)
                    .0
                    .abs_diff_eq(pivot + (center - pivot) * 1.5, 1e-5)
            );
        }
        let cutter = active.get(&scaled).unwrap().primitive().unwrap();
        assert!(
            cutter
                .local_scale
                .abs_diff_eq(Vec3::new(1.5, 0.7, 0.9) * 1.5, 1e-5)
        );
        let Row::Group { group, .. } = &scaled.rows[1] else {
            unreachable!()
        };
        assert_eq!(group.scale, 1.5);
        assert!(!axis(Mode::Scale, 1).transform_many(
            &mut scaled,
            &set,
            egui::vec2(-1., 0.),
            true,
            None
        ));
    }

    #[test]
    fn shell_blocks_shared_gizmo_and_only_oriented_spheres_need_a_capsule() {
        let mut p = Project::default();
        let mut set = SelectionSet::from(Some(Selection::root(0)));
        set.pick(Some(Selection::root(1)), true);
        p.rows[1].primitive_mut().unwrap().operation = Operation::Shell { thickness: 0.1 };
        assert!(frame(&p, &set, false).is_none());
        for row in &mut p.rows {
            let primitive = row.primitive_mut().unwrap();
            primitive.shape = Shape::Sphere { radius: 0.25 };
            primitive.operation = Operation::Add;
        }
        p.rows[0].primitive_mut().unwrap().local_scale.x = 1.3;
        assert!(axis(Mode::Rotate, 1).transform_many(
            &mut p,
            &set,
            egui::vec2(0.4, 0.),
            false,
            None
        ));
        assert!(matches!(
            p.rows[0].primitive().unwrap().shape,
            Shape::Capsule { length: 0., .. }
        ));
        assert!(matches!(
            p.rows[1].primitive().unwrap().shape,
            Shape::Sphere { .. }
        ));
        let rotation = pose(&p, Selection::root(0)).1;
        assert!(rotation.abs_diff_eq(Quat::from_rotation_y(0.4), 1e-5));
    }
}
