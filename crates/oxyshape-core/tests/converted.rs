use std::{fs, path::Path, sync::Arc};

use glam::Vec3;
use oxy_doc::{Piece, Scene, sdf::SdfModel};
use oxy_mesh::{Mesh, primitives::cube};
use oxyshape_core::{
    MeshBase, Project, Row, bake_glb, export_brush_project, open_brush_recipes, open_project,
    sampled_preview, save_project,
    sdf::{BrushOperation, BrushStroke, MeshSource, Operation, Primitive, Shape},
};

fn base(divisions: u32) -> MeshBase {
    let mesh = cube(divisions, 2.0);
    let positions = mesh.positions.iter().map(|p| *p + Vec3::X * 3.0).collect();
    MeshBase(Arc::new(
        MeshSource::new(positions, mesh.triangles.clone()).unwrap(),
    ))
}

// Use the OxyBrush writer and contourer independently of OxyShape's exporter.
fn brush_file(path: &Path, with_strokes: bool) {
    let source = base(2).0;
    let strokes = if with_strokes {
        let path = (-3..=3)
            .map(|i| Vec3::new(3., 0., i as f32 * 0.45))
            .collect();
        vec![
            BrushStroke::clear_mask(),
            BrushStroke::new(BrushOperation::Subtract, 0.32, 0., path),
        ]
    } else {
        Vec::new()
    };
    let mesh = oxy_vdb::model::bake_mesh(Some(&source), &[], &strokes, 48, false)
        .unwrap()
        .unwrap();
    let mut model = SdfModel::new(vec![], 48, &mesh);
    model.source = Some(source);
    model.brush_strokes = strokes;
    let mut piece = Piece::new("Block", mesh);
    piece.sdf_model = Some(Box::new(model));
    oxy_doc::format::save(&Scene::new(piece).to_data(), path).unwrap();
}

fn check_cut(mesh: &Mesh) {
    let front = |x| mesh.raycast(Vec3::new(x, 0., 3.), Vec3::NEG_Z);
    assert!(front(3.).is_none());
    assert!((front(3.7).unwrap().point.z - 1.).abs() < 0.06);
    assert!(front(0.).is_none());
}

#[test]
fn converted_source_survives_cut_preview_bake_and_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("converted.oxb");
    brush_file(&path, false);
    let original = fs::read(&path).unwrap();
    let imported = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!imported.diverged);
    let mut project = imported.project;
    assert!(project.rows.is_empty() && !project.is_empty());
    assert_eq!(project.recipe().bounds().center(), Vec3::X * 3.);
    assert_eq!(project.source, Some(base(2)));

    let glb = dir.path().join("block.glb");
    bake_glb(&project, &glb, "Block").unwrap();
    let uncut = oxy_io::import_pieces(&glb).unwrap().remove(0).1;
    assert!(uncut.raycast(Vec3::new(3., 0., 3.), Vec3::NEG_Z).is_some());
    let bare = dir.path().join("bare.oxb");
    export_brush_project(&project, &bare, "Base").unwrap();
    assert_eq!(open_brush_recipes(&bare).unwrap()[0].project, project);

    project
        .add(
            Primitive::new(
                Shape::Cylinder {
                    radius: 0.38,
                    height: 3.,
                    degrees: Vec3::X * 90.,
                },
                Vec3::X * 3.,
                Operation::Subtract,
            ),
            None,
        )
        .unwrap();
    let Row::Shape { style, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    style.color = Some([210, 50, 20]);
    let native = dir.path().join("bored.oxyshape");
    save_project(&project, &native).unwrap();
    let reopened = open_project(&native).unwrap();
    assert_eq!(project, reopened);
    let preview = sampled_preview(&reopened).unwrap().unwrap();
    check_cut(&preview);
    assert!(preview.is_painted());
    let inspected = oxyshape_core::bake_mesh(&reopened).unwrap();
    check_cut(&inspected);
    assert!(inspected.is_painted());
    let triangles = bake_glb(&reopened, &glb, "Block").unwrap();
    assert_eq!(inspected.triangle_count(), triangles);
    let baked = oxy_io::import_pieces(&glb).unwrap().remove(0).1;
    check_cut(&baked);
    assert!(baked.is_painted());
    let edited = dir.path().join("edited.oxb");
    export_brush_project(&reopened, &edited, "Edited").unwrap();
    let returned = open_brush_recipes(&edited).unwrap().remove(0);
    assert!(!returned.diverged);
    assert_eq!(project, returned.project);
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn large_source_is_embedded_only_in_v15_and_validated_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("source.oxyshape");
    let project = Project {
        source: Some(base(32)),
        ..Project::default()
    };
    save_project(&project, &file).unwrap();
    assert!(file.metadata().unwrap().len() > 128 * 1024);
    assert_eq!(open_project(&file).unwrap(), project);
    let mut small = Project {
        source: Some(base(1)),
        ..Project::default()
    };
    save_project(&small, &file).unwrap();
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(data["version"], 15);
    data["version"] = 14.into();
    fs::write(&file, data.to_string()).unwrap();
    assert!(open_project(&file).unwrap_err().contains("version 15"));
    data["version"] = 15.into();
    data["project"]["source"]["triangles"][0][0] = 999.into();
    fs::write(&file, data.to_string()).unwrap();
    assert!(open_project(&file).is_err());
    small.source = None;
    save_project(&small, &file).unwrap();
    let legacy = fs::read_to_string(&file).unwrap();
    assert!(legacy.contains("\"version\": 1,") && !legacy.contains("source"));
}

#[test]
fn converted_mesh_replays_saved_carve_and_preserves_both_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("strokes.oxb");
    brush_file(&path, true);
    let imported = open_brush_recipes(&path).unwrap().remove(0);
    assert!(!imported.diverged);
    let project = imported.project;
    assert_eq!(project.source, Some(base(2)));
    assert_eq!(project.brush_strokes.as_slice().len(), 2);
    let saved = dir.path().join("strokes.oxyshape");
    save_project(&project, &saved).unwrap();
    let reopened = open_project(&saved).unwrap();
    assert_eq!(reopened, project);
    check_cut(&sampled_preview(&reopened).unwrap().unwrap());
    let copy = dir.path().join("copy.oxb");
    export_brush_project(&reopened, &copy, "Volume").unwrap();
    assert_eq!(open_brush_recipes(&copy).unwrap()[0].project, project);
}

#[test]
fn array_on_a_converted_mesh_keeps_the_stroke_history_once() {
    use oxyshape_core::{ArraySpace, LinearArray, SampledPreviewCache};
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("carve.oxb");
    brush_file(&source, true);
    let mut project = open_brush_recipes(&source).unwrap().remove(0).project;
    let cutter = Primitive::new(
        Shape::Sphere { radius: 0.33 },
        Vec3::new(2.5, 0.8, 0.8),
        Operation::Subtract,
    )
    .with_array(LinearArray {
        enabled: true,
        count: 3,
        spacing: Vec3::X * 0.5,
        space: ArraySpace::World,
    });
    project.add(cutter, None).unwrap();
    let mut cache = SampledPreviewCache::default();
    cache.render(&project).unwrap().unwrap();
    project
        .array_mut(0, None)
        .unwrap()
        .as_mut()
        .unwrap()
        .spacing
        .x = 0.42;
    let preview = cache.render(&project).unwrap().unwrap();
    let output = dir.path().join("edited.oxb");
    export_brush_project(&project, &output, "Carve").unwrap();
    let imported = open_brush_recipes(&output).unwrap().remove(0);
    assert!(!imported.diverged);
    assert_eq!(imported.project, project);
    assert_eq!(imported.project.rows.len(), 1);
    assert_eq!(imported.project.brush_strokes.as_slice().len(), 2);
    let scene = oxy_doc::format::load(&output).unwrap();
    let saved = scene.pieces[0].sdf_model.as_ref().unwrap();
    assert!(saved.matches(&preview));
    let copies = sampled_preview(&project.independent_copy().unwrap())
        .unwrap()
        .unwrap();
    assert!(saved.matches(&copies));
}
