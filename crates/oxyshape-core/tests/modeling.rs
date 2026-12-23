//! Original models shared by the CPU regressions and the opt-in viewport run.
#[path = "modeling/duplicate.rs"]
mod duplicate;
#[path = "modeling/relief.rs"]
mod relief;
#[path = "modeling/viewport.rs"]
mod viewport;

use glam::Vec3;
use oxy_mesh::Mesh;
use oxyshape_core::sdf::{BlendProfile, OperandSymmetry, Operation, Primitive, Shape};
use oxyshape_core::{Axis, MirrorPlane, Project, Row, bake_glb, open_project, save_project};
use std::path::Path;

#[path = "modeling/array.rs"]
mod array;

struct Case {
    name: &'static str,
    project: Project,
    // Orthographic probes along -Z. None means a through hole.
    probes: Vec<(f32, f32, Option<f32>)>,
}

fn plate(name: &'static str) -> Case {
    let mut project = Project::default();
    project.rows.clear();
    let shape = Shape::Box {
        size: Vec3::new(2.0, 1.4, 0.4),
        degrees: Vec3::ZERO,
    };
    project
        .add(Primitive::new(shape, Vec3::ZERO, Operation::Add), None)
        .unwrap();
    Case {
        name,
        project,
        probes: Vec::new(),
    }
}

fn dense() -> Case {
    let mut case = plate("dense");
    for row in -1..=1 {
        for col in -2..=2 {
            let x = col as f32 * 0.38;
            let y = row as f32 * 0.44;
            let drill = Shape::Cylinder {
                radius: 0.12,
                height: 0.8,
                degrees: Vec3::X * 90.0,
            };
            case.project
                .add(
                    Primitive::new(drill, Vec3::new(x, y, 0.0), Operation::Subtract),
                    None,
                )
                .unwrap();
            case.probes.push((x, y, None));
            case.probes.push((x + 0.19, y, Some(0.2)));
        }
    }
    assert_eq!(case.project.shape_count(), 16);
    case
}

fn thin_cut() -> Case {
    let mut case = plate("thin cut");
    let slot = Shape::Box {
        size: Vec3::new(0.08, 1.0, 0.8),
        degrees: Vec3::ZERO,
    };
    case.project
        .add(Primitive::new(slot, Vec3::ZERO, Operation::Subtract), None)
        .unwrap();
    for y in [-0.4, 0.0, 0.4] {
        case.probes
            .extend([(-0.08, y, Some(0.2)), (0.0, y, None), (0.08, y, Some(0.2))]);
    }
    case
}

fn blends() -> Case {
    let mut project = Project::default();
    project.rows.clear();
    for (x, width, profile) in [
        (-0.68, 0.0, BlendProfile::Smooth),
        (0.0, 0.24, BlendProfile::Smooth),
        (0.68, 0.24, BlendProfile::Chamfer),
    ] {
        let mut sphere = Primitive::new(Shape::Sphere { radius: 0.6 }, Vec3::X * x, Operation::Add);
        sphere.blend = width;
        sphere.blend_profile = profile;
        project.add(sphere, None).unwrap();
    }
    let mut drill = Primitive::new(
        Shape::Cylinder {
            radius: 0.14,
            height: 1.6,
            degrees: Vec3::X * 90.0,
        },
        Vec3::ZERO,
        Operation::Subtract,
    );
    drill.blend = 0.08;
    project.add(drill, None).unwrap();

    // At equal distance from the centers, the smooth join adds width/4
    // to the radius and the chamfer adds width/2.
    let height = |radius: f32, y: f32| Some((radius.powi(2) - 0.34_f32.powi(2) - y.powi(2)).sqrt());
    Case {
        name: "blends",
        project,
        probes: vec![
            (-0.34, 0.0, height(0.66, 0.0)),
            (-0.34, 0.53, height(0.66, 0.53)),
            (0.0, 0.0, None),
            (0.34, 0.0, height(0.72, 0.0)),
            (0.34, 0.59, height(0.72, 0.59)),
        ],
    }
}

fn shell() -> Case {
    let mut project = Project::default();
    project.rows.clear();
    for x in [0.0, 0.64] {
        project
            .add(
                Primitive::new(Shape::Sphere { radius: 0.64 }, Vec3::X * x, Operation::Add),
                None,
            )
            .unwrap();
    }
    assert!(project.group_with_next(0));
    let Row::Group { group, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.center = Vec3::new(-0.3, -0.2, 0.0);
    group.scale = 1.25;
    group.degrees.z = 30.0;
    let other = group.to_world(Vec3::X * 0.64);
    // Remove the front half, then cut away the back on the right only.
    // Check the left inner wall, the right opening and its remaining rim.
    let probes = vec![
        (group.center.x, group.center.y, Some(-0.68)),
        (other.x, other.y, None),
        (other.x + 0.59, other.y, None),
        (other.x + 0.74, other.y, Some(0.0)),
    ];
    project.insert_shell_after(0, None, 0.12).unwrap();
    let cut = Shape::Box {
        size: Vec3::new(4.0, 4.0, 2.0),
        degrees: Vec3::ZERO,
    };
    for center in [Vec3::Z, Vec3::new(2.0, 0.0, -1.2)] {
        project
            .add(Primitive::new(cut, center, Operation::Subtract), None)
            .unwrap();
    }
    Case {
        name: "shell",
        project,
        probes,
    }
}

fn push_case(retain: bool) -> Case {
    // Read a fixed v9 recipe independently of the current writer. A retained
    // insert would fill the centers even if the preview and bake agreed.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/modeling/push-v9.oxyshape");
    let mut case = Case {
        name: "legacy push",
        project: open_project(&path).unwrap(),
        probes: Vec::new(),
    };
    if retain {
        case.name = "retained push";
        let [_, Row::Shape { primitive, .. }, Row::Group { group, .. }] =
            case.project.rows.as_mut_slice()
        else {
            panic!("expected plate, standalone cutter and group")
        };
        primitive.operation = Operation::RetainedPush { gap: 0.12 };
        group.operation = primitive.operation;
    }
    // All three radii are 0.16 after scaling. The group header's 0.12
    // clearance stays in model units, so the openings extend to 0.28.
    let center = retain.then_some(0.5);
    for (x, y) in [(-0.55, 0.0), (0.55, -0.32), (0.55, 0.32)] {
        case.probes.extend([
            (x, y, center),
            (x + 0.24, y, None),
            (x + 0.35, y, Some(0.2)),
        ]);
    }
    case
}

#[test]
fn editing_a_legacy_push_project_preserves_both_cut_operations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edited.oxyshape");
    let mut case = push_case(false);
    for (scale, version) in [(1.0, 9), (1.5, 11), (1.0, 9)] {
        let Row::Shape { primitive, .. } = &mut case.project.rows[1] else {
            panic!("expected the standalone cutter")
        };
        // Stretch the cutter along the bore, leaving its radius unchanged.
        primitive.local_scale.y = scale;
        save_project(&case.project, &path).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["version"], version);
        let rows = &saved["project"]["rows"];
        let cut = serde_json::json!({"push": {"clearance": 0.12}});
        assert_eq!(rows[1]["primitive"]["operation"], cut);
        assert_eq!(rows[2]["group"]["operation"], cut);
        let reopened = open_project(&path).unwrap();
        assert_eq!(reopened, case.project);
        case.project = reopened;
    }
}

fn tapered_cut() -> Case {
    let mut case = plate("tapered spline");
    let controls =
        oxyshape_core::sdf::SplinePoints::new(&[-Vec3::X * 0.5, Vec3::ZERO, Vec3::X * 0.5])
            .unwrap()
            .with_radii(&[0.10, 0.32, 0.10])
            .unwrap();
    let shape = Shape::Spline {
        controls,
        radius: 0.10,
        degrees: Vec3::ZERO,
    };
    let mut cutter = Primitive::new(shape, Vec3::ZERO, Operation::Subtract);
    cutter.local_scale.y = 1.25;
    case.project.add(cutter, None).unwrap();
    case.project
        .add(
            Primitive::new(Shape::Sphere { radius: 0.1 }, Vec3::ZERO, Operation::Add),
            None,
        )
        .unwrap();
    assert!(case.project.group_with_next(1));
    let Row::Group { group, .. } = &mut case.project.rows[1] else {
        unreachable!()
    };
    group.degrees.z = 90.0;
    // Only the wide middle pierces the plate. The narrow tips leave its faces intact.
    case.probes = vec![
        (0.0, 0.0, None),
        (0.26, 0.0, None),
        (0.45, 0.0, Some(0.2)),
        (0.0, -0.5, Some(0.2)),
        (0.0, 0.5, Some(0.2)),
    ];
    case
}

fn mirrored_drills() -> Case {
    let mut case = plate("mirrored drills");
    let drill = Shape::Cylinder {
        radius: 0.14,
        height: 0.9,
        degrees: Vec3::X * 90.0,
    };
    for (center, op) in [
        (Vec3::ZERO, Operation::Subtract),
        (Vec3::Y * 0.4, Operation::Add),
    ] {
        case.project
            .add(Primitive::new(drill, center, op), None)
            .unwrap();
    }
    assert!(case.project.group_with_next(1));
    let Row::Group {
        group,
        members,
        mirror,
        ..
    } = &mut case.project.rows[1]
    else {
        unreachable!()
    };
    group.center = Vec3::new(0.5, 0.3, 0.0);
    group.degrees.z = 90.;
    group.scale = 0.75;
    *mirror = Some(MirrorPlane::X);
    *members[0].mirror_mut() = Some(MirrorPlane::Y);
    // Only the outer drill repeats below the centerline. Both repeat on the left.
    for sign in [-1., 1.] {
        case.probes.extend([
            (sign * 0.5, 0.3, None),
            (sign * 0.5, -0.3, None),
            (sign * 0.2, 0.3, None),
            (sign * 0.2, -0.3, Some(0.2)),
            (sign * 0.5, 0., Some(0.2)),
        ]);
    }
    case
}

fn radial_group() -> Case {
    let mut case = plate("radial group");
    let drill = Shape::Cylinder {
        radius: 0.115,
        height: 0.9,
        degrees: Vec3::X * 90.0,
    };
    let outer = Primitive::new(drill, Vec3::ZERO, Operation::Subtract)
        .with_local_scale(Vec3::new(1.15, 1., 0.9))
        .with_symmetry(OperandSymmetry::Mirror {
            axis: Axis::Y,
            width: 0.06,
            profile: BlendProfile::Smooth,
        });
    let inner = Primitive::new(drill, Vec3::new(-0.2, 0.35, 0.), Operation::Add);
    case.project.add(outer, None).unwrap();
    case.project.add(inner, None).unwrap();
    assert!(case.project.group_with_next(1));
    let Row::Group { group, .. } = &mut case.project.rows[1] else {
        unreachable!()
    };
    group.center = Vec3::new(0.5, 0.16, 0.);
    group.degrees.z = 90.;
    group.scale = 0.8;
    group.symmetry = OperandSymmetry::Radial {
        axis: Axis::Z,
        repetitions: 4,
    };
    // Two outer holes and a single inner hole in each quadrant.
    for (x, y) in [(0.5, 0.16), (0.5, -0.16), (0.22, 0.)] {
        for (a, b) in [(x, y), (-y, x), (-x, -y), (y, -x)] {
            case.probes.push((a, b, None));
        }
    }
    case.probes.extend([
        (0., 0., Some(0.2)),
        (0.5, 0., Some(0.2)),
        (0., 0.5, Some(0.2)),
    ]);
    case
}

fn mirror_seam(name: &'static str, width: f32, profile: BlendProfile, reach: f32) -> Case {
    let mut project = Project::default();
    project.rows.clear();
    let sphere = Primitive::new(
        Shape::Sphere { radius: 0.4 },
        Vec3::X * 0.46,
        Operation::Add,
    )
    .with_symmetry(OperandSymmetry::Mirror {
        axis: Axis::X,
        width,
        profile,
    });
    project.add(sphere, None).unwrap();
    // The two distances coincide on the seam. Smooth reduces distance by
    // width/4 and Chamfer by width/2. Hard copies leave the center open.
    let seam = (reach > 0.46).then(|| (reach * reach - 0.46 * 0.46).sqrt());
    Case {
        name,
        project,
        probes: vec![
            (0., 0., seam),
            (-0.46, 0., Some(0.4)),
            (0.46, 0., Some(0.4)),
        ],
    }
}

fn cases() -> [Case; 13] {
    [
        Case {
            name: "starter",
            project: Project::default(),
            probes: vec![(0.0, 0.0, Some(0.825))],
        },
        dense(),
        thin_cut(),
        blends(),
        shell(),
        push_case(false),
        push_case(true),
        tapered_cut(),
        mirrored_drills(),
        radial_group(),
        mirror_seam("hard mirror", 0., BlendProfile::Smooth, 0.4),
        mirror_seam("smooth seam", 0.4, BlendProfile::Smooth, 0.5),
        mirror_seam("chamfer seam", 0.4, BlendProfile::Chamfer, 0.6),
    ]
}

impl Case {
    fn reopen(&self, dir: &Path) -> Project {
        let file = dir.join("model.oxyshape");
        save_project(&self.project, &file).unwrap();
        let reopened = open_project(&file).unwrap();
        assert_eq!(reopened, self.project);
        reopened
    }

    fn check_glb(&self, path: &Path) -> Mesh {
        let mut pieces = oxy_io::import_pieces(path).unwrap();
        assert_eq!(pieces.len(), 1);
        let (_, mesh) = pieces.pop().unwrap();
        // Import welds nearly coincident vertices and can remove collapsed
        // faces. Check that these solids stay closed after that cleanup.
        let topology = oxy_mesh::topo::check_manifold(&mesh);
        assert!(topology.is_manifold, "{} {topology:?}", self.name);
        for &(x, y, expected) in &self.probes {
            let hit = mesh
                .raycast(Vec3::new(x, y, 3.0), Vec3::NEG_Z)
                .map(|h| h.point.z);
            let matches = match (hit, expected) {
                (None, None) => true,
                (Some(z), Some(target)) => (z - target).abs() < 0.02,
                _ => false,
            };
            assert!(
                matches,
                "{} at ({x}, {y}) expected {expected:?}, got {hit:?}",
                self.name
            );
        }
        mesh
    }
}

#[test]
fn modeling_features_survive_reopen_and_bake() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.glb");
    for mut case in cases() {
        case.project.bake_resolution = 64;
        let project = case.reopen(dir.path());
        bake_glb(&project, &path, case.name).unwrap();
        case.check_glb(&path);
    }
}

// The last hole exercises the last slot in both CPU and GPU buffers.
fn large_stack() -> Case {
    let mut case = plate("64 slots");
    case.project.bake_resolution = 96;
    for row in -3..=3 {
        for col in -4..=4 {
            let x = col as f32 * 0.21;
            let y = row as f32 * 0.19;
            let drill = Shape::Cylinder {
                radius: 0.062,
                height: 0.8,
                degrees: Vec3::X * 90.,
            };
            case.project
                .add(
                    Primitive::new(drill, Vec3::new(x, y, 0.), Operation::Subtract),
                    None,
                )
                .unwrap();
            case.probes.push((x, y, None));
        }
    }
    case.probes.push((0.105, 0., Some(0.2)));
    assert_eq!(case.project.shape_count(), 64);
    case
}
