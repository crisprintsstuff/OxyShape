use super::*;
use crate::{editor::Selection, picking::Scene, session::Session};
use glam::vec3;
use oxyshape_core::{ArraySpace, LinearArray, Project, Row, sdf::Operation};

#[test]
fn ruler_finishes_after_two_hits_and_can_restart_or_cancel() {
    let mut ruler = Ruler::default();
    assert!(!ruler.active());
    ruler.toggle();
    ruler.place(Vec3::X);
    assert!(matches!(ruler, Ruler::Second(p) if p == Vec3::X));
    let end = vec3(4., -4., 0.);
    ruler.place(end);
    assert!(!ruler.active());
    ruler.place(Vec3::ZERO);
    assert!(matches!(ruler, Ruler::Fixed(a, b) if a.distance(b) == 5. && b == end));
    ruler.toggle();
    assert!(matches!(ruler, Ruler::First));
    ruler.toggle();
    assert!(matches!(ruler, Ruler::Off));
}

#[test]
fn surface_points_measure_the_hole_and_ignore_empty_space() {
    let doc = Session::new(Project::default(), None, "Measure".into(), false);
    let scene = Scene::new(&doc.current.project);
    let center = doc.current.project.rows[1].primitive().unwrap().center;
    let wall = |dir| {
        let (point, row) = scene.hit(center, dir, 1e-5).unwrap();
        assert_eq!(row, Selection::root(1));
        point
    };
    assert!((wall(Vec3::X).distance(wall(-Vec3::X)) - 0.72).abs() < 1e-4);
    assert!(scene.hit(center + Vec3::Y * 3., -Vec3::Y, 1e-5).is_none());
    assert_eq!(doc.current.selected.single(), Some(Selection::root(0)));
    assert!(!doc.dirty() && !doc.can_undo());
}

#[test]
fn source_measurement_excludes_copies_while_surface_rays_reach_them() {
    let mut p = Project::default();
    p.rows.truncate(1);
    *p.rows[0].array_mut() = Some(LinearArray {
        enabled: true,
        count: 3,
        space: ArraySpace::World,
        spacing: Vec3::X * 4.,
    });
    let doc = Session::new(p, None, "Array".into(), false);
    let (bounds, pair) = selection(&doc.current).unwrap();
    assert!(pair.is_none());
    assert!(bounds.extent().abs_diff_eq(vec3(1.9, 1.35, 1.65), 1e-5));
    let scene = Scene::new(&doc.current.project);
    let front = |x| scene.hit(vec3(x, 0., 5.), -Vec3::Z, 1e-5).unwrap().0;
    assert_eq!(front(0.).distance(front(8.)), 8.);
}

#[test]
fn world_dimensions_follow_a_stretched_member_inside_rotated_parents() {
    let mut p = Project::default();
    p.rows[0].primitive_mut().unwrap().local_scale = vec3(2., 1., 0.5);
    assert!(p.group_with_next(0));
    p.rows.push(p.rows[0].clone());
    assert!(p.group_with_next(0));
    let parent = Selection::root(0);
    let child = parent.child(0);
    for (id, angle, scale) in [(parent, 30., 2.), (child, 60., 1.5)] {
        let Row::Group { group, .. } = id.get_mut(&mut p).unwrap() else {
            unreachable!()
        };
        group.degrees.z = angle;
        group.scale = scale;
    }
    let mut doc = Session::new(p, None, "Nested".into(), false);
    let bounds = source_bounds(&doc.current.project, child.child(0)).unwrap();
    assert!(
        bounds
            .extent()
            .abs_diff_eq(vec3(1.35, 3.8, 0.825) * 3., 1e-5)
    );
    let group = source_bounds(&doc.current.project, child).unwrap();
    // The enabled cutter extends beyond the box in local Y.
    assert!((group.extent().x - 6.).abs() < 1e-5);
    let Row::Group { group, .. } = &mut doc.current.project.rows[0] else {
        unreachable!()
    };
    group.enabled = false;
    assert!(source_bounds(&doc.current.project, child).is_none());
}

#[test]
fn center_distance_and_union_follow_edits_undo_and_redo() {
    let mut p = Project::default();
    p.rows[1] = p.rows[0].clone();
    p.rows[1].primitive_mut().unwrap().center = vec3(3., 4., 0.);
    let mut doc = Session::new(p, None, "Pair".into(), false);
    doc.current.selected.pick(Some(Selection::root(1)), true);
    let check = |doc: &Session, dx: f32, length: f32| {
        let (bounds, Some([a, b])) = selection(&doc.current).unwrap() else {
            panic!()
        };
        assert!((a.distance(b) - length).abs() < 1e-5);
        assert!((bounds.extent().x - (1.9 + dx)).abs() < 1e-5);
    };
    check(&doc, 3., 5.);
    let before = doc.current.clone();
    doc.current.project.rows[1]
        .primitive_mut()
        .unwrap()
        .center
        .x = 0.;
    check(&doc, 0., 4.);
    doc.record(before);
    assert!(doc.undo());
    check(&doc, 3., 5.);
    assert!(doc.redo());
    check(&doc, 0., 4.);
    doc.current.project.rows[1]
        .primitive_mut()
        .unwrap()
        .operation = Operation::Shell { thickness: 0.1 };
    assert!(selection(&doc.current).is_none());
}
