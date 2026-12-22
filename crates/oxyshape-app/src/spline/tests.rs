use super::*;
use oxyshape_core::Row;

#[test]
fn inspector_inserts_on_the_bend_and_extends_only_at_the_end() {
    let mut controls = SplinePoints::new(&[-Vec3::X, Vec3::Y, Vec3::X]).unwrap();
    let insert = Insertion::after(&controls, 0.1, 0).unwrap();
    // The first arc bows above the straight chord from (-1, 0) to (0, 1).
    assert!(insert.control.point.y > insert.control.point.x + 1.1);
    let mut selected = 0;
    insert.apply(&mut controls, 0.1, &mut selected);
    assert_eq!(selected, 1);
    assert_eq!(
        controls.as_slice(),
        &[-Vec3::X, insert.control.point, Vec3::Y, Vec3::X]
    );
    let extend = Insertion::after(&controls, 0.1, 3).unwrap();
    extend.apply(&mut controls, 0.1, &mut selected);
    assert_eq!(selected, 4);
    assert_eq!(controls.as_slice()[4], Vec3::new(1.5, -0.5, 0.0));
}

#[test]
fn coincident_controls_and_the_point_limit_keep_indices_stable() {
    let a = -Vec3::X;
    let b = Vec3::X;
    let controls = SplinePoints::new(&[a, a, b, a]).unwrap();
    let inserts: Vec<_> = midpoints(&controls, 0.1).collect();
    assert_eq!(inserts.len(), 2);
    assert_eq!((inserts[0].index, inserts[1].index), (2, 3));
    // The reversal at b gives a zero end tangent. At t = 0.5 the
    // cubic with X coordinates [-1, -1/3, 1, 1] evaluates to 0.25.
    assert!(inserts[0].control.point.abs_diff_eq(Vec3::X * 0.25, 1e-6));
    assert!(inserts[1].control.point.abs_diff_eq(Vec3::X * 0.25, 1e-6));
    let full = SplinePoints::new(&[a, b, a, b, a, b, a, b]).unwrap();
    assert_eq!(midpoints(&full, 0.1).count(), 0);
    assert!(Insertion::after(&full, 0.1, 7).is_none());
}

#[test]
fn overlapping_controls_prefer_the_selected_point_and_hide_crowded_inserts() {
    let spline = SplinePlacement {
        controls: SplinePoints::new(&[Vec3::ZERO, Vec3::ZERO, Vec3::X * 0.001]).unwrap(),
        radius: 0.1,
        center: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    let camera = Camera::default();
    let rect = egui::Rect::from_min_size(egui::pos2(40., 25.), egui::vec2(500., 400.));
    let overlay = spline.overlay(&camera, rect);
    let pos = overlay.points[1].unwrap();
    assert!(overlay.inserts.is_empty());
    assert_eq!(overlay.hit(pos, 1), Some(Target::Point(1)));
    assert_eq!(spline.drag(&camera, rect, pos, 1).unwrap().index, 1);
    assert_eq!(overlay.hit(pos + egui::vec2(0., 20.), 0), None);
}

#[test]
fn scaled_group_member_supports_drag_insertion_and_undo() {
    let mut project = Project::default();
    project.group_with_next(0);
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.degrees = Vec3::Z * 20.0;
    group.scale = 1.2;
    let p = members[0].primitive_mut().unwrap();
    let control = Vec3::new(0.35, 0.2, 0.1);
    p.shape = Shape::Spline {
        controls: SplinePoints::new(&[control, -control]).unwrap(),
        radius: 0.1,
        degrees: Vec3::Y * 15.0,
    };
    p.local_scale = Vec3::new(1.5, 0.8, 0.6);
    let expected = group.to_world(p.center + p.shape.rotation() * (p.local_scale * control));
    let selection = Selection::new(0, Some(0));
    let before = SplinePlacement::selected(&project, selection).unwrap();
    assert!(before.world(control).abs_diff_eq(expected, 1e-5));
    let camera = Camera::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0));
    let overlay = before.overlay(&camera, rect);
    let start = overlay.points[0].unwrap();
    let drag = before.drag(&camera, rect, start, 0).unwrap();
    let delta = egui::vec2(18.0, -23.0);
    drag.apply(&mut project, selection, delta);
    let after = SplinePlacement::selected(&project, selection).unwrap();
    let end = after.overlay(&camera, rect).points[0].unwrap();
    assert!(end.distance(start + delta) < 0.001);

    let (insert, pos) = overlay.inserts[0];
    assert_eq!(
        insert,
        Insertion::after(&before.controls, before.radius, 0).unwrap()
    );
    assert!(before.drag(&camera, rect, pos, 0).is_none());
    let mut doc = crate::session::Session::new(project, None, String::new(), false);
    doc.current.selected = Some(selection).into();
    let overlay = after.overlay(&camera, rect);
    let (_, pos) = overlay.inserts[0];
    let original = doc.current.clone();
    Target::Point(1).activate(&mut doc.current);
    doc.record(original.clone());
    assert!(!doc.dirty());
    assert!(!doc.can_undo());
    Target::Point(0).activate(&mut doc.current);
    overlay.hit(pos, 0).unwrap().activate(&mut doc.current);
    doc.record(original.clone());
    assert_eq!(doc.current.spline_point, 1);
    let changed = SplinePlacement::selected(&doc.current.project, selection).unwrap();
    assert!(
        changed.overlay(&camera, rect).points[1]
            .unwrap()
            .distance(pos)
            < 0.001
    );
    assert!(doc.undo());
    assert_eq!(doc.current.project, original.project);
    assert_eq!(doc.current.spline_point, 0);
    assert!(!doc.can_undo());
    assert!(doc.redo());
    assert_eq!(doc.current.spline_point, 1);
}

#[test]
fn point_radii_survive_insertion_extension_removal_and_return_to_uniform() {
    let mut controls = SplinePoints::new(&[-Vec3::X, Vec3::Y, Vec3::X]).unwrap();
    let mut uniform = 0.2;
    let mut selected = 0;
    Insertion::after(&controls, uniform, 0)
        .unwrap()
        .apply(&mut controls, uniform, &mut selected);
    assert!(controls.radii().is_none());
    assert!(controls.remove(selected));
    assert!(controls.set_radius(1, 0.4, uniform));
    let middle = controls.interpolate(0, 0.5, uniform).unwrap();
    Insertion::after(&controls, uniform, 0)
        .unwrap()
        .apply(&mut controls, uniform, &mut selected);
    assert_eq!(controls.as_slice()[selected], middle.point);
    assert_eq!(controls.radii().unwrap(), &[0.2, middle.radius, 0.4, 0.2]);
    assert!(controls.remove(1));
    assert!(controls.set_radius(2, 0.08, uniform));
    Insertion::after(&controls, uniform, 2)
        .unwrap()
        .apply(&mut controls, uniform, &mut selected);
    assert_eq!(controls.radii().unwrap(), &[0.2, 0.4, 0.08, 0.08]);
    let positions = controls.as_slice().to_vec();
    make_uniform(&mut controls, &mut uniform, 1);
    assert_eq!(uniform, 0.4);
    assert_eq!(controls.as_slice(), positions);
    assert!(controls.radii().is_none());
}
