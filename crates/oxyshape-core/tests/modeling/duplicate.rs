use super::*;
use oxyshape_core::{export_brush_project, open_brush_recipes};

pub(super) fn cutters() -> Case {
    let mut case = plate("duplicate cutters");
    let p = &mut case.project;
    p.bake_resolution = 64;
    let drill = Shape::Cylinder {
        radius: 0.15,
        height: 1.5,
        degrees: Vec3::new(90., 0., 25.),
    };
    p.add(
        Primitive::new(drill, Vec3::new(-0.48, 0., 0.), Operation::Subtract)
            .with_local_scale(Vec3::new(1.3, 1., 0.85)),
        None,
    )
    .unwrap();
    let Row::Shape {
        style, primitive, ..
    } = &mut p.rows[1]
    else {
        unreachable!()
    };
    primitive.blend = 0.02;
    style.color = Some([210, 80, 50]);
    assert_eq!(p.duplicate(1, None), Some((2, None)));
    assert_eq!(p.rows[1], p.rows[2]);
    let Row::Shape { primitive, .. } = &mut p.rows[2] else {
        unreachable!()
    };
    primitive.center.y = 0.18;
    assert!(p.group_with_next(1));
    let Row::Group { group, style, .. } = &mut p.rows[1] else {
        unreachable!()
    };
    group.degrees.z = 35.;
    group.scale = 1.15;
    style.color = Some([78, 182, 200]);
    p.insert_shell_after(1, None, 0.).unwrap();
    let tail = p.rows[2].clone();
    assert_eq!(p.duplicate(1, None), Some((2, None)));
    assert_eq!(p.rows[1], p.rows[2]);
    assert_eq!(p.rows[3], tail);
    assert_eq!(p.recipe().groups[1].range(), 3..5);
    let Row::Group { group, .. } = &mut p.rows[2] else {
        unreachable!()
    };
    group.center.x = 0.48;
    case.probes = vec![(-0.48, 0., None), (0.48, 0., None), (0., 0., Some(0.2))];
    case
}

#[test]
fn duplicate_group_reopens_with_distinct_ranges_and_styles() {
    let dir = tempfile::tempdir().unwrap();
    let case = cutters();
    let project = case.reopen(dir.path());
    let file = dir.path().join("copies.oxb");
    export_brush_project(&project, &file, "Panel").unwrap();
    let copy = open_brush_recipes(&file).unwrap().remove(0);
    assert!(!copy.diverged);
    assert_eq!(copy.project, project);
    let glb = dir.path().join("copies.glb");
    bake_glb(&copy.project, &glb, "Panel").unwrap();
    case.check_glb(&glb);
}
