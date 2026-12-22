use image::{Rgba, RgbaImage};
use oxyshape_core::{
    Project, Reference, ReferenceImage, StandardView::*, bake_glb, export_brush_project,
    open_brush_recipes, open_project, save_project,
};
use std::fs;

fn guide() -> Reference {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-name.png");
    let mut pixels = RgbaImage::from_pixel(8, 4, Rgba([20, 30, 40, 127]));
    pixels.put_pixel(7, 3, Rgba([111, 222, 55, 255]));
    pixels.save(&path).unwrap();
    let image = ReferenceImage::open(&path).unwrap();
    assert_eq!(image.rgba(), pixels.as_raw());
    Reference {
        image,
        center: [-1.2, 3.4],
        width: 7.8,
        opacity: 0.37,
        locked: true,
        visible: false,
    }
}

#[test]
fn embedded_references_survive_source_removal_and_only_require_v19_while_present() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.oxyshape");
    let mut p = Project::default();
    save_project(&p, &path).unwrap();
    let original = fs::read(&path).unwrap();
    p.references.insert(Front, guide());
    p.references.insert(
        Top,
        Reference {
            visible: true,
            center: [2., -1.],
            ..guide()
        },
    );
    save_project(&p, &path).unwrap();
    let json = fs::read_to_string(&path).unwrap();
    assert!(!json.contains("private-name"));
    let mut file: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(file["version"], 19);
    let mut reopened = open_project(&path).unwrap();
    assert_eq!(reopened, p);
    reopened.references.clear();
    save_project(&reopened, &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
    let reference = p.references.get_mut(&Front).unwrap();
    reference.width = 0.;
    assert!(save_project(&p, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    for (field, value) in [
        ("opacity", serde_json::json!(1.1)),
        ("image", serde_json::json!("aW52YWxpZA==")),
        ("width", serde_json::json!(-1.0)),
    ] {
        let mut invalid = file.clone();
        invalid["project"]["references"]["front"][field] = value;
        fs::write(&path, invalid.to_string()).unwrap();
        assert!(open_project(&path).is_err());
    }
    fs::write(&path, json.replace("\"top\":", "\"front\":")).unwrap();
    assert!(
        open_project(&path)
            .unwrap_err()
            .contains("Duplicate reference view")
    );
    file["version"] = 1.into();
    fs::write(&path, file.to_string()).unwrap();
    assert!(open_project(&path).is_err());
    file["version"] = 19.into();
    file["project"]["references"] = serde_json::json!({});
    fs::write(&path, file.to_string()).unwrap();
    assert!(open_project(&path).is_err());
}

#[test]
fn references_are_absent_from_bakes_and_editable_exchange() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project {
        bake_resolution: 32,
        ..Project::default()
    };
    let baseline = p.clone();
    p.references.insert(
        Right,
        Reference {
            visible: true,
            ..guide()
        },
    );
    let oxb = dir.path().join("copy.oxb");
    export_brush_project(&p, &oxb, "Guide").unwrap();
    let copy = open_brush_recipes(&oxb).unwrap().remove(0);
    assert_eq!(copy.project, baseline);
    let mesh = |p: &Project, name: &str| {
        let path = dir.path().join(name);
        bake_glb(p, &path, "Guide").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&path).unwrap().remove(0);
        let mut faces: Vec<_> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|v| mesh.positions[v as usize].to_array().map(f32::to_bits)))
            .collect();
        faces.sort_unstable();
        faces
    };
    assert!(mesh(&p, "with.glb") == mesh(&baseline, "without.glb"));
}

#[test]
fn rejects_bad_input_and_resizes_jpeg_proportionally() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("image.jpg");
    fs::write(&path, b"not a picture").unwrap();
    assert!(ReferenceImage::open(&path).is_err());
    fs::File::create(&path)
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    assert!(ReferenceImage::open(&path).is_err());
    image::RgbImage::new(4096, 64).save(&path).unwrap();
    assert_eq!(ReferenceImage::open(&path).unwrap().size(), [2048, 32]);
}
