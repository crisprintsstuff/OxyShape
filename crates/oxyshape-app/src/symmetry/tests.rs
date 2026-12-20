use super::*;
use crate::{
    editor::{Item, item},
    session::Session,
};
use oxyshape_core::{Project, sdf::Operation};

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
    members[1].mirror = Some(MirrorPlane::X);
    Snapshot {
        project,
        selected: Some(Selection(0, Some(1))),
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
    assert_eq!(guides.pivot, group.to_world(members[1].primitive.center));
    members[1].mirror = Some(MirrorPlane::Z);
    assert!(Guides::selected(&doc).unwrap().axes().eq([2]));
    doc.selected = Some(Selection(0, Some(0)));
    assert!(Guides::selected(&doc).unwrap().axes().eq([2]));
    doc.selected = Some(Selection(0, None));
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
        members[1].primitive.enabled = child;
        members[1].primitive.operation = op;
        assert!(Guides::selected(&doc).is_none());
    }
    doc.selected = None;
    assert!(Guides::selected(&doc).is_none());
}

#[test]
fn center_moves_only_the_world_normal_and_undo_restores_the_member() {
    let doc = grouped();
    let mut session = Session::new(doc.project, None, "Member".into(), false);
    session.current.selected = doc.selected;
    let before = session.current.clone();
    let mut target = Guides::selected(&before).unwrap().pivot;
    target.x = 0.;
    let Some(Item::Shape(p, _, _, parent)) =
        item(&mut session.current.project, before.selected.unwrap())
    else {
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
    assert_eq!(centered(Vec3::ZERO, Some(&group), 0), None);
}
