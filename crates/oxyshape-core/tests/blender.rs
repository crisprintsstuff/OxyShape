use std::{fs, path::Path, process::Command};

use glam::Vec3;
use oxyshape_core::{
    Project, Row, blender, open_project, sampled_preview, save_project,
    sdf::{Operation, Primitive, Shape},
};

fn run(folder: &Path, phase: &str) {
    blender_test(folder, "check_roundtrip.py", phase);
}

fn blender_test(folder: &Path, script: &str, phase: &str) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../integrations/blender")
        .join(script);
    let result = Command::new("blender")
        .env("BLENDER_USER_RESOURCES", folder.join("resources"))
        .env("BLENDER_USER_CONFIG", folder.join("config"))
        .env("BLENDER_USER_SCRIPTS", folder.join("scripts"))
        .args([
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(script)
        .arg("--")
        .arg(folder)
        .arg(phase)
        .status()
        .unwrap();
    assert!(result.success(), "Blender {phase} failed");
}

#[test]
#[ignore = "requires Blender 4.2+ on PATH"]
fn blender_round_trips_in_both_directions() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path();
    run(folder, "send");
    let mut project = blender::receive(folder).unwrap();
    assert!(project.source.as_ref().unwrap().0.triangles().len() > 12);
    let center = Vec3::new(3., 1., 2.);
    let bounds = project.recipe().bounds();
    assert!(bounds.center().abs_diff_eq(center, 1e-5));
    assert!(bounds.extent().abs_diff_eq(Vec3::new(2., 1.5, 3.), 1e-5));
    project.bake_resolution = 48;
    project
        .add(
            Primitive::new(
                Shape::Cylinder {
                    radius: 0.35,
                    height: 3.,
                    degrees: Vec3::ZERO,
                },
                center,
                Operation::Subtract,
            ),
            None,
        )
        .unwrap();
    let Row::Shape { style, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    style.color = Some([230, 25, 50]);
    let path = folder.join("cut.oxyshape");
    save_project(&project, &path).unwrap();
    let original = fs::read(&path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(project, reopened);
    let preview = sampled_preview(&reopened).unwrap().unwrap();
    assert!(
        preview
            .raycast(center + Vec3::Y * 3., Vec3::NEG_Y)
            .is_none()
    );
    assert_eq!(
        blender::send(&reopened, folder).unwrap(),
        preview.triangle_count()
    );
    run(folder, "cut");
    let moved = blender::receive(folder).unwrap();
    assert!(moved.rows.is_empty());
    assert!(
        moved
            .recipe()
            .bounds()
            .center()
            .abs_diff_eq(center + Vec3::X * 2., 0.1)
    );
    assert_eq!(fs::read(&path).unwrap(), original);

    let starter = Project::default();
    blender::send(&starter, folder).unwrap();
    run(folder, "starter");
    let returned = blender::receive(folder).unwrap();
    assert!(
        returned
            .recipe()
            .bounds()
            .center()
            .abs_diff_eq(Vec3::X * 2., 0.1)
    );
    assert_eq!(starter, Project::default());
}

#[test]
#[ignore = "requires Blender 4.2+ on PATH"]
fn tandem_updates_source_stack_and_one_result_across_restarts() {
    use blender::tandem::pull;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path();
    let check = |phase| blender_test(folder, "check_tandem.py", phase);
    check("source");
    let mut model = Project {
        bake_resolution: 48,
        ..Project::default()
    };
    assert!(model.group_with_next(0));
    model.rename(0, None, "Housing").unwrap();
    model.rename(0, Some(1), "Bore").unwrap();
    let (linked, first) = pull(&model, folder, None).unwrap();
    assert_eq!(linked.rows, model.rows);
    assert_eq!(linked.source.as_ref().unwrap().0.bounds().center().x, 2.);
    first.publish(&linked, folder).unwrap();
    let path = folder.join("linked.oxyshape");
    save_project(&linked, &path).unwrap();
    check("edit");
    let reopened = open_project(&path).unwrap();
    assert!(first.publish(&reopened, folder).is_err());
    let mut conflict = reopened.clone();
    conflict.rows.clear();
    assert!(pull(&conflict, folder, Some(&first)).is_err());
    let (edited, second) = pull(&reopened, folder, None).unwrap();
    assert_eq!(edited.source.as_ref().unwrap().0.bounds().center().x, 2.5);
    let Row::Group { group, members, .. } = &edited.rows[0] else {
        unreachable!()
    };
    assert_eq!(group.center.y, 0.3);
    assert_eq!(edited.rows[0].name(), Some("Housing"));
    assert_eq!(members[1].name(), Some("Bore"));
    assert!(matches!(
        members[1].primitive().unwrap().shape,
        Shape::Cylinder { radius: 0.27, .. }
    ));
    assert_eq!(
        members[1].primitive().unwrap().operation,
        Operation::Subtract
    );
    second.publish(&edited, folder).unwrap();
    check("refresh");
    assert!(pull(&edited, folder, Some(&second)).is_err());
    for _ in 0..2 {
        model
            .add(
                Primitive::new(Shape::Sphere { radius: 0.2 }, Vec3::X, Operation::Add),
                None,
            )
            .unwrap();
        assert!(model.group_with_next(0));
    }
    let (stack, stack_link) = pull(&model, folder, None).unwrap();
    let stack = Project {
        bake_resolution: 48,
        ..stack
    };
    assert!(!stack_link.uses_mesh() && stack.source.is_none());
    stack_link.publish(&stack, folder).unwrap();
    check("stack");
    let (modified, _) = pull(&stack, folder, Some(&stack_link)).unwrap();
    let recipe = modified.recipe();
    assert_eq!(recipe.groups[1].scale, 1.25);
    assert_eq!(recipe.groups[2].parent, Some(1));
    assert_eq!(recipe.primitives[1].operation, Operation::Intersect);
    assert_eq!(
        modified.rows[0].members()[0].members()[0].members()[1].name(),
        Some("Bore")
    );
}

#[test]
#[ignore = "requires Blender 4.2+ on PATH"]
fn live_sync_coalesces_edits_and_pauses_on_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    blender_test(dir.path(), "check_live.py", "live");
}
