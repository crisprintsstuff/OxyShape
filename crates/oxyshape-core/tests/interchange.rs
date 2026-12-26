use glam::Vec3;
use oxy_doc::{Piece, Scene, sdf::SdfModel};
use oxyshape_core::sdf::{Operation, Primitive, Shape};
use oxyshape_core::{
    Project, Row, bake_glb, export_brush_project, open_brush_recipes, open_project, save_project,
};

fn grouped_project() -> Project {
    let mut project = Project {
        bake_resolution: 48,
        ..Project::default()
    };
    assert!(project.group_with_next(0));
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        panic!("expected group");
    };
    group.center = Vec3::new(1.8, -0.3, 0.45);
    group.degrees = Vec3::new(10.0, 20.0, -30.0);
    group.scale = 1.25;
    members[1].primitive_mut().unwrap().blend = 0.06;
    project
        .add(
            Primitive::new(
                Shape::Capsule {
                    radius: 0.4,
                    length: 3.2,
                    degrees: Vec3::new(0.0, 0.0, 18.0),
                },
                Vec3::new(1.25, 0.0, 0.0),
                Operation::Intersect,
            ),
            None,
        )
        .unwrap();
    project
}

#[test]
fn saves_grouped_recipe_and_hands_off_the_same_geometry_to_oxybrush() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("test.oxyshape");
    let glb = temp.path().join("test.glb");
    let project = grouped_project();
    save_project(&Project::default(), &path).unwrap();
    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);

    let recipe = project.recipe();
    let mesh = oxy_vdb::model::bake_stack(
        None,
        recipe.stack(),
        &[],
        project.bake_resolution,
        project.adaptive_detail,
    )
    .unwrap()
    .unwrap();
    let count = bake_glb(&reopened, &glb, "Test SDF").unwrap();
    let mut pieces = oxy_io::import_pieces(&glb).unwrap();
    assert_eq!(pieces.len(), 1);
    let (name, imported) = pieces.pop().unwrap();
    assert_eq!(name, "Test SDF");
    assert_eq!(imported.triangle_count(), count);
    assert_eq!(imported.triangle_count(), mesh.triangle_count());
    let bounds = imported.bounds();
    assert!(bounds.min.abs_diff_eq(mesh.bounds().min, 1e-5));
    assert!(bounds.max.abs_diff_eq(mesh.bounds().max, 1e-5));

    let mut brush = Scene::empty();
    brush.pieces.push(Piece::new("Original", mesh));
    brush.pieces.push(Piece::new(name, imported));
    let path = temp.path().join("brush.oxb");
    oxy_doc::format::save(&brush.to_data(), &path).unwrap();
    let opened = Scene::from_data(oxy_doc::format::load(&path).unwrap()).unwrap();
    assert_eq!(opened.pieces.len(), 2);
    assert_eq!(opened.pieces[1].name, "Test SDF");
    assert_eq!(opened.pieces[1].mesh.triangle_count(), count);
}

#[test]
fn imports_analytic_beta_recipe_without_altering_source() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("beta.oxb");
    let project = grouped_project();
    let recipe = project.recipe();
    let mesh = oxy_vdb::model::bake_stack(
        None,
        recipe.stack(),
        &[],
        project.bake_resolution,
        project.adaptive_detail,
    )
    .unwrap()
    .unwrap();
    let mut model = SdfModel::new(recipe.primitives, project.bake_resolution, &mesh);
    model.groups = recipe.groups;
    let mut piece = Piece::new("Beta SDF", mesh);
    piece.sdf_model = Some(Box::new(model));
    oxy_doc::format::save(&Scene::new(piece).to_data(), &source).unwrap();
    let before = std::fs::read(&source).unwrap();

    let recipes = open_brush_recipes(&source).unwrap();
    assert_eq!(recipes.len(), 1);
    assert_eq!(recipes[0].name, "Beta SDF");
    assert_eq!(recipes[0].project, project);
    assert!(!recipes[0].diverged);
    assert_eq!(std::fs::read(source).unwrap(), before);
}

#[test]
fn invalid_projects_and_empty_bakes_leave_existing_files_intact() {
    let temp = tempfile::tempdir().unwrap();
    let project_path = temp.path().join("saved.oxyshape");
    let mesh_path = temp.path().join("saved.glb");
    let mut project = Project::default();
    save_project(&project, &project_path).unwrap();
    let saved = std::fs::read(&project_path).unwrap();
    project.bake_resolution = 0;
    assert!(save_project(&project, &project_path).is_err());
    assert_eq!(std::fs::read(&project_path).unwrap(), saved);

    project.bake_resolution = 32;
    project.rows.clear();
    std::fs::write(&mesh_path, b"existing file").unwrap();
    assert!(bake_glb(&project, &mesh_path, "Empty").is_err());
    assert_eq!(std::fs::read(&mesh_path).unwrap(), b"existing file");

    std::fs::write(&project_path, b"{\"version\":25}").unwrap();
    assert!(
        open_project(&project_path)
            .unwrap_err()
            .contains("version 25")
    );
}

#[test]
fn mirrored_intersection_reopens_and_bakes_both_sides_on_each_axis() {
    use oxyshape_core::MirrorPlane;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("intersection.oxyshape");
    let glb = temp.path().join("intersection.glb");
    for (plane, axis, ray) in [
        (MirrorPlane::X, Vec3::X, Vec3::Z),
        (MirrorPlane::Y, Vec3::Y, Vec3::Z),
        (MirrorPlane::Z, Vec3::Z, Vec3::Y),
    ] {
        let project = Project {
            rows: vec![
                Row::Shape {
                    name: None,
                    primitive: Primitive::new(
                        Shape::Sphere { radius: 1.3 },
                        Vec3::ZERO,
                        Operation::Add,
                    ),
                    array: None,
                    mirror: None,
                    style: Default::default(),
                },
                Row::Shape {
                    name: None,
                    primitive: Primitive {
                        blend: 0.05,
                        ..Primitive::new(
                            Shape::Sphere { radius: 0.37 },
                            axis * 0.63,
                            Operation::Intersect,
                        )
                    },
                    array: None,
                    mirror: Some(plane),
                    style: Default::default(),
                },
            ],
            bake_resolution: 64,
            source: None,
            references: Default::default(),
            brush_strokes: Default::default(),
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: Default::default(),
        };
        save_project(&project, &path).unwrap();
        assert_eq!(project, open_project(&path).unwrap());
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("\"version\": 2")
        );
        let count = bake_glb(&open_project(&path).unwrap(), &glb, "Mirror").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        assert_eq!(mesh.triangle_count(), count);
        for side in [-1.0, 1.0] {
            assert!(
                mesh.raycast(axis * (side * 0.63) + ray * 2.0, -ray)
                    .is_some()
            );
        }
        assert!(mesh.raycast(ray * 2.0, -ray).is_none());
    }
}

#[test]
fn mirror_of_a_transformed_group_preserves_the_cut_in_both_copies() {
    use oxyshape_core::MirrorPlane;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("group.oxyshape");
    let glb = temp.path().join("group.glb");
    let mut project = Project {
        bake_resolution: 80,
        ..Project::default()
    };
    assert!(project.group_with_next(0));
    let Row::Group {
        group,
        members,
        mirror,
        ..
    } = &mut project.rows[0]
    else {
        panic!("expected group");
    };
    group.center = Vec3::X * 1.4;
    group.degrees = Vec3::Y * 23.0;
    group.scale = 0.9;
    *mirror = Some(MirrorPlane::X);
    // A disabled child keeps its authoring settings through the file round trip.
    let cutter = members[1].clone();
    members.push(Row::Shape {
        name: None,
        primitive: Primitive {
            enabled: false,
            ..*cutter.primitive().unwrap()
        },
        array: None,
        mirror: Some(MirrorPlane::Z),
        style: Default::default(),
    });
    let hole = group.to_world(cutter.primitive().unwrap().center);
    let wall = group.to_world(Vec3::new(-0.52, 0.0, 0.0));
    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(project, reopened);
    bake_glb(&reopened, &glb, "Mirrored group").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    for sign in [1.0, -1.0] {
        let mirror = Vec3::new(sign, 1.0, 1.0);
        assert!(
            mesh.raycast(hole * mirror + Vec3::Y * 2.0, Vec3::NEG_Y)
                .is_none()
        );
        assert!(
            mesh.raycast(wall * mirror + Vec3::Y * 2.0, Vec3::NEG_Y)
                .is_some()
        );
    }
    assert!(mesh.bounds().min.x < -2.0 && mesh.bounds().max.x > 2.0);
}

#[test]
fn tapered_cylinders_keep_their_profile_after_save_and_glb_export() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("taper.oxyshape");
    let glb = temp.path().join("taper.glb");
    for (bottom_radius, top_radius) in [(0.72, 0.0), (0.0, 0.72), (0.72, 0.28)] {
        let project = Project {
            rows: vec![Row::Shape {
                name: None,
                primitive: Primitive::new(
                    Shape::TaperedCylinder {
                        bottom_radius,
                        top_radius,
                        height: 2.0,
                        degrees: Vec3::ZERO,
                    },
                    Vec3::ZERO,
                    Operation::Add,
                ),
                array: None,
                mirror: None,
                style: Default::default(),
            }],
            bake_resolution: 80,
            source: None,
            references: Default::default(),
            brush_strokes: Default::default(),
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: Default::default(),
        };
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(project, reopened);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("\"version\": 3")
        );
        let count = bake_glb(&reopened, &glb, "Taper").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        assert_eq!(mesh.triangle_count(), count);
        let bounds = mesh.bounds();
        assert!((bounds.min.y + 1.0).abs() < 0.03 && (bounds.max.y - 1.0).abs() < 0.03);
        for y in [-0.5, 0.5] {
            let hit = mesh.raycast(Vec3::new(2.0, y, 0.0), Vec3::NEG_X).unwrap();
            let expected_radius = bottom_radius + (top_radius - bottom_radius) * (y + 1.0) * 0.5;
            assert!(
                (hit.point.x - expected_radius).abs() < 0.02,
                "profile at {y}"
            );
        }
        assert!(!oxy_mesh::topo::inspect_import(&mesh).has_findings());
    }
}

#[test]
fn fillets_and_chamfers_keep_distinct_edge_profiles_after_reopening_and_baking() {
    use oxyshape_core::sdf::EdgeProfile;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("edges.oxyshape");
    let glb = temp.path().join("edges.glb");
    let width = 0.2;
    let size = Vec3::splat(1.4);
    let diag = Vec3::new(1.0, 0.0, 1.0);
    let cylinder_sample = Vec3::new(2.0, 0.65, 0.0);
    for (shape, origin, ray, expected_x) in [
        (
            Shape::RoundedBox {
                size,
                rounding: width,
                degrees: Vec3::ZERO,
            },
            diag * 2.0,
            -diag.normalize(),
            0.7 - width + width * std::f32::consts::FRAC_1_SQRT_2,
        ),
        (
            Shape::ChamferedBox {
                size,
                width,
                degrees: Vec3::ZERO,
            },
            diag * 2.0,
            -diag.normalize(),
            0.7 - width * 0.5,
        ),
        (
            Shape::ProfiledCylinder {
                radius: 0.58,
                height: 1.4,
                profile: EdgeProfile::Fillet,
                width,
                degrees: Vec3::ZERO,
            },
            cylinder_sample,
            Vec3::NEG_X,
            0.58 - width + (width * width - 0.15_f32.powi(2)).sqrt(),
        ),
        (
            Shape::ProfiledCylinder {
                radius: 0.58,
                height: 1.4,
                profile: EdgeProfile::Chamfer,
                width,
                degrees: Vec3::ZERO,
            },
            cylinder_sample,
            Vec3::NEG_X,
            0.58 - 0.15,
        ),
    ] {
        let project = Project {
            rows: vec![Row::Shape {
                name: None,
                primitive: Primitive::new(shape, Vec3::ZERO, Operation::Add),
                array: None,
                mirror: None,
                style: Default::default(),
            }],
            bake_resolution: 96,
            source: None,
            references: Default::default(),
            brush_strokes: Default::default(),
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: Default::default(),
        };
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(project, reopened);
        let raw = std::fs::read_to_string(&path).unwrap();
        let version = if matches!(shape, Shape::RoundedBox { .. }) {
            1
        } else {
            4
        };
        assert!(raw.contains(&format!("\"version\": {version}")));
        bake_glb(&reopened, &glb, "Edge sample").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        let hit = mesh.raycast(origin, ray).unwrap();
        assert!(
            (hit.point.x - expected_x).abs() < 0.009,
            "{shape:?}: {hit:?}, expected {expected_x}"
        );
        assert!(!oxy_mesh::topo::inspect_import(&mesh).has_findings());
    }
}

#[test]
fn chamfer_booleans_keep_their_flat_join_after_save_and_glb_export() {
    use oxyshape_core::sdf::{BlendProfile, Group};

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("chamfer.oxyshape");
    let glb = temp.path().join("chamfer.glb");
    let base = Primitive::new(
        Shape::Box {
            size: Vec3::new(1.8, 1.4, 1.5),
            degrees: Vec3::ZERO,
        },
        Vec3::ZERO,
        Operation::Add,
    );
    let arm = Primitive::new(
        Shape::Box {
            size: Vec3::new(0.8, 2.2, 0.9),
            degrees: Vec3::ZERO,
        },
        Vec3::ZERO,
        Operation::Add,
    );
    let blend = 0.36;
    for (operation, side, expected_y) in [
        (Operation::Add, 1.0, 0.7 + blend * 0.5),
        (Operation::Subtract, 1.0, 0.7 - blend * 0.5),
        (Operation::Intersect, -1.0, 0.7 - blend * 0.5),
    ] {
        let operand = if operation == Operation::Intersect {
            Row::Group {
                name: None,
                group: Group {
                    operation,
                    blend,
                    blend_profile: BlendProfile::Chamfer,
                    ..Group::new(0, 0, Vec3::ZERO)
                },
                members: vec![arm.into()],
                array: None,
                mirror: None,
                style: Default::default(),
            }
        } else {
            Row::Shape {
                name: None,
                primitive: Primitive {
                    operation,
                    blend,
                    blend_profile: BlendProfile::Chamfer,
                    ..arm
                },
                array: None,
                mirror: None,
                style: Default::default(),
            }
        };
        let project = Project {
            rows: vec![
                Row::Shape {
                    name: None,
                    primitive: base,
                    array: None,
                    mirror: None,
                    style: Default::default(),
                },
                operand,
            ],
            bake_resolution: 96,
            source: None,
            references: Default::default(),
            brush_strokes: Default::default(),
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: Default::default(),
        };
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(reopened, project);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("\"version\": 5")
        );

        bake_glb(&reopened, &glb, "Chamfer").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        let hit = mesh
            .raycast(Vec3::new(0.4 + side * blend * 0.5, 2.0, 0.03), Vec3::NEG_Y)
            .unwrap();
        assert!(
            (hit.point.y - expected_y).abs() < 0.015,
            "{operation:?}: {hit:?}, expected {expected_y}"
        );
        assert!(!oxy_mesh::topo::inspect_import(&mesh).has_findings());
    }
}

#[test]
fn spline_sweep_preserves_controls_and_bakes_a_continuous_solid() {
    use oxyshape_core::sdf::SplinePoints;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("sweep.oxyshape");
    let glb = temp.path().join("sweep.glb");
    let controls = SplinePoints::new(&[
        Vec3::new(-0.9, -0.3, 0.0),
        Vec3::new(-0.5, 0.4, 0.1),
        Vec3::new(0.15, 0.48, 0.2),
        Vec3::new(0.55, -0.28, 0.0),
        Vec3::new(0.9, -0.32, -0.1),
    ])
    .unwrap();
    let radius = 0.16;
    let spline = Primitive::new(
        Shape::Spline {
            controls,
            radius,
            degrees: Vec3::ZERO,
        },
        Vec3::ZERO,
        Operation::Add,
    );
    let project = Project {
        rows: vec![Row::Shape {
            name: None,
            primitive: spline,
            array: None,
            mirror: None,
            style: Default::default(),
        }],
        bake_resolution: 96,
        source: None,
        references: Default::default(),
        brush_strokes: Default::default(),
        adaptive_detail: false,
        smooth_passes: 0,
        color_blend_mode: Default::default(),
    };
    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"version\": 6")
    );

    bake_glb(&reopened, &glb, "Sweep").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    assert!(!oxy_mesh::topo::inspect_import(&mesh).has_findings());
    for point in controls.samples(radius) {
        let front = mesh.raycast(point + Vec3::Z, Vec3::NEG_Z).unwrap();
        let back = mesh.raycast(point - Vec3::Z, Vec3::Z).unwrap();
        assert!(front.point.z > point.z + 0.14 && back.point.z < point.z - 0.14);
    }
}

#[test]
fn tapered_spline_preserves_radii_in_projects_brush_recipes_and_bakes() {
    use oxyshape_core::sdf::SplinePoints;
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("taper.oxyshape");
    let glb = temp.path().join("taper.glb");
    let controls = SplinePoints::new(&[-Vec3::X, Vec3::ZERO, Vec3::X])
        .unwrap()
        .with_radii(&[0.12, 0.32, 0.18])
        .unwrap();
    let shape = Shape::Spline {
        controls,
        radius: 0.2,
        degrees: Vec3::ZERO,
    };
    let mut project = Project {
        rows: vec![Row::Shape {
            name: None,
            primitive: Primitive::new(shape, Vec3::ZERO, Operation::Add),
            array: None,
            mirror: None,
            style: Default::default(),
        }],
        bake_resolution: 64,
        source: None,
        references: Default::default(),
        brush_strokes: Default::default(),
        adaptive_detail: false,
        smooth_passes: 0,
        color_blend_mode: Default::default(),
    };
    save_project(&project, &file).unwrap();
    let reopened = open_project(&file).unwrap();
    assert_eq!(reopened, project);
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(json["version"], 13);
    for invalid in [
        serde_json::json!([0.2, 0.3]),
        serde_json::json!([0.12, 0.0, 0.18]),
        serde_json::json!([0.12, -0.1, 0.18]),
    ] {
        let mut broken = json.clone();
        broken["project"]["rows"][0]["primitive"]["shape"]["controls"]["radii"] = invalid;
        std::fs::write(&file, serde_json::to_vec(&broken).unwrap()).unwrap();
        assert!(open_project(&file).is_err());
    }
    bake_glb(&reopened, &glb, "Taper").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    assert!(!oxy_mesh::topo::inspect_import(&mesh).has_findings());
    for (x, expected) in [(-1.0, 0.12), (0.0, 0.32), (1.0, 0.18)] {
        let point = mesh
            .raycast(Vec3::new(x, 0.0, 1.0), Vec3::NEG_Z)
            .unwrap()
            .point;
        assert!((point.z - expected).abs() < 0.02, "{point:?}");
    }
    check_brush_round_trip(&reopened, mesh, &temp.path().join("taper.oxb"));

    // A disabled profile still outranks local scale and retained Push.
    project.rows.push(Project::default().rows.remove(0));
    assert!(project.group_with_next(0));
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.operation = Operation::RetainedPush { gap: 0.1 };
    members[0].primitive_mut().unwrap().enabled = false;
    members[0].primitive_mut().unwrap().local_scale.y = 1.5;
    save_project(&project, &file).unwrap();
    assert_eq!(open_project(&file).unwrap(), project);
    let mut saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved["version"], 13);
    saved["version"] = 12.into();
    std::fs::write(&file, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(open_project(&file).unwrap_err().contains("version 13"));
}

#[test]
fn color_only_operands_keep_geometry_and_export_ordered_colors_after_reopen() {
    use oxyshape_core::MirrorPlane;
    use oxyshape_core::sdf::{Group, OperandStyle};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("paint.oxyshape");
    let glb = tmp.path().join("paint.glb");
    let base = Primitive::new(
        Shape::Box {
            size: Vec3::new(2.0, 1.0, 0.8),
            degrees: Vec3::ZERO,
        },
        Vec3::ZERO,
        Operation::Add,
    );
    let red = [228, 44, 64];
    let blue = [52, 82, 232];
    let green = [53, 203, 100];
    let mut project = Project {
        rows: vec![Row::Shape {
            name: None,
            primitive: base,
            array: None,
            mirror: None,
            style: OperandStyle {
                color: Some(red),
                paint_only: false,
            },
        }],
        bake_resolution: 80,
        source: None,
        references: Default::default(),
        brush_strokes: Default::default(),
        adaptive_detail: false,
        smooth_passes: 0,
        color_blend_mode: Default::default(),
    };
    let base_bounds = project.recipe().bounds();
    bake_glb(&project, &glb, "Base").unwrap();
    let (_, baseline) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();

    let patch = Primitive::new(
        Shape::Sphere { radius: 0.30 },
        Vec3::new(0.48, 0.0, 0.4),
        Operation::Add,
    );
    project.rows.push(Row::Group {
        name: None,
        group: Group {
            blend: 0.1,
            ..Group::new(0, 0, Vec3::ZERO)
        },
        members: vec![patch.into()],
        array: None,
        mirror: Some(MirrorPlane::X),
        style: OperandStyle {
            color: Some(blue),
            paint_only: true,
        },
    });
    project.rows.push(Row::Shape {
        name: None,
        primitive: Primitive::new(Shape::Sphere { radius: 0.12 }, patch.center, Operation::Add),
        array: None,
        mirror: None,
        style: OperandStyle {
            color: Some(green),
            paint_only: true,
        },
    });

    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(reopened.recipe().bounds(), base_bounds);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("\"version\": 7"));
    std::fs::write(&path, saved.replace("\"version\": 7", "\"version\": 6")).unwrap();
    assert!(open_project(&path).is_err());

    bake_glb(&reopened, &glb, "Paint").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    assert_eq!(mesh.positions, baseline.positions);
    assert_eq!(mesh.triangles, baseline.triangles);
    assert_eq!(mesh.color.len(), mesh.positions.len());
    for (x, swatch) in [(0.0, red), (-0.48, blue), (0.48, green)] {
        let probe = Vec3::new(x, 0.0, 0.4);
        let i = mesh
            .positions
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(probe)
                    .total_cmp(&b.distance_squared(probe))
            })
            .unwrap()
            .0;
        let expected = Vec3::from_array(swatch.map(|c| f32::from(c) / 255.0));
        assert!(
            (mesh.color[i] - expected).abs().max_element() < 0.012,
            "color at {probe:?}"
        );
    }
}

#[test]
fn brush_link_preserves_world_geometry_and_isolates_each_send() {
    use oxy_io::bridge::{LinkManifest, read_obj_exact};
    use oxyshape_core::bake_brush_link;

    let project = grouped_project();
    let name = "../Coupe \"A\" / 形";
    let first = bake_brush_link(&project, name).unwrap();
    let second = bake_brush_link(&project, name).unwrap();
    let link = LinkManifest::load(&first.manifest()).unwrap();
    assert_eq!(link.app, "OxyShape");
    assert_eq!(link.objects.len(), 1);
    let object = &link.objects[0];
    assert_eq!(object.name, name);
    assert_eq!(object.obj, link.folder.join("mesh.obj"));
    assert_eq!(object.result, link.new_pieces.join("mesh.obj"));
    assert_eq!(object.matrix, glam::Mat4::IDENTITY);

    let (positions, triangles) = read_obj_exact(&object.obj).unwrap();
    let recipe = project.recipe();
    let mesh = oxy_vdb::model::bake_colored_stack(
        recipe.stack(),
        recipe.mirrors,
        &recipe.styles,
        project.bake_resolution,
        project.adaptive_detail,
    )
    .unwrap()
    .unwrap();
    assert_eq!(positions, mesh.positions);
    assert_eq!(triangles, mesh.triangles);

    // Dropping a staged link (e.g. on launch failure) cleans up only its own files.
    drop(first);
    assert!(!link.folder.exists());
    assert!(LinkManifest::load(&second.manifest()).is_ok());
}

#[test]
fn brush_link_rejects_invalid_and_empty_recipes() {
    let mut project = Project {
        bake_resolution: 0,
        ..Project::default()
    };
    assert!(oxyshape_core::bake_brush_link(&project, "Invalid").is_err());
    project.bake_resolution = 32;
    project.rows.clear();
    assert!(oxyshape_core::bake_brush_link(&project, "Empty").is_err());
}

#[test]
fn relief_round_trips_and_caps_the_exported_surface() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("relief.oxyshape");
    let glb = temp.path().join("relief.glb");
    let mut project = Project {
        bake_resolution: 96,
        ..Project::default()
    };
    // The starter cylinder crosses the rounded box's flat top at Y = 0.675.
    let Row::Shape { primitive, .. } = &mut project.rows[1] else {
        unreachable!()
    };
    primitive.operation = Operation::Emboss { height: 0.18 };
    let stamp = Primitive::new(
        Shape::Cylinder {
            radius: 0.23,
            height: 1.25,
            degrees: Vec3::ZERO,
        },
        Vec3::new(-0.4, 0.675, 0.0),
        Operation::Engrave { depth: 0.16 },
    );
    project.add(stamp, None).unwrap();
    project
        .add(
            Primitive::new(
                Shape::Sphere { radius: 0.2 },
                stamp.center + 0.27 * Vec3::Z,
                Operation::Add,
            ),
            None,
        )
        .unwrap();
    assert!(project.group_with_next(2));
    let Row::Group { group, members, .. } = &mut project.rows[2] else {
        unreachable!()
    };
    assert_eq!(group.operation, stamp.operation);
    assert_eq!(members[0].primitive().unwrap().operation, Operation::Add);
    group.scale = 0.8;
    group.degrees.y = 25.0;
    group.blend = 0.04;

    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    bake_glb(&reopened, &glb, "Relief").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    // Scaling the footprint must leave the outer group depth in model units.
    for (x, expected) in [(0.24, 0.855), (-0.4, 0.515), (0.65, 0.675)] {
        let hit = mesh.raycast(Vec3::new(x, 2.0, 0.0), Vec3::NEG_Y).unwrap();
        assert!((hit.point.y - expected).abs() < 0.02, "x={x}: {hit:?}");
    }

    check_brush_round_trip(&reopened, mesh, &temp.path().join("relief.oxb"));
}

fn check_brush_round_trip(project: &Project, mesh: oxy_mesh::Mesh, source: &std::path::Path) {
    let recipe = project.recipe();
    let mut model = SdfModel::new(recipe.primitives, project.bake_resolution, &mesh);
    model.groups = recipe.groups;
    let mut piece = Piece::new("Analytic stack", mesh);
    piece.sdf_model = Some(Box::new(model));
    oxy_doc::format::save(&Scene::new(piece).to_data(), source).unwrap();
    assert_eq!(&open_brush_recipes(source).unwrap()[0].project, project);
}

fn check_operation_version(operation: Operation, version: u32) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("stamp.oxyshape");
    let mut shape = Project::default();
    let Row::Shape { primitive, .. } = &mut shape.rows[1] else {
        unreachable!()
    };
    primitive.operation = operation;

    let mut member = shape.clone();
    assert!(member.group_with_next(0));
    let mut group_project = Project::default();
    assert!(group_project.group_with_next(0));
    let Row::Group { group, .. } = &mut group_project.rows[0] else {
        unreachable!()
    };
    group.operation = operation;

    for project in [shape, member, group_project] {
        save_project(&project, &path).unwrap();
        assert_eq!(open_project(&path).unwrap(), project);
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["version"], version);
        json["version"] = (version - 1).into();
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        assert!(
            open_project(&path)
                .unwrap_err()
                .contains(&format!("requires OxyShape project version {version}"))
        );
    }
}

#[test]
fn zero_distances_still_require_the_operation_version_on_shapes_groups_and_members() {
    check_operation_version(Operation::Engrave { depth: 0.0 }, 8);
    check_operation_version(Operation::Push { clearance: 0.0 }, 9);
    check_operation_version(Operation::Shell { thickness: 0.0 }, 10);
    check_operation_version(Operation::RetainedPush { gap: 0.0 }, 12);
}

#[test]
fn push_with_zero_clearance_matches_subtract_and_rejects_negative_edits() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("zero.oxyshape");
    let glb = temp.path().join("zero.glb");
    let mut project = Project {
        bake_resolution: 48,
        ..Project::default()
    };
    let cut_radius = |project: &Project| {
        bake_glb(project, &glb, "Cut").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        let center = project.recipe().primitives[1].center;
        mesh.raycast(center, Vec3::X)
            .unwrap()
            .point
            .distance(center)
    };
    let subtract = cut_radius(&project);
    let Row::Shape { primitive, .. } = &mut project.rows[1] else {
        unreachable!()
    };
    primitive.operation = Operation::Push { clearance: 0.0 };
    save_project(&project, &path).unwrap();
    assert!((cut_radius(&open_project(&path).unwrap()) - subtract).abs() < 0.001);

    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    json["project"]["rows"][1]["primitive"]["operation"]["push"]["clearance"] = (-0.1).into();
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(open_project(&path).is_err());
}

#[test]
fn push_keeps_clearance_in_model_units_after_transform_and_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("push.oxyshape");
    let glb = temp.path().join("push.glb");
    let mut project = Project {
        bake_resolution: 96,
        ..Project::default()
    };
    let Row::Shape { primitive, .. } = &mut project.rows[1] else {
        unreachable!()
    };
    primitive.operation = Operation::Push { clearance: 0.1 };
    let center = primitive.center;
    let cutter = Shape::Cylinder {
        radius: 0.28,
        height: 3.6,
        degrees: Vec3::ZERO,
    };
    for (z, operation) in [
        (0.0, Operation::Push { clearance: 0.1 }),
        (0.4, Operation::Add),
    ] {
        project
            .add(Primitive::new(cutter, Vec3::Z * z, operation), None)
            .unwrap();
    }
    assert!(project.group_with_next(2));
    let Row::Group { group, .. } = &mut project.rows[2] else {
        unreachable!()
    };
    group.center = Vec3::new(-0.52, 0.0, -0.15);
    group.degrees.y = 30.0;
    group.scale = 0.5;
    group.blend = 0.04;
    let axis = group.rotation() * Vec3::Z;
    let origin = group.center;

    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    bake_glb(&reopened, &glb, "Push").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    // Measure the walls from inside each hole. Only the group footprint scales.
    for (point, direction, radius) in [
        (center, Vec3::X, 0.36 + 0.1),
        (origin, -axis, 0.28 * 0.5 + 0.1),
        (origin, axis, (0.4 + 0.28) * 0.5 + 0.1),
    ] {
        let hit = mesh.raycast(point, direction).unwrap();
        assert!((hit.point.distance(point) - radius).abs() < 0.02, "{hit:?}");
    }

    check_brush_round_trip(&reopened, mesh, &temp.path().join("push.oxb"));
}

#[test]
fn retained_push_preserves_old_cuts_in_mixed_project_and_brush_recipes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("mixed.oxyshape");
    let glb = temp.path().join("mixed.glb");
    let original =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/modeling/push-v9.oxyshape");
    let mut project = open_project(&original).unwrap();
    project.bake_resolution = 64;
    let Row::Group { group, members, .. } = &mut project.rows[2] else {
        unreachable!()
    };
    group.operation = Operation::RetainedPush { gap: 0.12 };
    members[0].primitive_mut().unwrap().local_scale.y = 1.5;

    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 12);
    let rows = &mut json["project"]["rows"];
    assert_eq!(
        rows[1]["primitive"]["operation"],
        serde_json::json!({"push":{"clearance":0.12}})
    );
    assert_eq!(
        rows[2]["group"]["operation"],
        serde_json::json!({"retained_push":{"gap":0.12}})
    );

    bake_glb(&reopened, &glb, "Mixed").unwrap();
    let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
    let hit = |x, y| mesh.raycast(Vec3::new(x, y, 2.0), Vec3::NEG_Z);
    assert!(hit(-0.55, 0.0).is_none());
    assert!((hit(0.55, -0.32).unwrap().point.z - 0.75).abs() < 0.02);
    assert!(hit(0.55, -0.08).is_none());
    check_brush_round_trip(&reopened, mesh, &temp.path().join("mixed.oxb"));

    rows[2]["group"]["enabled"] = false.into();
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    let disabled = open_project(&path).unwrap();
    save_project(&disabled, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), disabled);
    json["project"]["rows"][2]["group"]["operation"]["retained_push"]["gap"] = (-0.01).into();
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(open_project(&path).is_err());
}

#[test]
fn push_keeps_insert_and_socket_colors_and_zero_gap_joins_the_solids() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("colored.oxyshape");
    let glb = temp.path().join("colored.glb");
    let mut project = Project {
        bake_resolution: 64,
        ..Project::default()
    };
    for gap in [0.10, 0.0] {
        let [
            Row::Shape { style: base, .. },
            Row::Shape {
                primitive, style, ..
            },
        ] = project.rows.as_mut_slice()
        else {
            unreachable!()
        };
        base.color = Some([255, 0, 0]);
        style.color = Some([0, 0, 255]);
        primitive.operation = Operation::RetainedPush { gap };
        primitive.blend_profile = oxyshape_core::sdf::BlendProfile::Chamfer;
        primitive.blend = 0.05;
        let center = primitive.center;
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(project, reopened);
        bake_glb(&reopened, &glb, "Insert").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        // Halfway between the cylinder (0.36) and the socket (0.46).
        let band = center + Vec3::X * 0.41;
        let from_above = mesh.raycast(band + Vec3::Y * 2.0, Vec3::NEG_Y);
        if gap == 0.0 {
            assert!((from_above.unwrap().point.y - 0.675).abs() < 0.02);
            // No internal contact surface along the equator.
            assert!((mesh.raycast(center, Vec3::X).unwrap().point.x - 0.95).abs() < 0.02);
            continue;
        }
        assert!(from_above.is_none());
        for (direction, radius, expected) in
            [(Vec3::NEG_X, 0.36, Vec3::Z), (Vec3::X, 0.46, Vec3::X)]
        {
            let point = mesh.raycast(band, direction).unwrap().point;
            assert!((point.distance(center) - radius).abs() < 0.02);
            let (i, _) = mesh
                .positions
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.distance_squared(point)
                        .total_cmp(&b.distance_squared(point))
                })
                .unwrap();
            assert!(mesh.color[i].distance(expected) < 0.012);
        }
    }
}

#[test]
fn shell_preserves_the_outside_and_hollows_the_preceding_result() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shell.oxyshape");
    let glb = temp.path().join("shell.glb");
    for (grouped, member, expected_wall) in [
        (false, None, 0.12),
        (true, None, 0.12),
        (true, Some(1), 0.12 * 1.25),
    ] {
        let mut project = Project {
            rows: Vec::new(),
            bake_resolution: 96,
            source: None,
            references: Default::default(),
            brush_strokes: Default::default(),
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: Default::default(),
        };
        let origin = Vec3::new(-0.3, 0.0, 0.15);
        let mut probes = vec![origin];
        if grouped {
            let offset = Vec3::X * 0.64;
            for center in [Vec3::ZERO, offset] {
                project
                    .add(
                        Primitive::new(Shape::Sphere { radius: 0.64 }, center, Operation::Add),
                        None,
                    )
                    .unwrap();
            }
            assert!(project.group_with_next(0));
            let Row::Group { group, .. } = &mut project.rows[0] else {
                unreachable!()
            };
            group.center = origin;
            group.scale = 1.25;
            group.degrees.y = 30.0;
            probes.push(group.to_world(offset));
        } else {
            project
                .add(
                    Primitive::new(Shape::Sphere { radius: 0.8 }, origin, Operation::Add),
                    None,
                )
                .unwrap();
        }
        // Cut off the upper half after Shell to expose both sides of the wall.
        project
            .add(
                Primitive::new(
                    Shape::Box {
                        size: Vec3::new(4.0, 2.0, 4.0),
                        degrees: Vec3::ZERO,
                    },
                    Vec3::Y,
                    Operation::Subtract,
                ),
                None,
            )
            .unwrap();
        project.insert_shell_after(0, member, 0.12).unwrap();
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(project, reopened);
        bake_glb(&reopened, &glb, "Shell").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        for center in probes {
            let outer = mesh
                .raycast(center - 2.0 * Vec3::Y, Vec3::Y)
                .unwrap()
                .point
                .y;
            let inner = mesh
                .raycast(center + 2.0 * Vec3::Y, Vec3::NEG_Y)
                .unwrap()
                .point
                .y;
            assert!((outer + 0.8).abs() < 0.02, "outside at {outer}");
            assert!(
                (inner - outer - expected_wall).abs() < 0.02,
                "wall from {outer} to {inner}"
            );
        }
        check_brush_round_trip(&reopened, mesh, &temp.path().join("shell.oxb"));
    }
}

#[test]
fn disabled_shell_member_still_requires_version_ten() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shell.oxyshape");
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    assert_eq!(
        project.insert_shell_after(0, Some(0), 0.125),
        Some((0, Some(1)))
    );
    let Row::Group { members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    members[1].primitive_mut().unwrap().enabled = false;
    assert_eq!(
        members[2].primitive().unwrap().operation,
        Operation::Subtract
    );
    save_project(&project, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), project);
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 10);
    json["version"] = 9.into();
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(
        open_project(&path)
            .unwrap_err()
            .contains("requires OxyShape project version 10")
    );
}

#[test]
fn insert_after_respects_stack_scope_and_shape_limit() {
    let mut project = Project::default();
    let sphere = Primitive::new(Shape::Sphere { radius: 0.3 }, Vec3::ZERO, Operation::Add);
    let cutter = project.rows[1].clone();
    assert_eq!(project.insert_after(sphere, 0, None), Some((1, None)));
    assert_eq!(project.rows[2], cutter);
    assert!(project.group_with_next(0));
    let mut second = sphere;
    second.center.x = 0.6;
    assert_eq!(project.insert_after(second, 0, Some(0)), Some((0, Some(1))));
    assert_eq!(project.recipe().primitives[1..3], [second, sphere]);
    assert_eq!(project.rows[1], cutter);
    let saved = project.clone();
    assert_eq!(project.insert_after(sphere, 1, Some(0)), None);
    assert_eq!(project.insert_after(sphere, 0, Some(9)), None);
    assert_eq!(project, saved);
    while project.shape_count() < oxyshape_core::sdf::MAX_SHAPES {
        project.add(sphere, None).unwrap();
    }
    let full = project.clone();
    assert_eq!(project.insert_after(sphere, 0, Some(1)), None);
    assert_eq!(project, full);
}

#[test]
fn promoted_cutter_keeps_world_transform_and_style_after_reopening() {
    use oxyshape_core::MirrorPlane;
    use oxyshape_core::sdf::BlendProfile;
    let mut project = grouped_project();
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        panic!()
    };
    let cutter = &mut members[1];
    *cutter.primitive_mut().unwrap().shape.degrees_mut().unwrap() = Vec3::new(12.0, 27.0, -4.0);
    cutter.primitive_mut().unwrap().operation = Operation::Push { clearance: 0.08 };
    cutter.primitive_mut().unwrap().blend_profile = BlendProfile::Chamfer;
    cutter.style_mut().color = Some([188, 80, 132]);
    *cutter.mirror_mut() = Some(MirrorPlane::X);
    let (world, orientation) = group.transform_shape(*cutter.primitive().unwrap());
    let mut original = cutter.clone();
    let trailing = project.rows[1].clone();
    assert_eq!(project.move_out(0, 1), Some(1));
    assert_eq!(project.rows[2], trailing);
    let Row::Shape {
        primitive,
        mirror,
        style,
        ..
    } = &project.rows[1]
    else {
        panic!()
    };
    assert_eq!(*style, *original.style_mut());
    assert_eq!(*mirror, *original.mirror_mut());
    assert_eq!(primitive.center, world.center);
    assert_eq!(primitive.operation, world.operation);
    assert_eq!(primitive.blend, world.blend);
    assert_eq!(primitive.blend_profile, BlendProfile::Chamfer);
    assert!(primitive.shape.rotation().dot(orientation).abs() > 0.99999);
    let Shape::Cylinder { radius, height, .. } = primitive.shape else {
        panic!()
    };
    assert!((radius - 0.45).abs() < 1e-6 && height == 2.5);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("promoted.oxyshape");
    save_project(&project, &path).unwrap();
    assert_eq!(project, open_project(&path).unwrap());
}

#[test]
fn move_out_is_atomic_and_removes_the_final_empty_group() {
    let mut project = grouped_project();
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        panic!()
    };
    group.scale = 2.0;
    members[1].primitive_mut().unwrap().shape = Shape::Sphere { radius: 800.0 };
    let saved = project.clone();
    assert_eq!(project.move_out(0, 1), None);
    assert_eq!(project, saved);
    project.insert_shell_after(0, Some(0), 0.12).unwrap();
    assert_eq!(project.move_out(0, 1), Some(1));
    assert_eq!(
        project.recipe().primitives[2].operation,
        Operation::Shell { thickness: 0.24 }
    );
    let Row::Group { members, .. } = &mut project.rows[0] else {
        panic!()
    };
    members.pop();
    members[0].primitive_mut().unwrap().enabled = false;
    assert_eq!(project.move_out(0, 0), Some(0));
    assert!(project.recipe().groups.is_empty());
    assert!(!project.recipe().primitives[0].enabled);
    assert!(project.valid());
}

#[test]
fn local_scale_is_optional_in_legacy_files_and_validated_even_if_disabled() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("scale.oxyshape");
    let mut project = Project::default();
    save_project(&project, &path).unwrap();
    let legacy = std::fs::read_to_string(&path).unwrap();
    assert!(legacy.contains("\"version\": 1"));
    assert!(!legacy.contains("local_scale"));
    assert_eq!(open_project(&path).unwrap(), project);

    let Row::Shape { primitive, .. } = &mut project.rows[1] else {
        unreachable!()
    };
    primitive.local_scale = Vec3::new(0.05, 1.0, 20.0);
    primitive.enabled = false;
    for grouped in [false, true] {
        if grouped {
            assert!(project.group_with_next(0));
        }
        save_project(&project, &path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"version\": 11"));
        assert_eq!(open_project(&path).unwrap(), project);
        std::fs::write(&path, raw.replace("\"version\": 11", "\"version\": 10")).unwrap();
        assert!(
            open_project(&path)
                .unwrap_err()
                .contains("requires OxyShape project version 11")
        );
        for invalid in ["0.0", "-1.0", "20.01"] {
            std::fs::write(&path, raw.replace("0.05", invalid)).unwrap();
            assert!(open_project(&path).is_err());
        }
    }
}

#[test]
fn rotated_elliptical_cutter_survives_project_brush_and_glb_round_trips() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("ellipse.oxyshape");
    let glb = temp.path().join("ellipse.glb");
    let mut project = Project {
        bake_resolution: 64,
        ..Project::default()
    };
    let Row::Shape { primitive, .. } = &mut project.rows[1] else {
        unreachable!()
    };
    primitive.center = Vec3::ZERO;
    *primitive.shape.degrees_mut().unwrap() = Vec3::Y * 15.0;
    *primitive = primitive.with_local_scale(Vec3::new(1.5, 0.8, 0.6));
    let angle = 15.0_f32;
    for grouped in [false, true] {
        let rotation = if grouped {
            project
                .add(
                    Primitive::new(Shape::Sphere { radius: 0.05 }, Vec3::ZERO, Operation::Add),
                    None,
                )
                .unwrap();
            assert!(project.group_with_next(1));
            let Row::Group { group, .. } = &mut project.rows[1] else {
                unreachable!()
            };
            group.degrees = Vec3::Y * 30.0;
            group.scale = 1.1;
            angle + 30.0
        } else {
            angle
        };
        save_project(&project, &path).unwrap();
        let reopened = open_project(&path).unwrap();
        assert_eq!(project, reopened);
        bake_glb(&reopened, &glb, "Ellipse").unwrap();
        let (_, mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        let basis = glam::Quat::from_rotation_y(rotation.to_radians());
        // At the same distance from the center only the long axis is open.
        for (axis, open) in [(Vec3::X, true), (Vec3::Z, false)] {
            let origin = Vec3::Y * 2.0 + basis * axis * 0.42;
            assert_eq!(mesh.raycast(origin, Vec3::NEG_Y).is_none(), open);
        }
        check_brush_round_trip(&reopened, mesh, &temp.path().join("ellipse.oxb"));
    }
}

#[test]
fn moving_an_ellipsoid_out_retains_its_oriented_axes() {
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.degrees = Vec3::Z * 35.0;
    group.scale = 1.25;
    let p = Primitive::new(Shape::Sphere { radius: 0.4 }, Vec3::X, Operation::Add)
        .with_local_scale(Vec3::new(1.5, 0.8, 0.6));
    *members[0].primitive_mut().unwrap() = p;
    let expected = group.to_world(p.center + Vec3::X * 0.6);
    assert_eq!(project.move_out(0, 0), Some(1));
    let Row::Shape { primitive, .. } = project.rows[1] else {
        unreachable!()
    };
    assert_eq!(primitive.local_scale, p.local_scale);
    assert!(matches!(
        primitive.shape,
        Shape::Capsule { length: 0.0, .. }
    ));
    let tip =
        primitive.center + primitive.shape.rotation() * Vec3::X * primitive.local_half_size().x;
    assert!(tip.abs_diff_eq(expected, 1e-5));
}

#[test]
fn operand_symmetry_reopens_and_imports_from_brush() {
    use oxyshape_core::{
        Axis,
        sdf::{BlendProfile, OperandSymmetry},
    };
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("copies.oxyshape");
    let mut project = Project {
        bake_resolution: 64,
        adaptive_detail: true,
        ..Project::default()
    };
    assert!(project.group_with_next(0));
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.symmetry = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 3,
    };
    group.center.x = 1.7;
    group.degrees.y = 18.;
    group.scale = 0.8;
    let cutter = members[1].primitive_mut().unwrap();
    cutter.local_scale.x = 0.85;
    cutter.blend = 0.02;
    cutter.symmetry = OperandSymmetry::Mirror {
        axis: Axis::Z,
        width: 0.09,
        profile: BlendProfile::Chamfer,
    };
    let p = Primitive::new(
        Shape::Sphere { radius: 0.26 },
        Vec3::new(0.0, 1.0, 0.0),
        Operation::Add,
    )
    .with_symmetry(OperandSymmetry::Radial {
        axis: Axis::X,
        repetitions: 4,
    });
    project.add(p, None).unwrap();
    save_project(&project, &path).unwrap();
    let reopened = open_project(&path).unwrap();
    assert_eq!(reopened, project);
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 14);
    json["version"] = 13.into();
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(open_project(&path).unwrap_err().contains("version 14"));
    let recipe = reopened.recipe();
    let oxb = temp.path().join("symmetry.oxb");
    export_brush_project(&reopened, &oxb, "Symmetry").unwrap();
    let imported = open_brush_recipes(&oxb).unwrap().pop().unwrap();
    assert_eq!(imported.project, reopened);
    assert!(!imported.diverged);
    assert_eq!(project.move_out(0, 1), Some(1));
    let Row::Shape { primitive, .. } = &project.rows[1] else {
        unreachable!()
    };
    assert_eq!(primitive.symmetry, recipe.primitives[1].symmetry);
}

#[test]
fn invalid_symmetry_never_overwrites_the_last_valid_project() {
    use oxyshape_core::{
        Axis, MirrorPlane,
        sdf::{BlendProfile, OperandSymmetry},
    };
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("keep.oxyshape");
    let original = Project::default();
    save_project(&original, &path).unwrap();
    for (legacy, symmetry) in [
        (
            None,
            OperandSymmetry::Radial {
                axis: Axis::X,
                repetitions: 0,
            },
        ),
        (
            None,
            OperandSymmetry::Radial {
                axis: Axis::Z,
                repetitions: 13,
            },
        ),
        (
            Some(MirrorPlane::Z),
            OperandSymmetry::Radial {
                axis: Axis::Z,
                repetitions: 3,
            },
        ),
        (
            None,
            OperandSymmetry::Mirror {
                axis: Axis::Y,
                width: -0.2,
                profile: BlendProfile::Smooth,
            },
        ),
    ] {
        let mut edit = original.clone();
        let Row::Shape {
            primitive, mirror, ..
        } = &mut edit.rows[1]
        else {
            unreachable!()
        };
        primitive.enabled = false;
        primitive.symmetry = symmetry;
        *mirror = legacy;
        assert!(save_project(&edit, &path).is_err());
        assert_eq!(open_project(&path).unwrap(), original);
    }
}

#[test]
fn editable_export_survives_brush_edit_save_and_return() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("assembly copy.oxb");
    let mut project = grouped_project();
    let Row::Group { members, style, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    style.color = Some([95, 40, 220]);
    members[1].style_mut().color = Some([28, 110, 65]);
    export_brush_project(&project, &file, "Cut • 01").unwrap();
    let mut scene = Scene::from_data(oxy_doc::format::load(&file).unwrap()).unwrap();
    assert_eq!(scene.pieces.len(), 1);
    let piece = scene.active();
    let model = piece.sdf_model.as_ref().unwrap();
    assert!(model.matches(&piece.mesh));
    assert_eq!(model.primitives, project.recipe().primitives);
    assert_eq!(model.groups, project.recipe().groups);
    assert_eq!(model.resolution, 48);
    assert_eq!(piece.name, "Cut • 01");
    assert!(piece.mesh.is_painted());
    assert!(model.matches_baked_colors(&piece.mesh));
    assert_eq!(model.styles, project.recipe().styles);

    // Use the same draft update as Brush. Edit a group color and member, rebake and
    // save its recipe alongside the replacement surface and a second piece.
    let mut primitives = model.primitives.clone();
    primitives[1].center.x += 0.1;
    let groups = model.groups.clone();
    let stack = oxyshape_core::sdf::Stack {
        primitives: &primitives,
        groups: &groups,
    };
    let mut styles = model.styles;
    styles.groups[0].color = Some([220, 45, 70]);
    let mesh = oxy_vdb::model::bake_stack_with_styles(None, stack, &styles, &[], 48, false)
        .unwrap()
        .unwrap();
    let mut updated = SdfModel::new(primitives, 48, &mesh).with_styles(styles, &mesh);
    updated.groups = groups;
    scene.pieces.push(Piece::new("Other piece", mesh.clone()));
    let piece = &mut scene.pieces[0];
    piece.replace_mesh(mesh);
    piece.sdf_model = Some(Box::new(updated));
    oxy_doc::format::save(&scene.to_data(), &file).unwrap();
    let before = std::fs::read(&file).unwrap();

    let mut recipes = open_brush_recipes(&file).unwrap();
    assert_eq!(recipes.len(), 1);
    let returned = recipes.pop().unwrap();
    assert!(!returned.diverged);
    let mut expected = project;
    let Row::Group { members, style, .. } = &mut expected.rows[0] else {
        unreachable!()
    };
    style.color = Some([220, 45, 70]);
    members[1].primitive_mut().unwrap().center.x += 0.1;
    assert_eq!(returned.project, expected);
    let native = temp.path().join("returned.oxyshape");
    save_project(&returned.project, &native).unwrap();
    assert_eq!(open_project(&native).unwrap(), expected);
    assert!(export_brush_project(&expected, &file, "Copy").is_err());
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // Independent painting is outside the editable recipe, just like sculpting.
    let original = scene.pieces[0].mesh.color[0];
    scene.pieces[0].mesh.color[0] = Vec3::Y;
    oxy_doc::format::save(&scene.to_data(), &file).unwrap();
    let painted = open_brush_recipes(&file).unwrap().pop().unwrap();
    assert!(painted.diverged);
    assert_eq!(painted.project, expected);

    scene.pieces[0].mesh.color[0] = original;
    scene.pieces[0].mesh.positions[0].x += 0.03;
    oxy_doc::format::save(&scene.to_data(), &file).unwrap();
    let stale = open_brush_recipes(&file).unwrap().pop().unwrap();
    assert!(stale.diverged);
    assert_eq!(stale.project, expected);
}

#[test]
fn editable_export_folds_in_legacy_mirrors_without_editing_the_project() {
    use oxyshape_core::{
        Axis, MirrorPlane,
        sdf::{BlendProfile, OperandSymmetry},
    };
    let mut project = grouped_project();
    let Row::Group {
        members, mirror, ..
    } = &mut project.rows[0]
    else {
        unreachable!()
    };
    *mirror = Some(MirrorPlane::X);
    *members[1].mirror_mut() = Some(MirrorPlane::Z);
    let Row::Shape {
        primitive, mirror, ..
    } = &mut project.rows[1]
    else {
        unreachable!()
    };
    *mirror = Some(MirrorPlane::Y);
    primitive.enabled = false;
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("mirror.OXB");
    let before = project.clone();
    export_brush_project(&project, &file, "Drill").unwrap();
    assert_eq!(project, before);
    let returned = open_brush_recipes(&file).unwrap().pop().unwrap();
    assert!(!returned.diverged);
    let recipe = returned.project.recipe();
    let hard = |axis| OperandSymmetry::Mirror {
        axis,
        width: 0.,
        profile: BlendProfile::Smooth,
    };
    assert_eq!(recipe.groups[0].symmetry, hard(Axis::X));
    assert_eq!(recipe.primitives[1].symmetry, hard(Axis::Z));
    assert_eq!(recipe.primitives[2].symmetry, hard(Axis::Y));
    assert!(!recipe.primitives[2].enabled);
    assert!(recipe.mirrors.is_empty());
    assert_eq!(recipe.bounds(), project.recipe().bounds());
}

#[test]
fn editable_export_rejects_lossy_or_empty_files() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.oxb");
    let mut project = grouped_project();
    assert!(export_brush_project(&project, &path.with_extension("glb"), "Test").is_err());
    project.bake_resolution = 256;
    assert!(
        export_brush_project(&project, &path, "Test")
            .unwrap_err()
            .contains("128")
    );
    project.bake_resolution = 32;
    project.rows.clear();
    assert!(export_brush_project(&project, &path, "Test").is_err());
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}

#[test]
fn editable_masks_preserve_surface_and_style_slots_across_disabled_rows() {
    use oxyshape_core::sdf::{Group, OperandStyle};
    let temp = tempfile::tempdir().unwrap();
    let base_path = temp.path().join("base.oxb");
    let painted_path = temp.path().join("painted.oxb");
    let mut project = Project {
        bake_resolution: 48,
        ..Project::default()
    };
    project.rows.truncate(1);
    let Row::Shape { style, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    style.color = Some([255, 0, 0]);
    export_brush_project(&project, &base_path, "Base").unwrap();
    let baseline = Scene::from_data(oxy_doc::format::load(&base_path).unwrap()).unwrap();

    let sphere = |x| {
        Primitive::new(
            Shape::Sphere { radius: 0.3 },
            Vec3::new(x, 0., 0.825),
            Operation::Add,
        )
    };
    let mask = |color| OperandStyle {
        color,
        paint_only: true,
    };
    // Both disabled rows still occupy slots in the SDFM primitive and group arrays.
    project.rows.push(Row::Group {
        name: None,
        group: Group {
            enabled: false,
            ..Group::new(0, 0, Vec3::ZERO)
        },
        members: vec![sphere(2.).into()],
        array: None,
        mirror: None,
        style: mask(Some([0, 0, 0])),
    });
    let mut inactive = oxyshape_core::Row::from(sphere(3.));
    inactive.primitive_mut().unwrap().enabled = false;
    *inactive.style_mut() = mask(None);
    project.rows.push(Row::Group {
        name: None,
        group: Group::new(0, 0, Vec3::ZERO),
        members: vec![inactive, sphere(-0.4).into()],
        array: None,
        mirror: None,
        style: mask(Some([0, 0, 255])),
    });
    project.rows.push(Row::Shape {
        name: None,
        primitive: sphere(0.4),
        array: None,
        mirror: None,
        style: mask(Some([0, 255, 0])),
    });
    export_brush_project(&project, &painted_path, "Painted").unwrap();
    let scene = Scene::from_data(oxy_doc::format::load(&painted_path).unwrap()).unwrap();
    let mesh = &scene.active().mesh;
    assert_eq!(mesh.positions, baseline.active().mesh.positions);
    assert_eq!(mesh.triangles, baseline.active().mesh.triangles);
    for (x, expected) in [(-0.4, Vec3::Z), (0., Vec3::X), (0.4, Vec3::Y)] {
        let probe = Vec3::new(x, 0., 0.825);
        let (i, _) = mesh
            .positions
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(probe)
                    .total_cmp(&b.distance_squared(probe))
            })
            .unwrap();
        assert!(
            mesh.color[i].abs_diff_eq(expected, 0.01),
            "color at {probe:?}"
        );
    }
    let returned = open_brush_recipes(&painted_path).unwrap().pop().unwrap();
    assert!(!returned.diverged);
    assert_eq!(returned.project, project);
    assert_eq!(
        returned.project.recipe().bounds(),
        open_brush_recipes(&base_path).unwrap()[0]
            .project
            .recipe()
            .bounds()
    );

    // A mask alone must never be exported as a solid.
    project.rows.remove(0);
    let empty = temp.path().join("empty.oxb");
    assert!(export_brush_project(&project, &empty, "Only masks").is_err());
    assert!(!empty.exists());
}

#[test]
fn bake_settings_round_trip_without_quantizing_custom_resolutions() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("quality.oxyshape");
    for (resolution, adaptive) in [
        (64, true),
        (80, false),
        (128, false),
        (256, false),
        (512, false),
    ] {
        let project = Project {
            bake_resolution: resolution,
            adaptive_detail: adaptive,
            ..Project::default()
        };
        save_project(&project, &native).unwrap();
        let reopened = open_project(&native).unwrap();
        assert_eq!(project, reopened);
        if resolution <= oxyshape_core::sdf::MAX_RESOLUTION {
            let brush = dir.path().join(format!("quality-{resolution}.oxb"));
            export_brush_project(&reopened, &brush, "Quality").unwrap();
            assert_eq!(open_brush_recipes(&brush).unwrap()[0].project, project);
        } else {
            assert!(oxyshape_core::check_brush_export(&reopened).is_err());
        }
    }
}
