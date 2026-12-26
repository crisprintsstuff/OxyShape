use super::*;
use oxyshape_core::{RowPath, export_brush_project, open_brush_recipes, sdf::ReliefEdge};

pub(super) fn edges() -> Case {
    let mut case = plate("relief edges");
    let p = &mut case.project;
    p.bake_resolution = 96;
    // Keep the floor above the middle of the solid, away from its back face.
    let base = p.rows[0].primitive_mut().unwrap();
    base.center.z = -0.2;
    base.shape = Shape::Box {
        size: Vec3::new(2., 1.4, 0.8),
        degrees: Vec3::ZERO,
    };
    let stamp = Shape::Box {
        size: Vec3::new(0.5, 0.6, 0.76),
        degrees: Vec3::ZERO,
    };
    let mut raised = Primitive::new(
        stamp,
        Vec3::new(-0.5, 0., 0.25),
        Operation::Emboss { height: 0.2 },
    );
    raised.blend = 0.04;
    raised.relief_edge = Some(ReliefEdge {
        width: 0.12,
        profile: BlendProfile::Chamfer,
    });
    p.add(raised, None).unwrap();
    let mut cut = Primitive::new(
        stamp,
        Vec3::new(0.5, 0., 0.25),
        Operation::Engrave { depth: 0.2 },
    );
    cut.blend = 0.04;
    cut.blend_profile = BlendProfile::Chamfer;
    cut.relief_edge = Some(ReliefEdge {
        width: 0.12,
        profile: BlendProfile::Smooth,
    });
    p.add(cut, None).unwrap();
    p.add(
        Primitive::new(
            Shape::Sphere { radius: 0.14 },
            cut.center + Vec3::Y * 0.32,
            Operation::Add,
        ),
        None,
    )
    .unwrap();
    assert!(p.group_with_next(2));
    let Row::Group {
        group,
        members,
        style,
        ..
    } = &mut p.rows[2]
    else {
        unreachable!()
    };
    assert_eq!(group.relief_edge, cut.relief_edge);
    assert_eq!(members[0].primitive().unwrap().relief_edge, None);
    style.color = Some([40, 80, 235]);
    group.degrees.z = 180.;
    p.rows[1].style_mut().color = Some([230, 40, 40]);
    // Where side and cap distances match, a chamfer retreats by half
    // its width and a smooth join retreats by one quarter.
    case.probes = vec![
        (-0.5, 0., Some(0.4)),
        (-0.31, 0., Some(0.34)),
        (0., 0., Some(0.2)),
        (0.5, 0., Some(0.)),
        (0.72, 0., Some(0.03)),
    ];
    case
}

#[test]
fn independent_edges_survive_native_and_editable_exchange_and_bake() {
    let dir = tempfile::tempdir().unwrap();
    let case = edges();
    let p = case.reopen(dir.path());
    let brush = dir.path().join("edges.oxb");
    export_brush_project(&p, &brush, case.name).unwrap();
    let returned = open_brush_recipes(&brush).unwrap().remove(0);
    assert_eq!(p, returned.project);
    let glb = dir.path().join("edges.glb");
    let inspected = oxyshape_core::bake_mesh(&returned.project).unwrap();
    assert!(inspected.is_painted());
    let exported = bake_glb(&returned.project, &glb, case.name).unwrap();
    assert_eq!(inspected.triangle_count(), exported);
    let preview_glb = dir.path().join("inspection.glb");
    oxy_io::export_pieces(
        &[oxy_io::ExportPiece::new(case.name, &inspected)],
        &preview_glb,
    )
    .unwrap();
    assert_eq!(
        std::fs::read(&preview_glb).unwrap(),
        std::fs::read(&glb).unwrap()
    );
    case.check_glb(&glb);
}

#[test]
fn promoting_a_subgroup_scales_both_edges_once() {
    let mut p = edges().project;
    assert!(p.group_with_next(1));
    let Row::Group { group, .. } = &mut p.rows[1] else {
        unreachable!()
    };
    group.scale = 1.5;
    let id = RowPath::new(1, Some(1)).promote(&mut p).unwrap();
    let Row::Group { group, .. } = id.get(&p).unwrap() else {
        unreachable!()
    };
    assert_eq!(group.operation, Operation::Engrave { depth: 0.2 * 1.5 });
    assert_eq!(group.blend, 0.04 * 1.5);
    assert_eq!(group.relief_edge.unwrap().width, 0.12 * 1.5);
}

#[test]
fn oxybrush_v30_member_and_group_keep_independent_profiles_after_edits() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/relief-edges-v30.oxb");
    let mut input = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!input.diverged);
    let p = &mut input.project;
    let member = RowPath::new(0, Some(1))
        .get_mut(p)
        .unwrap()
        .primitive_mut()
        .unwrap();
    assert_eq!(member.blend_profile, BlendProfile::Smooth);
    let top = member.relief_edge.as_mut().unwrap();
    assert_eq!(top.profile, BlendProfile::Chamfer);
    assert_eq!(top.width, 0.18);
    top.width = 0.;
    let Row::Group { group, .. } = RowPath::new(0, Some(2)).get_mut(p).unwrap() else {
        unreachable!()
    };
    assert_eq!(group.blend_profile, BlendProfile::Chamfer);
    let floor = group.relief_edge.as_mut().unwrap();
    assert_eq!(floor.profile, BlendProfile::Smooth);
    assert_eq!(floor.width, 0.22);
    floor.width = 0.4; // Wider than the depth. Only evaluation limits the width.
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("edited.oxyshape");
    save_project(p, &native).unwrap();
    let reopened = open_project(&native).unwrap();
    assert_eq!(reopened, *p);
    let brush = dir.path().join("edited.oxb");
    export_brush_project(&reopened, &brush, &input.name).unwrap();
    assert_eq!(open_brush_recipes(&brush).unwrap()[0].project, *p);
}

#[test]
fn only_authored_edges_require_v22_even_when_disabled_or_sharp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.oxyshape");
    let mut p = Project::default();
    let id = RowPath::root(1);
    let stamp = id.get_mut(&mut p).unwrap().primitive_mut().unwrap();
    stamp.operation = Operation::Emboss { height: 0.2 };
    stamp.enabled = false;
    save_project(&p, &path).unwrap();
    let old = std::fs::read_to_string(&path).unwrap();
    assert!(old.contains("\"version\": 8"));
    assert!(!old.contains("relief_edge"));
    assert_eq!(open_project(&path).unwrap(), p);
    std::fs::write(&path, old.replace("\"version\": 8", "\"version\": 22")).unwrap();
    assert!(open_project(&path).is_err());
    let stamp = id.get_mut(&mut p).unwrap().primitive_mut().unwrap();
    stamp.relief_edge = Some(ReliefEdge {
        width: 0.,
        profile: BlendProfile::Chamfer,
    });
    assert!(p.group_with_next(0));
    save_project(&p, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), p);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("\"version\": 22"));
    for bad in [
        saved.replace("\"version\": 22", "\"version\": 8"),
        saved.replace("\"width\": 0.0", "\"width\": -1.0"),
        saved.replace("\"chamfer\"", "\"unknown\""),
    ] {
        assert_ne!(bad, saved);
        std::fs::write(&path, bad).unwrap();
        assert!(open_project(&path).is_err());
    }
}
