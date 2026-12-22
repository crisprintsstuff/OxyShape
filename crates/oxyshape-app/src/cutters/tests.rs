use super::*;
use oxyshape_core::Row;
use oxyshape_core::operand_symmetry;
use oxyshape_core::{MirrorPlane, Project, sdf::SplinePoints};

fn cutters(doc: &Snapshot, mode: Outlines) -> Vec<Guide> {
    let mut found = Vec::new();
    Scope::Cutters(mode).visit(doc, |_, c| found.push(c));
    found
}

#[test]
fn visibility_follows_selection_operation_and_enabled_state() {
    let mut doc = Snapshot {
        project: Project::default(),
        groups: Default::default(),
        spline_point: 0,
        selected: Some(Selection::new(0, None)).into(),
    };
    assert!(cutters(&doc, Outlines::Selected).is_empty());
    let all = cutters(&doc, Outlines::All);
    assert_eq!(all.len(), 1);
    assert!(!all[0].selected);
    doc.selected = Some(Selection::new(1, None)).into();
    assert!(cutters(&doc, Outlines::Selected)[0].selected);
    assert!(cutters(&doc, Outlines::Off).is_empty());
    for (op, enabled, paint_only, count) in [
        (Operation::Subtract, false, false, 0),
        (Operation::Subtract, true, true, 0),
        (Operation::Shell { thickness: 0.1 }, true, false, 0),
        (Operation::Intersect, true, false, 0),
        (Operation::Emboss { height: 0.1 }, true, false, 0),
        (Operation::Engrave { depth: 0.1 }, true, false, 1),
        (Operation::Push { clearance: 0.1 }, true, false, 1),
        (Operation::RetainedPush { gap: 0.1 }, true, false, 0),
    ] {
        let Row::Shape {
            primitive, style, ..
        } = &mut doc.project.rows[1]
        else {
            unreachable!()
        };
        primitive.enabled = enabled;
        primitive.operation = op;
        style.paint_only = paint_only;
        assert_eq!(cutters(&doc, Outlines::All).len(), count);
    }
}

#[test]
fn grouped_cutter_uses_composed_world_transform_before_both_mirrors() {
    let mut doc = Snapshot {
        project: Project::default(),
        groups: Default::default(),
        spline_point: 0,
        selected: Some(Selection::new(0, Some(1))).into(),
    };
    assert!(doc.project.group_with_next(0));
    let Row::Group {
        members,
        group,
        mirror,
        ..
    } = &mut doc.project.rows[0]
    else {
        unreachable!()
    };
    group.center = Vec3::new(0.6, 0.3, 0.2);
    group.scale = 1.7;
    group.degrees = Vec3::new(9., 11., 23.);
    *mirror = Some(MirrorPlane::Z);
    *members[1].mirror_mut() = Some(MirrorPlane::X);
    let p = members[1].primitive_mut().unwrap();
    *p.shape.degrees_mut().unwrap() = Vec3::new(7., 19., 31.);
    p.local_scale = Vec3::new(1.5, 0.8, 0.6);
    let expected = group.to_world(p.center + p.shape.rotation() * Vec3::Y * p.local_scale.y);
    let guides = cutters(&doc, Outlines::Selected);
    assert_eq!(guides.len(), 4);
    for (guide, sign) in guides.iter().zip([
        Vec3::ONE,
        Vec3::new(-1., 1., 1.),
        Vec3::new(1., 1., -1.),
        Vec3::new(-1., 1., -1.),
    ]) {
        let half = guide.primitive.shape.half_size();
        assert!(guide.world(Vec3::Y * half.y).distance(expected * sign) < 1e-5);
    }
    assert_eq!(
        copies(
            operand_symmetry(OperandSymmetry::None, Some(MirrorPlane::X)),
            operand_symmetry(OperandSymmetry::None, Some(MirrorPlane::X))
        )
        .count(),
        2
    );
}

#[test]
fn subtractive_group_exposes_its_members_without_shell_or_paint_carriers() {
    let mut doc = Snapshot {
        project: Project::default(),
        groups: Default::default(),
        spline_point: 0,
        selected: Some(Selection::new(0, None)).into(),
    };
    assert!(doc.project.group_with_next(0));
    doc.project.insert_shell_after(0, Some(1), 0.1).unwrap();
    assert_eq!(cutters(&doc, Outlines::Selected).len(), 1);
    let Row::Group { group, .. } = &mut doc.project.rows[0] else {
        unreachable!()
    };
    group.operation = Operation::Subtract;
    assert_eq!(cutters(&doc, Outlines::Selected).len(), 2);
    doc.selected = Some(Selection::new(0, Some(0))).into();
    assert_eq!(cutters(&doc, Outlines::Selected).len(), 1);
    let Row::Group { members, .. } = &mut doc.project.rows[0] else {
        unreachable!()
    };
    members[0].style_mut().paint_only = true;
    assert!(cutters(&doc, Outlines::Selected).is_empty());
    let Row::Group { group, .. } = &mut doc.project.rows[0] else {
        unreachable!()
    };
    group.enabled = false;
    assert!(cutters(&doc, Outlines::All).is_empty());
}

fn contour(camera: &Camera, shape: Shape) -> Vec<Pos2> {
    let cutter = Guide {
        primitive: Primitive::new(shape, Vec3::ZERO, Operation::Subtract),
        rotation: shape.rotation(),
        placement: Mat3::IDENTITY,
        selected: true,
    };
    let rect = Rect::from_min_max(pos2(20., 30.), pos2(620., 430.));
    let mut result = Vec::new();
    cutter.paths(camera, |points, path| {
        if path != Path::Rim {
            result = project(
                points,
                path,
                camera.view_projection(rect.aspect_ratio()),
                rect,
            )
            .unwrap();
        }
    });
    result
}

#[test]
fn profiles_and_taper_keep_their_extent_at_screen_resolution() {
    let camera = Camera {
        orthographic: true,
        ..Camera::default()
    };
    let degrees = Vec3::ZERO;
    for shape in [
        Shape::Box {
            size: Vec3::ONE,
            degrees,
        },
        Shape::ChamferedBox {
            size: Vec3::ONE,
            width: 0.12,
            degrees,
        },
        Shape::RoundedBox {
            size: Vec3::ONE,
            rounding: 0.17,
            degrees,
        },
        Shape::Sphere { radius: 0.5 },
        Shape::Capsule {
            radius: 0.3,
            length: 0.5,
            degrees,
        },
        Shape::Cylinder {
            radius: 0.4,
            height: 1.0,
            degrees,
        },
        Shape::TaperedCylinder {
            bottom_radius: 0.5,
            top_radius: 0.0,
            height: 1.0,
            degrees,
        },
        Shape::ProfiledCylinder {
            radius: 0.4,
            height: 1.0,
            width: 0.1,
            profile: EdgeProfile::Fillet,
            degrees,
        },
        Shape::ProfiledCylinder {
            radius: 0.4,
            height: 1.0,
            width: 0.1,
            profile: EdgeProfile::Chamfer,
            degrees,
        },
    ] {
        let path = contour(&camera, shape);
        assert!(path.len() >= 3);
        let rect = Rect::from_points(&path);
        assert!(rect.center().distance(pos2(320., 230.)) < 0.001);
        let half = shape.half_size() / camera.world_per_pixel(Vec3::ZERO, 400.);
        assert!((rect.width() - 2.0 * half.x).abs() < 0.01);
        assert!((rect.height() - 2.0 * half.y).abs() < 0.01);
    }
}

#[test]
fn perspective_sphere_is_tangent_and_sweep_keeps_its_bend() {
    let camera = Camera::default();
    let path = contour(&camera, Shape::Sphere { radius: 1.0 });
    for p in path {
        let (origin, ray) = camera.ray(glam::vec2(p.x - 20., p.y - 30.), glam::vec2(600., 400.));
        assert!((origin.cross(ray).length() - 1.0).abs() < 1e-4);
    }
    let controls = SplinePoints::new(&[-Vec3::X, Vec3::Y, Vec3::X]).unwrap();
    let path = contour(
        &camera,
        Shape::Spline {
            controls,
            radius: 0.1,
            degrees: Vec3::ZERO,
        },
    );
    assert!(hull(path.clone()).len() < path.len());
    assert!(
        project(
            vec![camera.eye() + Vec3::Z],
            Path::Rim,
            camera.view_projection(1.0),
            Rect::EVERYTHING
        )
        .is_none()
    );
}

#[test]
fn mirrored_ellipsoid_contour_is_tangent_in_profile_space() {
    let primitive = Primitive::new(
        Shape::Sphere { radius: 0.5 },
        Vec3::new(0.2, 0.1, 0.0),
        Operation::Subtract,
    )
    .with_local_scale(Vec3::new(1.5, 0.8, 0.6));
    let guide = Guide {
        primitive,
        rotation: Quat::from_rotation_y(0.7),
        placement: Mat3::from_diagonal(Vec3::new(-1., 1., 1.)),
        selected: true,
    };
    for orthographic in [false, true] {
        let camera = Camera {
            orthographic,
            yaw: 0.4,
            pitch: 0.3,
            ..Default::default()
        };
        guide.paths(&camera, |points, _| {
            assert_eq!(points.len(), STEPS);
            for p in points {
                let local = guide.rotation.conjugate()
                    * (guide.placement.transpose() * p - primitive.center)
                    / primitive.local_scale;
                let direction = if orthographic {
                    camera.forward()
                } else {
                    p - camera.eye()
                };
                let ray = guide.rotation.conjugate() * (guide.placement.transpose() * direction)
                    / primitive.local_scale;
                assert!((local.length() - 0.5).abs() < 1e-5);
                assert!(local.dot(ray.normalize()).abs() < 1e-5);
            }
        });
    }
}

#[test]
fn spline_guide_uses_each_radius_including_a_contained_endpoint() {
    let camera = Camera {
        orthographic: true,
        ..Camera::default()
    };
    let pixel = camera.world_per_pixel(Vec3::ZERO, 400.);
    for (end, radii, left, right) in [
        (1.0, [0.1, 0.25], -1.1, 1.25),
        (1.0, [0.2, 0.2], -1.2, 1.2),
        (-1.0, [0.1, 0.3], -1.3, -0.7),
    ] {
        let controls = SplinePoints::new(&[-Vec3::X, Vec3::X * end])
            .unwrap()
            .with_radii(&radii)
            .unwrap();
        let path = contour(
            &camera,
            Shape::Spline {
                controls,
                radius: 0.5,
                degrees: Vec3::ZERO,
            },
        );
        let rect = Rect::from_points(&path);
        assert!(((rect.left() - 320.) * pixel - left).abs() < 0.001);
        assert!(((rect.right() - 320.) * pixel - right).abs() < 0.001);
    }
}

#[test]
fn selected_array_member_outlines_follow_each_repeated_group() {
    use oxyshape_core::{ArraySpace, LinearArray};
    let mut doc = Snapshot {
        project: Project::default(),
        groups: Default::default(),
        spline_point: 0,
        selected: Some(Selection::new(0, Some(1))).into(),
    };
    assert!(doc.project.group_with_next(0));
    let array = |spacing| {
        Some(LinearArray {
            enabled: true,
            count: 2,
            space: ArraySpace::World,
            spacing,
        })
    };
    *doc.project.array_mut(0, None).unwrap() = array(Vec3::X);
    *doc.project.array_mut(0, Some(1)).unwrap() = array(Vec3::Y);
    let guides = cutters(&doc, Outlines::Selected);
    assert_eq!(guides.len(), 4);
    let origin = guides[0].primitive.center;
    for (guide, offset) in guides
        .iter()
        .zip([Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::X + Vec3::Y])
    {
        assert!(guide.selected);
        assert!(guide.primitive.center.abs_diff_eq(origin + offset, 1e-5));
    }
}

#[test]
fn only_visible_guide_strokes_can_select_a_cutter_in_empty_space() {
    let mut doc =
        crate::session::Session::new(Project::default(), None, "Study".to_owned(), false).current;
    let rect = Rect::from_min_size(pos2(15., 22.), eframe::egui::vec2(720., 480.));
    let mut camera = Camera {
        orthographic: true,
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    camera.frame(doc.project.recipe().bounds());
    let ctx = eframe::egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let pick = |mode: Outlines, p| mode.paint(ui.painter(), rect, &camera, &doc, Some(p));
        let rim = camera
            .project(Vec3::new(0.24, 1., 0.06), glam::vec2(720., 480.))
            .unwrap();
        let point = rect.min + eframe::egui::vec2(rim.x, rim.y);
        assert_eq!(pick(Outlines::All, point), Some(Selection::new(1, None)));
        assert_eq!(
            pick(Outlines::All, point + eframe::egui::vec2(0., -6.)),
            None
        );
        assert_eq!(pick(Outlines::Selected, point), None);
        assert_eq!(pick(Outlines::Off, point), None);
    });
    output.textures_delta.clear();
    doc.selected = Some(Selection::new(1, None)).into();
    let bounds = selection_bounds(&doc).unwrap();
    assert!((bounds.center() - Vec3::new(0.24, 0., 0.06)).length() < 1e-5);
    assert!((bounds.extent() - Vec3::new(0.72, 2., 0.72)).length() < 1e-5);
}

#[test]
fn framing_a_member_includes_world_instances_but_excludes_siblings() {
    let mut doc =
        crate::session::Session::new(Project::default(), None, "Study".to_owned(), false).current;
    assert!(doc.project.group_with_next(0));
    let Row::Group {
        group,
        members,
        mirror,
        ..
    } = &mut doc.project.rows[0]
    else {
        unreachable!()
    };
    group.center.x = 5.;
    group.degrees.z = 90.;
    group.scale = 2.;
    *mirror = Some(MirrorPlane::X);
    members[0].primitive_mut().unwrap().center.z = 8.;
    *members[1].array_mut() = Some(oxyshape_core::LinearArray {
        enabled: true,
        count: 2,
        spacing: Vec3::Z * 2.,
        space: oxyshape_core::ArraySpace::World,
    });
    doc.selected = Some(Selection::new(0, Some(1))).into();
    let bounds = selection_bounds(&doc).unwrap();
    assert!((bounds.max.x - 7.).abs() < 1e-5 && (bounds.min.x + 7.).abs() < 1e-5);
    assert!((bounds.max.z - 2.84).abs() < 1e-5);
    doc.selected = Some(Selection::new(0, None)).into();
    assert!(selection_bounds(&doc).unwrap().max.z > 16.);
}

#[test]
fn frame_and_selected_outlines_include_multiple_sources_only() {
    let mut doc =
        crate::session::Session::new(Project::default(), None, "Pair".into(), false).current;
    doc.project.rows[1].primitive_mut().unwrap().center.x = 3.;
    doc.project.rows.push(doc.project.rows[1].clone());
    doc.project.rows[2].primitive_mut().unwrap().center.x = 6.;
    doc.selected.pick(Some(Selection::root(1)), true);
    let bounds = selection_bounds(&doc).unwrap();
    assert!(bounds.min.x < -0.9 && bounds.max.x > 3.3 && bounds.max.x < 4.);
    assert_eq!(cutters(&doc, Outlines::Selected).len(), 1);
    assert_eq!(cutters(&doc, Outlines::All).len(), 2);
}
