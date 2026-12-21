use std::fs;

use glam::Vec3;
use oxy_doc::{Piece, Scene, sdf::SdfModel};
use oxyshape_core::{
    Project, Row, VolumeStrokes, bake_glb, export_brush_project, open_brush_recipes, open_project,
    sampled_preview, save_project,
    sdf::{
        BrushOperation as Op, BrushStroke as Stroke, ChiselProfile, MAX_BRUSH_POINTS,
        MAX_BRUSH_STROKES, MAX_STROKE_POINTS, Operation, Primitive, Shape,
    },
};

fn chisel(profile: ChiselProfile) -> Stroke {
    Stroke {
        operation: Op::Chisel(profile),
        radius: 0.17,
        amount: 0.45,
        points: vec![Vec3::new(0., 0., 0.825), Vec3::new(0.2, 0., 0.825)],
        normals: vec![Vec3::Z, Vec3::new(0.1, 0., 1.).normalize()],
    }
}

#[test]
fn all_stroke_kinds_survive_shape_edits_and_both_formats_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let dab = |op, amount| Stroke::new(op, 0.24, amount, vec![Vec3::new(-0.3, 0., 0.82)]);
    let strokes = vec![
        dab(Op::PaintMask, 0.),
        dab(Op::Subtract, 0.12),
        dab(Op::EraseMask, 0.),
        Stroke::clear_mask(),
        dab(Op::Add, 0.15),
        dab(Op::Smooth, 0.42),
        dab(Op::DepthCarve, 0.45),
        dab(Op::HeightAdd, 0.3),
        chisel(ChiselProfile::Flat),
        chisel(ChiselProfile::VGroove),
        Stroke::new(Op::Grab, 0.4, 0., vec![Vec3::Y * 0.68, Vec3::Y * 0.78]),
        Stroke::new(Op::AddClay, 0.25, 0., vec![Vec3::new(0.6, 0.75, 0.)]),
    ];
    let mut project = Project {
        brush_strokes: VolumeStrokes::new(strokes.clone()).unwrap(),
        bake_resolution: 48,
        ..Project::default()
    };
    let Row::Shape { style, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    style.color = Some([45, 182, 175]);
    let path = dir.path().join("volume.oxyshape");
    save_project(&project, &path).unwrap();
    let mut reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    let Row::Shape { primitive, .. } = &mut reopened.rows[1] else {
        unreachable!()
    };
    primitive.center.x += 0.2;
    let file = dir.path().join("edited.oxb");
    export_brush_project(&reopened, &file, "Panel").unwrap();
    let scene = oxy_doc::format::load(&file).unwrap();
    let model = scene.pieces[0].sdf_model.as_ref().unwrap();
    assert_eq!(model.brush_strokes, strokes);
    let imported = open_brush_recipes(&file).unwrap().remove(0);
    assert!(!imported.diverged);
    assert_eq!(imported.project, reopened);
}

#[test]
fn stroke_only_piece_frames_samples_and_exports_without_a_seed_shape() {
    let dir = tempfile::tempdir().unwrap();
    let center = Vec3::X * 4.;
    let strokes = vec![Stroke::new(Op::Add, 0.65, 0., vec![center])];
    let mesh = oxy_vdb::model::bake_mesh(None, &[], &strokes, 48, false)
        .unwrap()
        .unwrap();
    let mut model = SdfModel::new(vec![], 48, &mesh);
    model.brush_strokes = strokes;
    let mut piece = Piece::new("Dab", mesh);
    piece.sdf_model = Some(Box::new(model));
    let file = dir.path().join("original.oxb");
    oxy_doc::format::save(&Scene::new(piece).to_data(), &file).unwrap();
    let original = fs::read(&file).unwrap();
    let mut project = open_brush_recipes(&file).unwrap().remove(0).project;
    assert!(project.requires_sampling() && !project.is_empty());
    assert_eq!(project.shape_count(), 0);
    assert!(project.recipe().bounds().center().abs_diff_eq(center, 1e-5));
    let copy = dir.path().join("copy.oxb");
    export_brush_project(&project, &copy, "Copy").unwrap();
    assert_eq!(open_brush_recipes(&copy).unwrap()[0].project, project);

    // Shape edits precede the saved stroke rather than replacing or moving it.
    project
        .add(
            Primitive::new(Shape::Sphere { radius: 0.42 }, Vec3::X * 2., Operation::Add),
            None,
        )
        .unwrap();
    let glb = dir.path().join("two.glb");
    bake_glb(&project, &glb, "Two").unwrap();
    for mesh in [
        sampled_preview(&project).unwrap().unwrap(),
        oxy_io::import_pieces(&glb).unwrap().remove(0).1,
    ] {
        let hit = |x| {
            mesh.raycast(Vec3::new(x, 0., 3.), Vec3::NEG_Z)
                .map(|h| h.point.z)
        };
        assert!((hit(4.).unwrap() - 0.65).abs() < 0.04);
        assert!((hit(2.).unwrap() - 0.42).abs() < 0.04);
        assert!(hit(3.).is_none());
    }
    assert_eq!(fs::read(&file).unwrap(), original);
}

#[test]
fn stroke_history_checks_version_limits_and_chisel_normals() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("large.oxyshape");
    let mut stroke = chisel(ChiselProfile::Flat);
    stroke.points.resize(MAX_STROKE_POINTS, stroke.points[1]);
    stroke.normals.resize(MAX_STROKE_POINTS, stroke.normals[1]);
    let history = vec![stroke.clone(); MAX_BRUSH_POINTS / MAX_STROKE_POINTS];
    let project = Project {
        brush_strokes: VolumeStrokes::new(history.clone()).unwrap(),
        ..Project::default()
    };
    save_project(&project, &file).unwrap();
    assert!(file.metadata().unwrap().len() > 128 * 1024);
    assert_eq!(open_project(&file).unwrap(), project);
    let mut too_many = history;
    too_many.push(stroke);
    assert!(VolumeStrokes::new(too_many).is_err());
    assert!(VolumeStrokes::new(vec![Stroke::clear_mask(); MAX_BRUSH_STROKES + 1]).is_err());
    let mut small = project;
    small.brush_strokes = VolumeStrokes::new(vec![chisel(ChiselProfile::Flat)]).unwrap();
    save_project(&small, &file).unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(json["version"], 16);
    json["version"] = 14.into();
    fs::write(&file, json.to_string()).unwrap();
    assert!(open_project(&file).unwrap_err().contains("version 16"));
    json["version"] = 16.into();
    json["project"]["brush_strokes"][0]["normals"] = serde_json::json!([]);
    fs::write(&file, json.to_string()).unwrap();
    assert!(open_project(&file).is_err());
}
