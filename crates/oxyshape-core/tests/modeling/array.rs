use super::*;
use oxyshape_core::{ArraySpace, LinearArray, export_brush_project, open_brush_recipes};

pub(super) fn drills() -> Case {
    let mut case = plate("linear array");
    let project = &mut case.project;
    project.bake_resolution = 64;
    let drill = Shape::Cylinder {
        radius: 0.12,
        height: 1.0,
        degrees: Vec3::new(90., 0., 24.),
    };
    let first = Primitive::new(drill, Vec3::ZERO, Operation::Subtract)
        .with_local_scale(Vec3::new(1.4, 0.85, 0.8));
    project.add(first, None).unwrap();
    project
        .add(Primitive::new(drill, Vec3::X * 0.12, Operation::Add), None)
        .unwrap();
    assert!(project.group_with_next(1));
    let Row::Group {
        group,
        style,
        array,
        ..
    } = &mut project.rows[1]
    else {
        unreachable!()
    };
    group.center = Vec3::new(-0.56, -0.08, 0.);
    group.scale = 1.15;
    group.degrees.z = 90.;
    group.blend = 0.025;
    style.color = Some([247, 126, 65]);
    *array = Some(LinearArray {
        enabled: true,
        count: 3,
        spacing: Vec3::NEG_Y * 0.56,
        space: ArraySpace::Local,
    });
    for x in [-0.56, 0., 0.56] {
        case.probes
            .extend([(x, -0.08, None), (x, 0.06, None), (x, 0.45, Some(0.2))]);
    }
    case.probes.push((0.28, 0., Some(0.2)));
    case
}

#[test]
fn linear_group_reopens_bakes_and_exports_without_expansion() {
    let dir = tempfile::tempdir().unwrap();
    let case = drills();
    let mut p = case.reopen(dir.path());
    let glb = dir.path().join("array.glb");
    bake_glb(&p, &glb, "Drills").unwrap();
    case.check_glb(&glb);
    let path = dir.path().join("array.oxb");
    export_brush_project(&p, &path, "Drills").unwrap();
    let returned = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(returned.project, p);
    let source = returned.project.recipe();
    assert_eq!(source.primitives.len(), 3);
    assert_eq!(source.groups.len(), 1);
    assert_eq!(source.groups[0].range(), 1..3);
    assert_eq!(source.groups[0].array.unwrap().count, 3);
    let editable = p.independent_copy().unwrap();
    assert_eq!(p, case.project);
    assert_eq!(p.rows.len(), 2);
    assert_eq!(editable.rows.len(), 4);
    assert_eq!(editable.shape_count(), 7);
    let recipe = editable.recipe();
    for i in 0..3 {
        let g = recipe.groups[i];
        assert_eq!(g.range(), 1 + 2 * i..3 + 2 * i);
        assert_eq!(g.operation, Operation::Subtract);
        assert!((g.center.x - (i as f32 - 1.) * 0.56).abs() < 1e-5);
        assert_eq!(recipe.styles.groups[i].color, Some([247, 126, 65]));
    }
    let explicit_glb = dir.path().join("copies.glb");
    bake_glb(&editable, &explicit_glb, "Drills").unwrap();
    assert!(std::fs::read(&glb).unwrap() == std::fs::read(explicit_glb).unwrap());
    assert!(p.make_independent(1, None));
    assert_eq!(p, editable);
    let before = p.rows[1].clone();
    let Row::Group { members, .. } = &mut p.rows[2] else {
        unreachable!()
    };
    members[0].primitive_mut().unwrap().enabled = false;
    assert_eq!(p.rows[1], before);
}

pub(super) fn nested_drills() -> Case {
    let mut case = drills();
    case.name = "Nested cutters";
    let p = &mut case.project;
    // Two wrappers cancel one another's transforms. The original three
    // holes and the intervening plate should still hit the same probes.
    for _ in 0..2 {
        let mut spare = Primitive::new(Shape::Sphere { radius: 0.1 }, Vec3::ZERO, Operation::Add);
        spare.enabled = false;
        p.add(spare, None).unwrap();
        assert!(p.group_with_next(1));
    }
    let Row::Group {
        group: outer,
        members,
        ..
    } = &mut p.rows[1]
    else {
        unreachable!()
    };
    outer.scale = 2.;
    outer.degrees.z = 90.;
    let Row::Group { group: middle, .. } = &mut members[0] else {
        unreachable!()
    };
    middle.scale = 0.5;
    middle.degrees.z = -90.;
    case
}

#[test]
fn nested_cutters_round_trip_with_array_transforms_colors_and_disabled_siblings() {
    let dir = tempfile::tempdir().unwrap();
    let case = nested_drills();
    let project = case.reopen(dir.path());
    let recipe = project.recipe();
    assert_eq!(
        recipe
            .groups
            .iter()
            .map(|g| (g.parent, g.range()))
            .collect::<Vec<_>>(),
        [(None, 1..5), (Some(0), 1..4), (Some(1), 1..3)]
    );
    assert_eq!(recipe.stack().expanded_len(), Ok(9));
    let path = dir.path().join("nested.oxb");
    export_brush_project(&project, &path, "Nested cutters").unwrap();
    let returned = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(returned.project, project);
    let glb = dir.path().join("cut.glb");
    bake_glb(&returned.project, &glb, case.name).unwrap();
    case.check_glb(&glb);
    let explicit = project.independent_copy().unwrap();
    let copies = dir.path().join("copies.glb");
    bake_glb(&explicit, &copies, case.name).unwrap();
    assert!(std::fs::read(glb).unwrap() == std::fs::read(copies).unwrap());
}

pub(super) fn pivoted_drills() -> Case {
    let mut case = nested_drills();
    case.name = "Relocated cutter pivots";
    let root = oxyshape_core::RowPath::root(1);
    let middle = root.child(0);
    let inner = middle.child(0);
    let p = &mut case.project;
    let original = p.clone();
    for (id, target) in [
        (root, Vec3::new(0.25, 0.1, -0.3)),
        (middle, Vec3::new(-0.4, 0.15, 0.21)),
        (inner, Vec3::new(0.3, 0.4, 0.1)),
    ] {
        let members = id.get(p).unwrap().members().to_vec();
        assert!(id.set_group_pivot(p, target));
        assert_eq!(id.get(p).unwrap().members(), members);
        let transform = id.child(0).transform(p);
        assert!(transform.center.abs_diff_eq(target, 1e-5));
        for leaf in p.paths().0 {
            let point = leaf.get(p).unwrap().primitive().unwrap().center;
            let start = leaf.transform(&original).point(point);
            assert!(leaf.transform(p).point(point).abs_diff_eq(start, 1e-5));
        }
    }
    case
}

#[test]
fn edited_pivots_preserve_nested_cuts_after_native_and_brush_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let case = pivoted_drills();
    let project = case.reopen(dir.path());
    let brush = dir.path().join("pivots.oxb");
    export_brush_project(&project, &brush, case.name).unwrap();
    let returned = open_brush_recipes(&brush).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(returned.project, project);
    let path = dir.path().join("relocated.glb");
    bake_glb(&returned.project, &path, case.name).unwrap();
    // The probes are identical to the original three through holes.
    case.check_glb(&path);
}
