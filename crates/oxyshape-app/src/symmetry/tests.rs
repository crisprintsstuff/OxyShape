use super::*;
use crate::{
    editor::{Item, item},
    session::Session,
};
use oxyshape_core::{
    Project,
    sdf::{Group, Operation},
};

fn grouped() -> Snapshot {
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    let Row::Group {
        group,
        mirror,
        members,
        ..
    } = &mut project.rows[0]
    else {
        unreachable!()
    };
    group.center = Vec3::new(0.72, -0.8, 0.5);
    group.pivot = Vec3::new(-0.1, 0.05, 0.3);
    group.scale = 1.75;
    group.degrees = Vec3::new(13., 28., -41.);
    *mirror = Some(MirrorPlane::Z);
    *members[1].mirror_mut() = Some(MirrorPlane::X);
    Snapshot {
        project,
        selected: Some(Selection::new(0, Some(1))).into(),
        groups: Default::default(),
        spline_point: 0,
    }
}

#[test]
fn grouped_mirrors_use_world_planes_and_show_each_once() {
    let mut doc = grouped();
    let guides = Guides::selected(&doc).unwrap();
    assert!(guides.axes().eq([0, 2]));
    let Row::Group { group, members, .. } = &mut doc.project.rows[0] else {
        unreachable!()
    };
    assert_eq!(
        guides.pivot,
        group.to_world(members[1].primitive().unwrap().center)
    );
    *members[1].mirror_mut() = Some(MirrorPlane::Z);
    assert!(Guides::selected(&doc).unwrap().axes().eq([2]));
    doc.selected = Some(Selection::new(0, Some(0))).into();
    assert!(Guides::selected(&doc).unwrap().axes().eq([2]));
    doc.selected = Some(Selection::new(0, None)).into();
    let header = Guides::selected(&doc).unwrap();
    assert_eq!(header.pivot, Vec3::new(0.72, -0.8, 0.5));
    assert!(header.axes().eq([2]));
}

#[test]
fn hidden_operands_and_shells_have_no_guide() {
    let mut doc = grouped();
    for (parent, child, op) in [
        (false, true, Operation::Subtract),
        (true, false, Operation::Subtract),
        (true, true, Operation::Shell { thickness: 0.1 }),
    ] {
        let Row::Group { group, members, .. } = &mut doc.project.rows[0] else {
            unreachable!()
        };
        group.enabled = parent;
        members[1].primitive_mut().unwrap().enabled = child;
        members[1].primitive_mut().unwrap().operation = op;
        assert!(Guides::selected(&doc).is_none());
    }
    doc.selected = Default::default();
    assert!(Guides::selected(&doc).is_none());
}

#[test]
fn center_moves_only_the_world_normal_and_undo_restores_the_member() {
    let doc = grouped();
    let mut session = Session::new(doc.project, None, "Member".into(), false);
    session.current.selected = doc.selected.clone();
    let before = session.current.clone();
    let mut target = Guides::selected(&before).unwrap().pivot;
    target.x = 0.;
    let Some(Item::Shape(p, _, _, parent)) = item(
        &mut session.current.project,
        before.selected.single().unwrap(),
    ) else {
        unreachable!()
    };
    p.center = centered(p.center, parent, 0).unwrap();
    assert_eq!(centered(p.center, parent, 0), None);
    let after = Guides::selected(&session.current).unwrap();
    assert!(after.pivot.abs_diff_eq(target, 1e-6));
    assert!(session.current.project.valid());
    session.record(before.clone());
    assert!(session.undo());
    assert_eq!(session.current.project, before.project);
    assert!(!session.can_undo());
    assert!(session.redo());
    assert_eq!(
        Guides::selected(&session.current).unwrap().pivot,
        after.pivot
    );
}

#[test]
fn center_preserves_world_tangents_and_refuses_out_of_range_members() {
    for axis in 0..3 {
        let p = Vec3::new(1., 2., -3.);
        let next = centered(p, None, axis).unwrap();
        assert_eq!(p - next, Vec3::AXES[axis] * p[axis]);
        assert_eq!(centered(next, None, axis), None);
    }
    let mut group = Group::new(0, 1, Vec3::ZERO);
    group.center.x = MAX_POSITION;
    group.scale = 0.5;
    assert_eq!(
        centered(Vec3::ZERO, Some(GroupTransform::IDENTITY.child(group)), 0),
        None
    );
}

fn radial(axis: Axis, repetitions: u8) -> OperandSymmetry {
    OperandSymmetry::Radial { axis, repetitions }
}

#[test]
fn copies_transform_a_member_before_repeating_the_group() {
    let member = radial(Axis::Z, 4);
    let group = radial(Axis::X, 3);
    let transforms = copies(member, group).collect::<Vec<_>>();
    assert_eq!(transforms.len(), 12);
    // X rotates onto Y, then the group rotates that point around X.
    let expected = Vec3::new(0., -0.5, 3.0_f32.sqrt() * 0.5);
    assert!((transforms[5] * Vec3::X).abs_diff_eq(expected, 1e-6));
    for (i, transform) in transforms.iter().enumerate() {
        let point = Vec3::new(0.2, -0.3, 0.4);
        let sample = group.sample(*transform * point, Vec3::ZERO, (i / 4) as u8);
        assert!(
            member
                .sample(sample, Vec3::ZERO, (i % 4) as u8)
                .abs_diff_eq(point, 1e-5)
        );
    }
}

#[test]
fn limit_includes_legacy_mirrors_and_excludes_disabled_copies() {
    let mut doc = grouped();
    let Row::Group {
        group,
        mirror,
        members,
        ..
    } = &mut doc.project.rows[0]
    else {
        unreachable!()
    };
    *mirror = None;
    group.symmetry = radial(Axis::Z, 12);
    members[0].primitive_mut().unwrap().symmetry = radial(Axis::Y, 12);
    let mut extra = members[1].clone();
    extra.primitive_mut().unwrap().enabled = false;
    members.push(extra);
    // 12 x (12 + two legacy copies) leaves room for two additional copies.
    assert_eq!(copy_limit(&doc.project, Selection::new(0, Some(1))), 4);
    assert_eq!(copy_limit(&doc.project, Selection::new(0, Some(2))), 12);
    let before = doc.clone();
    let Some(Item::Shape(p, m, ..)) = item(&mut doc.project, Selection::new(0, Some(1))) else {
        unreachable!()
    };
    *m = None;
    p.symmetry = radial(Axis::X, 4);
    assert!(doc.project.valid());
    assert_eq!(doc.project.shape_count(), 3);
    let Row::Group { members, .. } = &mut doc.project.rows[0] else {
        unreachable!()
    };
    members[2].primitive_mut().unwrap().enabled = true;
    assert!(!doc.project.valid());
    assert_eq!(copy_limit(&doc.project, Selection::new(0, None)), 10);
    assert!(before.project.valid());
}

#[test]
fn switching_to_radial_and_back_is_undoable() {
    let doc = grouped();
    let mut session = Session::new(doc.project, None, "Grouped".into(), false);
    session.current.selected = doc.selected.clone();
    let before = session.current.clone();
    let Some(Item::Shape(p, m, ..)) =
        item(&mut session.current.project, doc.selected.single().unwrap())
    else {
        unreachable!()
    };
    *m = None;
    p.symmetry = radial(Axis::X, 5);
    session.record(before.clone());
    assert!(session.undo());
    assert_eq!(session.current.project, before.project);
    assert!(session.redo());
    let guides = Guides::selected(&session.current).unwrap();
    assert_eq!(guides.symmetries[0], radial(Axis::X, 5));
    assert!(guides.axes().eq([2]));
}

#[test]
fn radial_limit_counts_linear_repetitions_at_both_levels() {
    use oxyshape_core::{ArraySpace, LinearArray};
    let mut p = Project::default();
    assert!(p.group_with_next(0));
    let Row::Group {
        group,
        members,
        array,
        ..
    } = &mut p.rows[0]
    else {
        unreachable!()
    };
    let repeat = |count| {
        Some(LinearArray {
            enabled: true,
            count,
            spacing: Vec3::X,
            space: ArraySpace::World,
        })
    };
    group.symmetry = OperandSymmetry::Radial {
        axis: Axis::Z,
        repetitions: 4,
    };
    *array = repeat(4);
    *members[1].array_mut() = repeat(3);
    // Four groups repeated four times cost 16 evaluations for the seed,
    // plus 48 for each radial repetition of the second member.
    assert_eq!(copy_limit(&p, Selection::new(0, Some(1))), 3);
    assert_eq!(copy_limit(&p, Selection::new(0, None)), 12);
}
