use super::*;
use glam::{Vec2, vec3};
use oxy_render::Camera;
use oxyshape_core::Row;
use oxyshape_core::{
    ArraySpace, Axis, LinearArray, MirrorPlane,
    sdf::{Primitive, Shape, SplinePoints},
};

fn sphere(x: f32, z: f32) -> Primitive {
    Primitive::new(
        Shape::Sphere { radius: 0.5 },
        vec3(x, 0., z),
        Operation::Add,
    )
}

fn empty() -> Project {
    Project {
        rows: vec![],
        ..Project::default()
    }
}

fn linear(count: u8, spacing: Vec3) -> LinearArray {
    LinearArray {
        count,
        spacing,
        space: ArraySpace::World,
        enabled: true,
    }
}

#[test]
fn nearest_visible_surface_wins_without_mutating_roles_or_swatches() {
    let mut p = empty();
    for z in [0., -2., 2., 3.] {
        p.add(sphere(0., z), None);
    }
    let Row::Shape { primitive, .. } = &mut p.rows[2] else {
        unreachable!()
    };
    primitive.enabled = false;
    let Row::Shape { style, .. } = &mut p.rows[3] else {
        unreachable!()
    };
    style.paint_only = true;
    style.color = Some([42, 80, 200]);
    let before = p.clone();
    let scene = Scene::new(&p);
    assert_eq!(
        scene.trace(Vec3::Z * 6., -Vec3::Z, 0.01),
        Some(Selection::new(0, None))
    );
    assert_eq!(
        scene.trace(-Vec3::Z * 6., Vec3::Z, 0.01),
        Some(Selection::new(1, None))
    );
    assert_eq!(scene.trace(vec3(0.45, 0.45, 6.), -Vec3::Z, 0.01), None);
    assert_eq!(before, p);
}

#[test]
fn camera_ray_distinguishes_the_rim_hole_and_cut_wall() {
    let p = Project::default();
    let scene = Scene::new(&p);
    let top = vec3(0.24, 3., 0.06);
    assert_eq!(scene.trace(top, -Vec3::Y, 0.002), None);
    assert_eq!(
        scene.trace(top - 0.6 * Vec3::X, -Vec3::Y, 0.002),
        Some(Selection::new(0, None))
    );
    for orthographic in [true, false] {
        let camera = Camera {
            target: vec3(0.24, 0.5, -0.3),
            pitch: 0.8,
            yaw: 0.,
            distance: 4.,
            orthographic,
            ..Default::default()
        };
        let size = Vec2::new(880., 600.);
        let (eye, dir) = camera.ray(0.5 * size, size);
        assert_eq!(scene.trace(eye, dir, 0.002), Some(Selection::new(1, None)));
    }
}

#[test]
fn transformed_group_member_and_its_array_and_symmetry_copies_share_an_id() {
    let mut p = empty();
    p.add(sphere(-3., 0.), None);
    p.add(sphere(0., 0.), None);
    p.add(sphere(1., 0.).with_local_scale(vec3(1.5, 0.4, 0.6)), None);
    assert!(p.group_with_next(1));
    let Row::Group {
        group,
        members,
        array,
        mirror,
        ..
    } = &mut p.rows[1]
    else {
        unreachable!()
    };
    *array = Some(linear(2, Vec3::X * 6.));
    *mirror = Some(MirrorPlane::X);
    group.center = Vec3::X * 3.;
    group.scale = 1.5;
    group.degrees.z = 90.;
    members[0].primitive_mut().unwrap().enabled = false;
    *members[1].array_mut() = Some(linear(2, Vec3::Y * 3.));
    let scene = Scene::new(&p);
    for x in [3., 9., -3., -9.] {
        for y in [1.5, 4.5] {
            assert_eq!(
                scene.trace(vec3(x, y + 0.8, 6.), -Vec3::Z, 0.002),
                Some(Selection::new(1, Some(1)))
            );
            assert_eq!(scene.trace(vec3(x + 0.6, y, 6.), -Vec3::Z, 0.002), None);
        }
    }
}

#[test]
fn a_boolean_group_with_internal_cut_picks_the_correct_surface() {
    let mut p = empty();
    p.add(
        Primitive::new(
            Shape::Box {
                size: Vec3::splat(4.),
                degrees: Vec3::ZERO,
            },
            Vec3::ZERO,
            Operation::Add,
        ),
        None,
    );
    let mut tool = sphere(0., 2.);
    tool.operation = Operation::Subtract;
    p.add(tool, None);
    let mut inner = sphere(0., 2.);
    inner.operation = Operation::Subtract;
    inner.local_scale = Vec3::splat(0.5);
    p.add(inner, None);
    assert!(p.group_with_next(1));
    let scene = Scene::new(&p);
    for (x, id) in [
        (1., Selection::new(0, None)),
        (0.4, Selection::new(1, Some(0))),
        (0., Selection::new(0, None)),
    ] {
        assert_eq!(scene.trace(vec3(x, 0., 5.), -Vec3::Z, 0.001), Some(id));
    }
    // The island's uncut top belongs to the box. Aim from the annular
    // recess toward the vertical wall of the smaller inner sphere.
    assert_eq!(
        scene.trace(vec3(0.35, 0., 1.9), -Vec3::X, 0.001),
        Some(Selection::new(1, Some(1)))
    );
}

#[test]
fn sampled_surface_is_only_claimed_near_an_editable_boundary() {
    let scene = Scene::new(&Project::default());
    assert_eq!(
        scene.on_mesh(vec3(0.6, 0., 0.06), 128),
        Some(Selection::new(1, None))
    );
    assert_eq!(
        scene.on_mesh(vec3(0., 0., 0.825), 128),
        Some(Selection::new(0, None))
    );
    assert_eq!(scene.on_mesh(vec3(1.8, 0., 0.), 128), None);
}

#[test]
fn radial_tapered_spline_and_shell_keep_the_sweep_as_owner() {
    let mut p = empty();
    let controls = SplinePoints::new(&[Vec3::ZERO, Vec3::Y])
        .unwrap()
        .with_radii(&[0.1, 0.4])
        .unwrap();
    let mut sweep = Primitive::new(
        Shape::Spline {
            controls,
            radius: 0.2,
            degrees: Vec3::ZERO,
        },
        2. * Vec3::X,
        Operation::Add,
    );
    sweep.symmetry = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 4,
    };
    p.add(sweep, None);
    let mut shell = sphere(0., 4.);
    shell.operation = Operation::Shell { thickness: 0.05 };
    p.add(shell, None);
    let scene = Scene::new(&p);
    assert_eq!(
        scene.trace(vec3(-2.3, 1., 5.), -Vec3::Z, 0.002),
        Some(Selection::new(0, None))
    );
    assert_eq!(scene.trace(vec3(-2.3, 0., 5.), -Vec3::Z, 0.002), None);
    assert_eq!(
        scene.trace(vec3(-2., 1., 0.), Vec3::Z, 0.002),
        Some(Selection::new(0, None))
    );
    assert_eq!(
        scene.trace(Vec3::Z * 6., -Vec3::Z, 0.002),
        Some(Selection::new(0, None))
    );
}

#[test]
fn last_slot_in_a_full_stack_points_to_its_source() {
    let mut p = empty();
    for i in 0..4 {
        p.add(
            sphere(32. * i as f32, 0.).with_array(linear(16, 2. * Vec3::X)),
            None,
        );
    }
    let scene = Scene::new(&p);
    assert_eq!(scene.stack.shapes.len(), 64);
    assert_eq!(
        scene.trace(vec3(126., 0., 4.), -Vec3::Z, 0.001),
        Some(Selection::new(3, None))
    );
}

#[test]
fn blends_relief_caps_and_clearance_have_stable_owners() {
    let box_id = Some(Selection::new(0, None));
    let tool_id = Some(Selection::new(1, None));
    let box_field = Field {
        d: 0.,
        owner: box_id,
    };
    let tool = |d| Field { d, owner: tool_id };
    for profile in [BlendProfile::Smooth, BlendProfile::Chamfer] {
        let compose = |op, d| box_field.apply(tool(d), op, 0.1, profile, None);
        assert_eq!(compose(Operation::Add, -0.01).owner, tool_id);
        assert_eq!(compose(Operation::Add, 0.01).owner, box_id);
        assert_eq!(compose(Operation::Intersect, 0.02).owner, tool_id);
        assert_eq!(
            compose(Operation::Push { clearance: 0.2 }, 0.15).owner,
            tool_id
        );
        assert_eq!(
            compose(Operation::RetainedPush { gap: 0.2 }, 0.15).owner,
            tool_id
        );
        assert_eq!(
            compose(Operation::RetainedPush { gap: 0. }, 0.15).owner,
            box_id
        );
        for op in [
            Operation::Emboss { height: 0.2 },
            Operation::Engrave { depth: 0.2 },
        ] {
            let cap = compose(op, -0.8);
            assert_eq!(cap.owner, tool_id);
            assert_eq!(cap.d.abs(), 0.2);
        }
    }
}

#[test]
fn picking_agrees_with_the_shared_contour_on_a_rotated_group() {
    let mut p = Project {
        bake_resolution: 32,
        ..Project::default()
    };
    assert!(p.group_with_next(0));
    let Row::Group { group, members, .. } = &mut p.rows[0] else {
        unreachable!()
    };
    group.degrees = vec3(8., 20., 7.);
    group.scale = 1.3;
    members[1].primitive_mut().unwrap().local_scale = vec3(1.3, 1., 0.75);
    members[1].primitive_mut().unwrap().blend = 0.06;
    let mesh = oxyshape_core::sampled_preview(&p).unwrap().unwrap();
    let scene = Scene::new(&p);
    let mut camera = Camera {
        pitch: 0.8,
        yaw: 0.2,
        ..Default::default()
    };
    camera.frame(mesh.bounds());
    let mut total = 0;
    let mut matches = 0;
    let mut hits = [0, 0];
    for y in 0..28 {
        for x in 0..28 {
            let (origin, dir) =
                camera.ray(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), Vec2::splat(28.));
            let picked = scene.trace(origin, dir, 0.002);
            let actual = mesh.raycast(origin, dir);
            if actual.is_some() || picked.is_some() {
                total += 1;
            }
            if let (Some(hit), Some(id)) = (actual, picked) {
                hits[id.index()] += 1;
                if scene.on_mesh(hit.point, p.sample_resolution()) == Some(id) {
                    matches += 1;
                }
            }
        }
    }
    assert!(hits[0] > 100 && hits[1] > 3, "{hits:?}");
    assert!(matches * 100 >= total * 94, "{matches}/{total}");
}

#[test]
fn nested_brush_array_picks_one_source_on_both_cutter_walls() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../oxyshape-core/tests/data/nested-groups-v29.oxb");
    let p = oxyshape_core::open_brush_recipes(&path)
        .unwrap()
        .remove(0)
        .project;
    let scene = Scene::new(&p);
    let leaf = Selection::root(0).child(0).child(1).child(0);
    let recipe = p.recipe();
    let (expanded, sources) = recipe
        .stack()
        .expand_arrays_with_sources(recipe.mirrors, &recipe.styles)
        .unwrap();
    let mut picked = 0;
    for (i, g) in sources
        .groups
        .iter()
        .enumerate()
        .filter(|(_, g)| g.index == 2)
    {
        let world = expanded.stack().group_transform(i).unwrap();
        assert_eq!(g.copies[2], picked);
        assert_eq!(
            scene.trace(world.point(Vec3::ZERO), world.rotation * Vec3::X, 0.001),
            Some(leaf)
        );
        picked += 1;
    }
    assert_eq!(picked, 2);
    assert_eq!(scene.stack.styles[0].color, Some([15, 118, 218]));
}

#[test]
fn relief_picking_matches_the_capped_edge_and_preserves_the_surrounding_surface() {
    let base = Field {
        d: 0.,
        owner: Some(Selection::root(0)),
    };
    let stamp = Field {
        d: -0.2,
        owner: Some(Selection::root(1)),
    };
    for (op, sign) in [
        (Operation::Emboss { height: 0.2 }, -1.),
        (Operation::Engrave { depth: 0.2 }, 1.),
    ] {
        for (profile, fraction) in [(BlendProfile::Smooth, 0.25), (BlendProfile::Chamfer, 0.5)] {
            for width in [0., 0.08, 0.6] {
                let edge = Some(ReliefEdge { width, profile });
                let hit = base.apply(stamp, op, 0.04, BlendProfile::Smooth, edge);
                let expected = sign * (0.2 - width.min(0.2) * fraction);
                assert!((hit.d - expected).abs() < 1e-6);
                assert_eq!(hit.owner, stamp.owner);
                let outside = base.apply(
                    Field { d: 0.3, ..stamp },
                    op,
                    0.04,
                    BlendProfile::Smooth,
                    edge,
                );
                assert_eq!(outside.owner, base.owner);
                assert_eq!(outside.d, base.d);
            }
        }
    }
}
