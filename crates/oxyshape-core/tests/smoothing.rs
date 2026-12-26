use std::{fs, path::Path};

use oxyshape_core::{
    Project, bake_mesh, export_brush_project, open_brush_recipes, open_project, save_project,
    sdf::BakeOptions,
};

#[test]
fn smoothing_is_optional_bounded_and_versioned() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plate.oxyshape");
    let mut project = Project::default();
    save_project(&project, &path).unwrap();
    let legacy = fs::read_to_string(&path).unwrap();
    assert!(legacy.contains("\"version\": 1") && !legacy.contains("smooth_passes"));
    assert_eq!(open_project(&path).unwrap().smooth_passes, 0);
    for passes in 1..=BakeOptions::MAX_SMOOTH_PASSES {
        project.smooth_passes = passes;
        save_project(&project, &path).unwrap();
        assert_eq!(open_project(&path).unwrap(), project);
    }
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("\"version\": 23"));
    project.smooth_passes = 5;
    assert!(bake_mesh(&project).is_err());
    assert!(save_project(&project, &path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    for invalid in [
        saved.replace("\"version\": 23", "\"version\": 1"),
        saved.replace("\"smooth_passes\": 4", "\"smooth_passes\": 5"),
        saved.replace("\"smooth_passes\": 4", "\"smooth_passes\": 0"),
        legacy.replace("\"version\": 1", "\"version\": 23"),
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(open_project(&path).is_err());
    }
    project.smooth_passes = 0;
    save_project(&project, &path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), legacy);
}

#[test]
fn brush_v31_preserves_passes_and_embeds_the_colored_smoothed_surface() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/smoothing-v31.oxb");
    let input = open_brush_recipes(&fixture).unwrap().remove(0);
    assert!(!input.diverged);
    let mut project = input.project;
    assert_eq!(project.smooth_passes, 2);
    let smoothed = bake_mesh(&project).unwrap();
    assert!(smoothed.is_painted());
    project.smooth_passes = 0;
    let raw = bake_mesh(&project).unwrap();
    assert!(raw.triangles == smoothed.triangles);
    assert!(raw.positions != smoothed.positions);
    let recipe = project.recipe();
    let original = oxy_vdb::model::bake_colored_stack(
        recipe.stack(),
        recipe.mirrors,
        &recipe.styles,
        project.bake_resolution,
        project.adaptive_detail,
    )
    .unwrap()
    .unwrap();
    assert!(raw.positions == original.positions && raw.triangles == original.triangles);
    assert!(raw.color == original.color);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plate.oxyshape");
    for passes in [2, 4, 0] {
        project.smooth_passes = passes;
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(reopened, project);
        let brush = dir.path().join(format!("plate-{passes}.oxb"));
        export_brush_project(&reopened, &brush, "Plate").unwrap();
        let returned = open_brush_recipes(&brush).unwrap().remove(0);
        assert!(!returned.diverged);
        assert_eq!(returned.project, project);
        let data = oxy_doc::format::load(&brush).unwrap();
        let model = data.pieces[0].sdf_model.as_ref().unwrap();
        let expected = bake_mesh(&project).unwrap();
        assert_eq!(model.bake_options.smooth_passes, passes);
        assert!(model.matches(&expected) && model.matches_baked_colors(&expected));
    }
}
