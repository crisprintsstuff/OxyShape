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
            Command { axis, mode }.apply(&mut doc.current).unwrap();
            for id in doc.current.selected.iter() {
                let extent = span(&doc.current.project, id, axis);
                assert_eq!(mode.coordinate(extent), target);
            }
            let done = doc.current.project.clone();
            Command { axis, mode }.apply(&mut doc.current).unwrap();
            assert_eq!(doc.current.project, done);
        }
    }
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
    .apply(&mut doc.current)
    .unwrap();
    doc.record(before.clone());
    let result = doc.current.project.clone();
    assert_eq!(result, balls(&[6., 0., -3., 3.]));
    assert_eq!(doc.current.selected, before.selected);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, p);
    assert!(doc.redo());
    assert_eq!(doc.current.project, result);
}

#[test]
fn nested_cutter_and_group_move_in_world_space_with_modifiers_intact() {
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
    let mut doc = selected(p.clone(), &[right, cutter]);
    let extent = span(&p, cutter, Vec3::X);
    // Rotated elliptical profile, measured once despite the array and mirror.
    assert!((extent.span() - 2. * 0.36 * 1.8 * 2.5_f32.sqrt()).abs() < 1e-5);
    let target = (extent.min + span(&p, right, Vec3::X).max) * 0.5;
    Command {
        axis: Vec3::X,
        mode: Mode::Center,
    }
    .apply(&mut doc.current)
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
    let align = |doc: &mut Session| {
        let before = doc.current.project.clone();
        assert!(
            Command {
                axis: Vec3::X,
                mode: Mode::Min
            }
            .apply(&mut doc.current)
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
    align(&mut doc);
    let Row::Group { group, .. } = &mut p.rows[1] else {
        unreachable!()
    };
    group.enabled = false;
    align(&mut selected(p, &[root(0), root(1).child(1)]));
    let mut p = balls(&[-3., 2.]);
    p.insert_shell_after(1, None, 0.1).unwrap();
    align(&mut selected(p, &[root(0), root(1), root(2)]));
    let mut p = balls(&[-MAX_POSITION, 0., 1.]);
    p.rows[0].primitive_mut().unwrap().local_scale = Vec3::splat(3.);
    align(&mut selected(p, &[root(0), root(1), root(2)]));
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
        .apply(s)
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
