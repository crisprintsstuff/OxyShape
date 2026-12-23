use super::*;
use crate::{editor::Selection, session::Session};
use oxyshape_core::{
    ArraySpace, LinearArray, MirrorPlane, Project,
    sdf::{MAX_POSITION, MAX_SHAPES, Primitive, SplinePoints},
};

fn root(i: usize) -> Selection {
    Selection::root(i)
}

fn balls(xs: &[f32]) -> Project {
    Project {
        rows: xs
            .iter()
            .map(|&x| {
                Primitive::new(Shape::Sphere { radius: 0.5 }, Vec3::X * x, Operation::Add).into()
            })
            .collect(),
        ..Project::default()
    }
}

fn selected(p: Project, ids: &[Selection]) -> Session {
    assert!(p.valid());
    let mut doc = Session::new(p, None, "Alignment".into(), false);
    doc.current.selected = Default::default();
    for &id in ids {
        doc.current.selected.pick(Some(id), true);
    }
    doc
}

fn span(p: &Project, id: Selection, axis: Vec3) -> Rangef {
    measure(id.get(p).unwrap(), id.transform(p), axis)
}

#[test]
fn align_world_edges_and_centers_with_unequal_sizes() {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let mut p = balls(&[0., 0.]);
        let first = p.rows[0].primitive_mut().unwrap();
        first.center = -axis * 3.;
        first.local_scale = Vec3::splat(2.);
        p.rows[1].primitive_mut().unwrap().center = axis * 2.;
        for (mode, target) in [(Mode::Min, -4.), (Mode::Center, -0.75), (Mode::Max, 2.5)] {
            let mut doc = selected(p.clone(), &[root(1), root(0)]);
            Command { axis, mode }
                .apply(&mut doc.current, Target::Selection)
                .unwrap();
            for id in doc.current.selected.iter() {
                let extent = span(&doc.current.project, id, axis);
                assert_eq!(mode.coordinate(extent), target);
            }
            let done = doc.current.project.clone();
            Command { axis, mode }
                .apply(&mut doc.current, Target::Selection)
                .unwrap();
            assert_eq!(doc.current.project, done);
        }
    }
}

#[test]
fn last_pick_anchors_each_edge_and_center_in_one_undo_step() {
    for axis in Vec3::AXES {
        let mut p = balls(&[0.; 3]);
        for (row, (center, width)) in p.rows.iter_mut().zip([(-3., 2.), (1., 0.5), (4., 1.)]) {
            let shape = row.primitive_mut().unwrap();
            shape.center = axis * center;
            shape.local_scale = Vec3::splat(width);
        }
        for (mode, expected) in [(Mode::Min, 0.75), (Mode::Center, 1.), (Mode::Max, 1.25)] {
            let mut doc = selected(p.clone(), &[root(2), root(0), root(1)]);
            let before = doc.current.clone();
            Command { axis, mode }
                .apply(&mut doc.current, Target::Active)
                .unwrap();
            let after = doc.current.project.clone();
            assert_eq!(after.rows[1], p.rows[1]);
            for id in doc.current.selected.iter() {
                assert_eq!(mode.coordinate(span(&after, id, axis)), expected);
            }
            doc.record(before.clone());
            Command { axis, mode }
                .apply(&mut doc.current, Target::Active)
                .unwrap();
            assert_eq!(doc.current.project, after);
            assert!(doc.undo() && !doc.can_undo());
            assert_eq!(doc.current.project, p);
            assert!(doc.redo());
            assert_eq!(doc.current.project, after);
            assert_eq!(doc.current.selected, before.selected);
        }
    }
}

#[test]
fn reversed_range_and_toggle_change_the_reference_without_moving_it() {
    let mut doc = selected(balls(&[-4., 2., 5.]), &[root(2)]);
    doc.current.selected.range(root(0), (0..3).map(root));
    let align = |doc: &mut Session| {
        Command {
            axis: Vec3::X,
            mode: Mode::Center,
        }
        .apply(&mut doc.current, Target::Active)
        .unwrap();
    };
    let before = doc.current.clone();
    align(&mut doc);
    assert_eq!(doc.current.project, balls(&[-4.; 3]));
    doc.current = before;
    doc.current.selected.pick(Some(root(0)), true);
    align(&mut doc);
    assert_eq!(doc.current.project, balls(&[-4., 2., 2.]));
}

#[test]
fn distribution_is_spatial_stable_and_one_history_entry() {
    let p = balls(&[6., 1., -3., 1.]);
    let mut doc = selected(p.clone(), &[root(3), root(0), root(2), root(1)]);
    let before = doc.current.clone();
    Command {
        axis: Vec3::X,
        mode: Mode::Distribute,
    }
    .apply(&mut doc.current, Target::Selection)
    .unwrap();
    doc.record(before.clone());
    let result = doc.current.project.clone();
    assert_eq!(result, balls(&[6., 0., -3., 3.]));
    let mut active = before.clone();
    Command {
        axis: Vec3::X,
        mode: Mode::Distribute,
    }
    .apply(&mut active, Target::Active)
    .unwrap();
    assert_eq!(active.project, result);
    assert_eq!(doc.current.selected, before.selected);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, p);
    assert!(doc.redo());
    assert_eq!(doc.current.project, result);
}

fn nested_sources() -> (Project, Selection, Selection) {
    let mut p = Project::default();
    let cutter = &mut p.rows[1];
    cutter.style_mut().color = Some([48, 130, 220]);
    *cutter.mirror_mut() = Some(MirrorPlane::Z);
    *cutter.array_mut() = Some(LinearArray {
        count: 2,
        enabled: true,
        space: ArraySpace::Local,
        spacing: Vec3::X * 0.7,
    });
    let primitive = cutter.primitive_mut().unwrap();
    primitive.local_scale = Vec3::new(2., 0.8, 1.);
    *primitive.shape.degrees_mut().unwrap() = Vec3::Y * 45.;
    assert!(p.group_with_next(0));
    p.rows.push(p.rows[0].clone());
    assert!(p.group_with_next(0));
    let parent = root(0);
    let left = parent.child(0);
    let right = parent.child(1);
    let cutter = left.child(1);
    for (id, angle, scale, x) in [
        (parent, 30., 1.5, 0.),
        (left, -30., 1.2, -2.),
        (right, 12., 0.8, 2.),
    ] {
        let Row::Group { group, .. } = id.get_mut(&mut p).unwrap() else {
            unreachable!()
        };
        group.degrees.z = angle;
        group.scale = scale;
        group.center.x = x;
    }
    (p, right, cutter)
}

#[test]
fn nested_active_reference_uses_geometry_even_with_an_offset_pivot() {
    let (mut p, right, cutter) = nested_sources();
    assert!(right.set_group_pivot(&mut p, Vec3::new(7., -3., 1.)));
    right.get_mut(&mut p).unwrap().rename("Socket").unwrap();
    assert_eq!(
        active_label(&p, cutter).as_deref(),
        Some("1.1.2 · Cylinder")
    );
    assert_eq!(active_label(&p, right).as_deref(), Some("1.2 · Socket"));
    for (fixed, moving) in [(right, cutter), (cutter, right)] {
        let mut doc = selected(p.clone(), &[moving, fixed]);
        Command {
            axis: Vec3::X,
            mode: Mode::Max,
        }
        .apply(&mut doc.current, Target::Active)
        .unwrap();
        let result = &doc.current.project;
        assert_eq!(fixed.get(result), fixed.get(&p));
        assert!((span(result, moving, Vec3::X).max - span(&p, fixed, Vec3::X).max).abs() < 1e-5);
        for axis in [Vec3::Y, Vec3::Z] {
            assert!(
                (span(result, moving, axis).center() - span(&p, moving, axis).center()).abs()
                    < 1e-5
            );
        }
    }
}

#[test]
fn nested_cutter_and_group_move_in_world_space_with_modifiers_intact() {
    let (p, right, cutter) = nested_sources();
    let left = cutter.parent().unwrap();
    let mut doc = selected(p.clone(), &[right, cutter]);
    let extent = span(&p, cutter, Vec3::X);
    // Rotated elliptical profile, measured once despite the array and mirror.
    assert!((extent.span() - 2. * 0.36 * 1.8 * 2.5_f32.sqrt()).abs() < 1e-5);
    // Measure the group's source bounds independently of its pivot.
    let mut spaced = doc.current.clone();
    assert!(right.set_group_pivot(&mut spaced.project, Vec3::new(-9., 1., 0.)));
    let right_members = right.get(&spaced.project).unwrap().members().to_vec();
    Command {
        axis: Vec3::X,
        mode: Mode::ExactGap(0.35),
    }
    .apply(&mut spaced, Target::Selection)
    .unwrap();
    let placed = &spaced.project;
    assert!((span(placed, right, Vec3::X).min - extent.max - 0.35).abs() < 1e-5);
    assert_eq!(left.get(placed), left.get(&p));
    assert_eq!(right.get(placed).unwrap().members(), right_members);
    for axis in [Vec3::Y, Vec3::Z] {
        assert!((span(placed, right, axis).center() - span(&p, right, axis).center()).abs() < 1e-5);
    }
    let target = (extent.min + span(&p, right, Vec3::X).max) * 0.5;
    Command {
        axis: Vec3::X,
        mode: Mode::Center,
    }
    .apply(&mut doc.current, Target::Selection)
    .unwrap();
    let after = &doc.current.project;
    for id in [right, cutter] {
        assert!((span(after, id, Vec3::X).center() - target).abs() < 1e-5);
        for axis in [Vec3::Y, Vec3::Z] {
            assert!((span(after, id, axis).center() - span(&p, id, axis).center()).abs() < 1e-5);
        }
    }
    // Restore just the two centers and compare every other field.
    let mut restored = after.clone();
    for id in [right, cutter] {
        match (id.get_mut(&mut restored).unwrap(), id.get(&p).unwrap()) {
            (Row::Group { group, .. }, Row::Group { group: g, .. }) => group.center = g.center,
            (Row::Shape { primitive, .. }, Row::Shape { primitive: q, .. }) => {
                primitive.center = q.center
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(restored, p);
}

#[test]
fn tapered_and_swept_shapes_use_asymmetric_extents() {
    let cone = Shape::TaperedCylinder {
        bottom_radius: 2.,
        top_radius: 0.,
        height: 4.,
        degrees: Vec3::ZERO,
    };
    assert_eq!(projection(cone, Vec3::X + Vec3::Y), Rangef::new(-4., 2.));
    let controls = SplinePoints::new(&[Vec3::X, Vec3::X * 3.])
        .unwrap()
        .with_radii(&[0.25, 0.5])
        .unwrap();
    let sweep = Shape::Spline {
        controls,
        radius: 0.25,
        degrees: Vec3::ZERO,
    };
    assert_eq!(projection(sweep, Vec3::X), Rangef::new(0.75, 3.5));
}

#[test]
fn locks_shell_disabled_rows_and_limits_reject_the_entire_edit() {
    let reject = |doc: &mut Session, mode| {
        let before = doc.current.project.clone();
        assert!(
            Command {
                axis: Vec3::X,
                mode
            }
            .apply(&mut doc.current, Target::Selection)
            .is_err()
        );
        assert_eq!(before, doc.current.project);
        assert!(!doc.dirty());
    };
    let mut p = balls(&[-3., 2., 3.]);
    assert!(p.group_with_next(1));
    let mut doc = selected(p.clone(), &[root(0), root(1)]);
    doc.current
        .groups
        .set_locked(&p, &Some(root(1).child(0)).into(), true);
    reject(&mut doc, Mode::Min);
    reject(&mut doc, Mode::ExactGap(1.));
    let Row::Group { group, .. } = &mut p.rows[1] else {
        unreachable!()
    };
    group.enabled = false;
    let mut doc = selected(p, &[root(0), root(1).child(1)]);
    reject(&mut doc, Mode::Min);
    reject(&mut doc, Mode::ExactGap(1.));
    let mut p = balls(&[-3., 2.]);
    p.insert_shell_after(1, None, 0.1).unwrap();
    let mut doc = selected(p, &[root(0), root(1), root(2)]);
    reject(&mut doc, Mode::Min);
    reject(&mut doc, Mode::EqualGaps);
    let mut p = balls(&[-MAX_POSITION, 0., 1.]);
    p.rows[0].primitive_mut().unwrap().local_scale = Vec3::splat(3.);
    reject(&mut selected(p, &[root(0), root(1), root(2)]), Mode::Min);
}

#[test]
fn active_alignment_rejects_unavailable_references_and_invalid_placements() {
    let mut p = balls(&[0., 1., MAX_POSITION]);
    p.rows[2].primitive_mut().unwrap().local_scale = Vec3::splat(3.);
    let mut doc = selected(p, &[root(0), root(1), root(2)]);
    let reject = |doc: &mut Session, mode| {
        let before = doc.current.clone();
        assert!(
            Command {
                axis: Vec3::X,
                mode
            }
            .apply(&mut doc.current, Target::Active)
            .is_err()
        );
        assert_eq!(doc.current.project, before.project);
        assert_eq!(doc.current.selected, before.selected);
    };
    reject(&mut doc, Mode::Max);
    doc.current
        .groups
        .set_locked(&doc.current.project, &Some(root(2)).into(), true);
    reject(&mut doc, Mode::Center);
    doc.current
        .groups
        .set_locked(&doc.current.project, &Some(root(2)).into(), false);
    doc.current.project.rows[2].primitive_mut().unwrap().enabled = false;
    reject(&mut doc, Mode::Center);
}

#[test]
fn distribute_a_full_stack_and_reject_a_pair() {
    let mut xs = vec![0.; MAX_SHAPES];
    xs[MAX_SHAPES - 1] = (MAX_SHAPES - 1) as f32;
    let mut doc = selected(balls(&xs), &[root(0), root(1)]);
    let distribute = |s: &mut Snapshot| {
        Command {
            axis: Vec3::X,
            mode: Mode::Distribute,
        }
        .apply(s, Target::Selection)
    };
    assert!(distribute(&mut doc.current).is_err());
    for i in 2..MAX_SHAPES {
        doc.current.selected.pick(Some(root(i)), true);
    }
    distribute(&mut doc.current).unwrap();
    for (i, r) in doc.current.project.rows.iter().enumerate() {
        assert!((r.primitive().unwrap().center.x - i as f32).abs() < 1e-5);
    }
}

#[test]
fn equal_gaps_preserve_both_ends_and_exact_spacing_moves_the_far_end() {
    for axis in Vec3::AXES {
        let mut p = balls(&[0.; 4]);
        // Select across stack order with two overlapping middle sources.
        for (row, (center, width)) in
            p.rows
                .iter_mut()
                .zip([(9., 3.), (1., 2.), (0., 1.), (1., 1.)])
        {
            let primitive = row.primitive_mut().unwrap();
            primitive.center = axis * center;
            primitive.local_scale = Vec3::splat(width);
        }
        let ids = [root(3), root(0), root(2), root(1)];
        let mut doc = selected(p.clone(), &ids);
        for (mode, gap) in [
            (Mode::EqualGaps, 4. / 3.),
            (Mode::ExactGap(0.25), 0.25),
            (Mode::ExactGap(0.), 0.),
        ] {
            let before = doc.current.clone();
            Command { axis, mode }
                .apply(&mut doc.current, Target::Active)
                .unwrap();
            let after = doc.current.project.clone();
            assert_eq!(after.rows[2], p.rows[2]);
            assert_eq!(after.rows[0] == p.rows[0], mode == Mode::EqualGaps);
            for [a, b] in [[2, 1], [1, 3], [3, 0]] {
                let actual = span(&after, root(b), axis).min - span(&after, root(a), axis).max;
                assert!((actual - gap).abs() < 1e-5);
            }
            assert_eq!(doc.current.selected, before.selected);
            doc.record(before.clone());
            assert!(doc.undo());
            assert_eq!(doc.current.project, before.project);
            assert!(doc.redo());
            Command { axis, mode }
                .apply(&mut doc.current, Target::Selection)
                .unwrap();
            assert_eq!(doc.current.project, after);
        }
    }
}

#[test]
fn spacing_rejects_invalid_edits_atomically_and_can_separate_coincident_rows() {
    let mut doc = selected(balls(&[0., 0., 0.]), &[root(2), root(1), root(0)]);
    let apply = |doc: &mut Session, mode| {
        Command {
            axis: Vec3::X,
            mode,
        }
        .apply(&mut doc.current, Target::Selection)
    };
    let before = doc.current.clone();
    for mode in [
        Mode::EqualGaps,
        Mode::ExactGap(-1.),
        Mode::ExactGap(f32::NAN),
        Mode::ExactGap(f32::INFINITY),
        Mode::ExactGap(MAX_POSITION * 0.6),
    ] {
        assert!(apply(&mut doc, mode).is_err());
        assert_eq!(doc.current.project, before.project);
    }
    doc.current.selected.pick(Some(root(2)), true);
    assert!(apply(&mut doc, Mode::EqualGaps).is_err());
    apply(&mut doc, Mode::ExactGap(0.125)).unwrap();
    assert_eq!(doc.current.project, balls(&[0., 1.125, 0.]));
}

#[test]
fn exact_spacing_handles_a_full_stack_in_one_edit() {
    let ids: Vec<_> = (0..MAX_SHAPES).rev().map(root).collect();
    let mut doc = selected(balls(&[0.; MAX_SHAPES]), &ids);
    let before = doc.current.clone();
    Command {
        axis: Vec3::X,
        mode: Mode::ExactGap(0.1),
    }
    .apply(&mut doc.current, Target::Selection)
    .unwrap();
    doc.record(before.clone());
    for (i, r) in doc.current.project.rows.iter().enumerate() {
        let x = r.primitive().unwrap().center.x;
        assert!((x - 1.1 * i as f32).abs() < 1e-5);
    }
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, before.project);
}
