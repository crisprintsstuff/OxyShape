use glam::Vec3;
use oxyshape_core::{
    ArraySpace::{self, Local, World},
    Axis, LinearArray, Project, Row, open_project, save_project,
    sdf::{MAX_POSITION, MAX_SHAPES, OperandSymmetry, Operation},
};

fn linear(count: u8, spacing: Vec3, space: ArraySpace) -> Option<LinearArray> {
    Some(LinearArray {
        enabled: true,
        count,
        spacing,
        space,
    })
}

#[test]
fn nonuniform_shape_rotates_local_spacing_without_scaling_or_reordering() {
    let mut project = Project::default();
    let Row::Shape {
        primitive,
        style,
        array,
        ..
    } = &mut project.rows[1]
    else {
        unreachable!()
    };
    primitive.local_scale = Vec3::new(2., 0.6, 0.9);
    *primitive.shape.degrees_mut().unwrap() = Vec3::Z * 90.;
    primitive.symmetry = OperandSymmetry::Radial {
        axis: Axis::Z,
        repetitions: 3,
    };
    let source = *primitive;
    style.color = Some([9, 80, 234]);
    style.paint_only = true;
    *array = linear(3, Vec3::new(-0.2, 0.3, 0.15), Local);
    let recipe = project.recipe();
    assert_eq!(project.rows.len(), 2);
    for i in 0..3 {
        let copy = recipe.primitives[i + 1];
        assert!(
            (copy.center - source.center).abs_diff_eq(Vec3::new(-0.3, -0.2, 0.15) * i as f32, 1e-5)
        );
        assert_eq!(copy.local_scale, source.local_scale);
        assert_eq!(copy.symmetry, source.symmetry);
        assert_eq!(recipe.styles.shapes[i + 1].color, Some([9, 80, 234]));
        assert!(recipe.styles.shapes[i + 1].paint_only);
    }
    let slot = project.array_mut(1, None).unwrap().as_mut().unwrap();
    slot.space = World;
    let spacing = slot.spacing;
    assert_eq!(
        project.recipe().primitives[3].center,
        source.center + 2. * spacing
    );
    project
        .array_mut(1, None)
        .unwrap()
        .as_mut()
        .unwrap()
        .spacing = Vec3::ZERO;
    assert!(project.make_independent(1, None));
    assert_eq!(project.rows[1], project.rows[3]);
    assert!(!project.has_arrays());
}

#[test]
fn member_and_parent_steps_compose_in_model_units_and_survive_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("members.oxyshape");
    let mut p = Project::default();
    assert!(p.group_with_next(0));
    let Row::Group {
        group,
        array,
        members,
        ..
    } = &mut p.rows[0]
    else {
        unreachable!()
    };
    group.scale = 2.5;
    group.degrees.z = 90.;
    group.pivot = Vec3::new(0.1, 0.2, 0.3);
    group.center = Vec3::new(2., -1., 0.);
    *array = linear(2, Vec3::X, World);
    *members[1].primitive.shape.degrees_mut().unwrap() = Vec3::Z * 90.;
    members[1].array = linear(3, Vec3::X * 0.5, Local);
    let origin = group.to_world(members[1].primitive.center);
    assert_eq!(p.shape_count(), 8);
    assert_eq!(p.array_capacity(0, None), 4);
    assert_eq!(p.array_capacity(0, Some(1)), 7);
    assert!(p.valid());
    save_project(&p, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), p);
    let recipe = p.recipe();
    for (i, g) in recipe.groups.iter().enumerate() {
        for j in 0..3 {
            let actual = g.to_world(recipe.primitives[g.start + 1 + j].center);
            assert!(actual.abs_diff_eq(origin + Vec3::X * (i as f32 - 0.5 * j as f32), 1e-5));
        }
    }
    p.array_mut(0, Some(1)).unwrap().as_mut().unwrap().space = World;
    let before = p.independent_copy().unwrap();
    let r = before.recipe();
    assert!(
        r.groups[0]
            .to_world(r.primitives[3].center)
            .abs_diff_eq(origin + Vec3::X, 1e-5)
    );
    assert!(p.make_independent(0, Some(1)));
    assert!(p.has_arrays());
    assert!(p.make_independent(0, None));
    assert_eq!(p, before);
}

#[test]
fn disabled_array_keeps_settings_without_spending_slots_and_old_files_do_not_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.oxyshape");
    let mut p = Project::default();
    save_project(&p, &path).unwrap();
    let old = std::fs::read(&path).unwrap();
    assert!(!String::from_utf8_lossy(&old).contains("array"));
    p = open_project(&path).unwrap();
    *p.array_mut(1, None).unwrap() = linear(16, Vec3::Z, Local);
    assert!(!p.valid());
    p.array_mut(1, None).unwrap().as_mut().unwrap().enabled = false;
    assert_eq!(p.shape_count(), 2);
    assert!(!p.make_independent(1, None));
    save_project(&p, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), p);
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 17);
    json["version"] = 1.into();
    std::fs::write(&path, json.to_string()).unwrap();
    assert!(open_project(&path).unwrap_err().contains("version 17"));
    json["version"] = 17.into();
    json["project"]["rows"][1]["array"]["count"] = 255.into();
    std::fs::write(&path, json.to_string()).unwrap();
    assert!(open_project(&path).is_err());
    save_project(&p.independent_copy().unwrap(), &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), old);
}

#[test]
fn reject_large_or_invalid_arrays_before_expansion_and_respect_nested_symmetry() {
    let mut p = Project::default();
    p.rows.truncate(1);
    *p.array_mut(0, None).unwrap() = linear(MAX_SHAPES as u8, Vec3::X, World);
    assert!(p.valid());
    assert_eq!(p.recipe().primitives.len(), MAX_SHAPES);
    for (count, step) in [
        (0, 1.),
        (17, 0.),
        (255, 0.),
        (2, f32::NAN),
        (3, MAX_POSITION),
    ] {
        *p.array_mut(0, None).unwrap() = linear(count, Vec3::Y * step, World);
        assert!(!p.valid());
        assert!(!p.make_independent(0, None));
        assert_eq!(p.rows.len(), 1);
    }
    let mut p = Project::default();
    p.insert_shell_after(1, None, 0.1).unwrap();
    *p.array_mut(2, None).unwrap() = linear(2, Vec3::X, World);
    assert!(!p.valid());
    p.rows.pop();
    p.group_with_next(0);
    let Row::Group {
        members,
        group,
        array,
        ..
    } = &mut p.rows[0]
    else {
        unreachable!()
    };
    let radial = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 10,
    };
    group.symmetry = radial;
    members[1].primitive.symmetry = radial;
    assert_eq!(members[1].primitive.operation, Operation::Subtract);
    *array = linear(2, Vec3::X, World);
    assert_eq!(p.shape_count(), 4);
    assert!(!p.valid());
}

#[test]
fn adding_a_member_reserves_a_slot_in_every_group_instance() {
    let mut p = Project::default();
    let primitive = p.recipe().primitives[0];
    assert!(p.group_with_next(0));
    *p.array_mut(0, None).unwrap() = linear(7, Vec3::X, World);
    assert_eq!(p.shape_count(), 14);
    let before = p.clone();
    assert!(p.add(primitive, Some(0)).is_none());
    assert!(p.insert_after(primitive, 0, Some(0)).is_none());
    assert_eq!(p, before);
    assert!(p.add(primitive, None).is_some());
    assert!(p.valid());
}
