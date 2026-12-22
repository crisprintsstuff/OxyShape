use std::{fs, path::Path, process::Command};

use glam::Vec3;
use oxyshape_core::{
    Project, Row, blender, open_project, sampled_preview, save_project,
    sdf::{Operation, Primitive, Shape},
};

fn run(folder: &Path, phase: &str) {
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../integrations/blender/check_roundtrip.py");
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
