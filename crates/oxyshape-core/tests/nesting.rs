use std::fs;

use glam::Vec3;
use oxyshape_core::{
    ArraySpace, Axis, LinearArray, Project, Row, RowPath, export_brush_project, open_brush_recipes,
    open_project, save_project,
    sdf::{MAX_GROUP_DEPTH, OperandSymmetry, Operation, Primitive, Shape},
};

fn wrapped() -> Project {
    let mut project = Project {
        bake_resolution: 32,
        ..Project::default()
    };
    // Wrap one child at every level. Equal primitive ranges must keep
    // their distinct parent indices, even for a single leaf.
    for _ in 0..MAX_GROUP_DEPTH {
        assert!(project.group_with_next(0));
        let Row::Group { members, .. } = &mut project.rows[0] else {
            unreachable!()
        };
        members.pop();
        project
            .add(
                Primitive::new(Shape::Sphere { radius: 0.2 }, Vec3::X, Operation::Add),
                None,
            )
            .unwrap();
    }
    project
}

#[test]
fn equal_spans_keep_immediate_parents_and_refuse_a_fourth_level() {
    let mut p = wrapped();
    let before = p.clone();
    assert!(!p.group_with_next(0));
    assert_eq!(p, before);
    let recipe = p.recipe();
    assert_eq!(
        recipe
            .groups
            .iter()
            .map(|g| (g.parent, g.range()))
            .collect::<Vec<_>>(),
        [(None, 0..1), (Some(0), 0..1), (Some(1), 0..1)]
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wrapped.oxb");
    export_brush_project(&p, &path, "Nested").unwrap();
    assert_eq!(open_brush_recipes(&path).unwrap().remove(0).project, p);
    let leaf = p.paths().0[0];
    leaf.get_mut(&mut p).unwrap().rename("Core").unwrap();
    let path = dir.path().join("part.oxyshape");
    save_project(&p, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), p);
    let mut file: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["version"], 21);
    file["version"] = 20.into();
    fs::write(&path, file.to_string()).unwrap();
    assert!(open_project(&path).unwrap_err().contains("version 21"));
    file["version"] = 21.into();
    let extra = file["project"]["rows"][0].clone();
    file["project"]["rows"][0]["members"][0] = extra;
    fs::write(&path, file.to_string()).unwrap();
    assert!(open_project(&path).is_err());
    assert!(leaf.promote(&mut p).is_some());
    assert!(RowPath::root(0).child(0).child(0).promote(&mut p).is_some());
    save_project(&p, &path).unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("\"version\": 20,")
    );
}

#[test]
fn group_array_and_symmetry_budgets_fail_atomically() {
    let mut p = wrapped();
    let root = RowPath::root(0);
    *p.array_mut(0, None).unwrap() = Some(LinearArray {
        enabled: true,
        count: 16,
        spacing: Vec3::X,
        space: ArraySpace::World,
    });
    assert!(p.valid());
    let before = p.clone();
    // 33 primitives would fit but 96 group headers would not.
    assert!(root.duplicate(&mut p).is_none());
    assert_eq!(p, before);
    let Row::Group { group, .. } = root.child(0).get_mut(&mut p).unwrap() else {
        unreachable!()
    };
    group.symmetry = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 11,
    };
    assert!(p.valid());
    let before = p.clone();
    assert!(root.child(0).child(0).child(0).duplicate(&mut p).is_none());
    assert_eq!(p, before);
}

#[test]
fn promoting_a_subgroup_keeps_its_world_transform_and_scales_clearance() {
    let mut p = wrapped();
    let root = RowPath::root(0);
    let child = root.child(0);
    for (id, rotation) in [(root, Vec3::Z * 45.), (child, Vec3::X * 20.)] {
        let Row::Group { group, .. } = id.get_mut(&mut p).unwrap() else {
            unreachable!()
        };
        group.scale = 1.5;
        group.center = Vec3::new(0.4, 0.2, 0.3);
        group.degrees = rotation;
        group.operation = Operation::RetainedPush { gap: 0.1 };
    }
    let world = child.child(0).transform(&p);
    assert_eq!(child.promote(&mut p), Some(root));
    let after = child.transform(&p);
    assert_eq!(after.scale, world.scale);
    assert!(after.point(Vec3::Y).abs_diff_eq(world.point(Vec3::Y), 1e-5));
    assert_eq!(p.rows[0].operation(), Operation::RetainedPush { gap: 0.15 });
}

#[test]
fn brush_v29_fixture_keeps_source_slots_when_edited_and_returned() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/nested-groups-v29.oxb");
    let mut input = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!input.diverged);
    let p = &mut input.project;
    let recipe = p.recipe();
    assert_eq!(
        recipe
            .groups
            .iter()
            .map(|g| (g.parent, g.range()))
            .collect::<Vec<_>>(),
        [(None, 0..4), (Some(0), 0..3), (Some(1), 1..2)]
    );
    assert_eq!(recipe.primitives.len(), 4);
    assert!(!recipe.primitives[3].enabled);
    assert!(recipe.styles.shapes[2].paint_only);
    assert_eq!(recipe.styles.groups[2].color, Some([100, 220, 90]));
    assert_eq!(recipe.groups[2].array.unwrap().count, 2);
    assert_eq!(recipe.groups[2].operation, Operation::Subtract);
    let root = RowPath::root(0);
    let middle = root.child(0);
    let cutter = middle.child(1);
    let leaf = cutter.child(0);
    assert_eq!(p.paths().0[1], leaf);
    let Row::Group { group, .. } = middle.get_mut(p).unwrap() else {
        unreachable!()
    };
    group.degrees.y += 12.;
    leaf.get_mut(p).unwrap().primitive_mut().unwrap().center.x += 0.035;
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("plate.oxyshape");
    save_project(p, &native).unwrap();
    let reopened = open_project(&native).unwrap();
    assert_eq!(reopened, *p);
    let output = dir.path().join("plate.oxb");
    export_brush_project(&reopened, &output, &input.name).unwrap();
    let returned = open_brush_recipes(&output).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(returned.project, *p);
    assert!(cutter.make_independent(p));
    assert_eq!(*p, reopened.independent_copy().unwrap());
}

#[test]
fn rotation_and_scaling_use_the_new_pivot_under_transformed_parents() {
    let mut p = wrapped();
    let parent = RowPath::root(0);
    let inner = parent.child(0).child(0);
    let leaf = inner.child(0);
    for (id, scale, angles) in [
        (parent, 1.4, Vec3::new(24., 5., -39.)),
        (parent.child(0), 0.6, Vec3::new(-6., 30., 9.)),
        (inner, 1.2, Vec3::new(17., 21., -25.)),
    ] {
        let Row::Group { group, .. } = id.get_mut(&mut p).unwrap() else {
            unreachable!()
        };
        group.degrees = angles;
        group.scale = scale;
        group.center = Vec3::new(0.5, -0.4, 0.23);
    }
    let original = leaf.transform(&p);
    let anchor = Vec3::new(1.2, 0.35, -0.6);
    assert!(inner.set_group_pivot(&mut p, anchor));
    let placed = leaf.transform(&p);
    for point in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(placed.point(point).abs_diff_eq(original.point(point), 1e-5));
    }
    let Row::Group { group, .. } = inner.get_mut(&mut p).unwrap() else {
        unreachable!()
    };
    group.scale *= 2.;
    group.degrees.y += 40.;
    let after = leaf.transform(&p);
    assert!(after.point(placed.pivot).abs_diff_eq(anchor, 1e-5));
    let radius = original.point(Vec3::X).distance(anchor);
    assert!((after.point(Vec3::X).distance(anchor) - 2. * radius).abs() < 1e-5);
    assert!(inner.set_group_pivot(&mut p, Vec3::ZERO));
    assert!(leaf.transform(&p).center.abs_diff_eq(Vec3::ZERO, 1e-5));
    assert!(
        leaf.transform(&p)
            .point(Vec3::X)
            .abs_diff_eq(after.point(Vec3::X), 1e-5)
    );
}

#[test]
fn invalid_or_non_group_pivot_edit_is_atomic() {
    let mut p = wrapped();
    let root = RowPath::root(0);
    let Row::Group { group, .. } = root.get_mut(&mut p).unwrap() else {
        unreachable!()
    };
    group.scale = 0.05;
    let before = p.clone();
    for target in [Vec3::splat(f32::NAN), Vec3::X * 1e6, Vec3::X * 1000.] {
        assert!(!root.set_group_pivot(&mut p, target));
        assert_eq!(p, before);
    }
    assert!(!RowPath::root(1).set_group_pivot(&mut p, Vec3::ZERO));
    assert_eq!(p, before);
    let Row::Group { group, .. } = root.get_mut(&mut p).unwrap() else {
        unreachable!()
    };
    group.operation = Operation::Shell { thickness: 0.2 };
    let before = p.clone();
    assert!(!root.child(0).set_group_pivot(&mut p, Vec3::X));
    assert_eq!(p, before);
}
