use std::{fs, path::Path};

use oxyshape_core::{
    Project, bake_mesh, export_brush_project, open_brush_recipes, open_project, save_project,
    sdf::ColorBlendMode::{Continuous, Legacy},
};

#[test]
fn new_documents_use_continuous_colors_and_legacy_files_stay_compatible() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("joins.oxyshape");
    let mut project = Project::new_document();
    assert_eq!(project.color_blend_mode, Continuous);
    save_project(&project, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), project);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("\"version\": 24"));
    for invalid in [
        saved.replace("\"version\": 24", "\"version\": 1"),
        saved.replace("continuous", "unknown"),
        saved.replace("continuous", "legacy"),
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(open_project(&path).is_err());
    }

    project.color_blend_mode = Legacy;
    save_project(&project, &path).unwrap();
    let old = fs::read_to_string(&path).unwrap();
    assert!(old.contains("\"version\": 1") && !old.contains("color_blend_mode"));
    let mut reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    reopened.color_blend_mode = Continuous;
    save_project(&reopened, &path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
}

#[test]
fn brush_color_fixtures_switch_appearance_without_changing_the_nested_stack() {
    let load = |file: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(file);
        let input = open_brush_recipes(&path).unwrap().remove(0);
        assert!(!input.diverged);
        input.project
    };
    let mut project = load("boolean-colors-legacy-v29.oxb");
    let continuous = load("boolean-colors-continuous-v32.oxb");
    assert_eq!(project.color_blend_mode, Legacy);
    assert_eq!(continuous.color_blend_mode, Continuous);
    let old = bake_mesh(&project).unwrap();
    project.color_blend_mode = Continuous;
    assert_eq!(project, continuous);
    let new = bake_mesh(&continuous).unwrap();
    assert!(old.positions == new.positions && old.triangles == new.triangles);
    assert!(old.normals == new.normals && old.color != new.color);
    // Both fixtures include an opaque gold mask over the left sphere.
    let mask = project.recipe().styles.shapes[3];
    assert!(mask.paint_only);
    let gold = glam::Vec3::from_array(mask.color.unwrap().map(|c| f32::from(c) / 255.0));
    assert!(
        old.color
            .iter()
            .zip(&new.color)
            .any(|(&a, &b)| a.abs_diff_eq(gold, 0.001) && a == b)
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("joins.oxyshape");
    for (mode, passes, version) in [
        (Continuous, 0, 24),
        (Continuous, 2, 24),
        (Legacy, 2, 23),
        (Legacy, 0, 21),
    ] {
        project.color_blend_mode = mode;
        project.smooth_passes = passes;
        save_project(&project, &path).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains(&format!("\"version\": {version}"))
        );
        let reopened = open_project(&path).unwrap();
        assert_eq!(reopened, project);
        let brush = dir.path().join(format!("{mode:?}-{passes}.oxb"));
        export_brush_project(&reopened, &brush, "Color joins").unwrap();
        let returned = open_brush_recipes(&brush).unwrap().remove(0);
        assert!(!returned.diverged);
        assert_eq!(returned.project, project);
        let data = oxy_doc::format::load(&brush).unwrap();
        let model = data.pieces[0].sdf_model.as_ref().unwrap();
        let baked = bake_mesh(&project).unwrap();
        assert!(model.matches(&baked) && model.matches_baked_colors(&baked));
    }
}
