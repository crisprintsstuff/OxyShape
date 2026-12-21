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
fn linear_group_reopens_bakes_and_exports_only_by_explicit_conversion() {
    let dir = tempfile::tempdir().unwrap();
    let case = drills();
    let mut p = case.reopen(dir.path());
    let glb = dir.path().join("array.glb");
    bake_glb(&p, &glb, "Drills").unwrap();
    case.check_glb(&glb);
    let path = dir.path().join("array.oxb");
    assert!(
        export_brush_project(&p, &path, "Drills")
            .unwrap_err()
            .contains("linear arrays")
    );
    assert!(!path.exists());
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
    export_brush_project(&editable, &path, "Drills").unwrap();
    let returned = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(returned.project, editable);
    assert!(p.make_independent(1, None));
    assert_eq!(p, editable);
    let before = p.rows[1].clone();
    let Row::Group { members, .. } = &mut p.rows[2] else {
        unreachable!()
    };
    members[0].primitive.enabled = false;
    assert_eq!(p.rows[1], before);
}
