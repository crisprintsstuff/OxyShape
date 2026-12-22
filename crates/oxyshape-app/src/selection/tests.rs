use super::*;
use crate::session::Session;

fn root(i: usize) -> Selection {
    Selection::root(i)
}

fn select(ids: &[Selection]) -> SelectionSet {
    let mut set = SelectionSet::default();
    for &id in ids {
        set.pick(Some(id), true);
    }
    set
}

#[test]
fn toggling_headers_and_descendants_never_targets_a_subtree_twice() {
    let group = root(0).child(1);
    let mut set = select(&[root(1), group.child(0), group.child(1), group]);
    assert_eq!(set.rows, [root(1), group]);
    assert!(set.covers(group.child(0)));
    set.pick(Some(group.child(1)), true);
    assert_eq!(set.rows, [root(1), group.child(1)]);
    set.pick(None, true);
    assert_eq!(set.len(), 2);
    set.pick(Some(root(1)), true);
    assert_eq!(set.single(), Some(group.child(1)));
    set.pick(None, false);
    assert!(set.active().is_none());
}

#[test]
fn repeated_ranges_follow_visible_stack_order_even_when_headers_are_emitted_last() {
    let group = root(1);
    let visible = [root(0), group.child(0), group.child(1), group, root(2)];
    let mut set = select(&[group.child(1)]);
    set.range(root(0), visible.into_iter());
    assert_eq!(set.rows, [group, root(0)]);
    set.range(group.child(0), visible.into_iter());
    assert_eq!(set.rows, [group.child(1), group.child(0)]);
    set.range(root(2), visible.into_iter());
    assert_eq!(set.rows, [group.child(1), root(2)]);
}

#[test]
fn duplicate_across_parents_keeps_the_copies_selected_and_undo_restores_both_paths() {
    let mut p = Project::default();
    assert!(p.group_with_next(0));
    p.rows.push(p.rows[0].clone());
    let top = root(0);
    let cutter = root(1).child(1);
    cutter.get_mut(&mut p).unwrap().rename("Bore").unwrap();
    let mut doc = Session::new(p.clone(), None, "Pair".into(), false);
    let original = select(&[cutter, top]);
    doc.current.selected = original.clone();
    assert!(doc.duplicate());
    let copies = select(&[root(2).child(2), root(1)]);
    assert_eq!(doc.current.selected, copies);
    assert_eq!(doc.current.project.shape_count(), 7);
    assert_eq!(root(1).get(&doc.current.project), top.get(&p));
    assert_eq!(root(2).child(2).get(&doc.current.project), cutter.get(&p));
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, p);
    assert_eq!(doc.current.selected, original);
    assert!(doc.redo());
    assert_eq!(doc.current.selected, copies);

    let before = doc.current.clone();
    let current = &mut doc.current;
    current.selected.set_enabled(&mut current.project, false);
    for id in copies.iter() {
        assert!(!id.get(&current.project).unwrap().enabled());
    }
    assert!(root(1).child(0).get(&current.project).unwrap().enabled());
    assert!(root(2).child(1).get(&current.project).unwrap().enabled());
    doc.record(before.clone());
    assert!(doc.undo());
    assert_eq!(doc.current.project, before.project);
    let current = &mut doc.current;
    current
        .selected
        .delete(&mut current.project, &mut current.groups);
    assert_eq!(current.project, p);
}

#[test]
fn removing_all_members_prunes_headers_without_shifting_earlier_targets() {
    let mut p = Project::default();
    assert!(p.group_with_next(0));
    p.rows.push(p.rows[0].clone());
    assert!(p.group_with_next(0));
    let a = root(0).child(0);
    let b = root(0).child(1);
    let mut groups = Groups::new(&p);
    let mut set = select(&[a.child(1), b.child(0), a.child(0), b.child(1)]);
    set.delete(&mut p, &mut groups);
    assert!(p.rows.is_empty() && set.active().is_none());
}

#[test]
fn group_gathers_siblings_in_stack_order_and_leaves_gaps_in_place() {
    let mut p = Project::default();
    p.rows.extend(p.rows.clone());
    for (i, row) in p.rows.iter_mut().enumerate() {
        row.rename(&format!("Row {i}")).unwrap();
    }
    let mut groups = Groups::new(&p);
    let mut set = select(&[root(3), root(0), root(2)]);
    let before = p.clone();
    assert!(set.group(&mut p, &mut groups));
    assert_eq!(set.single(), Some(root(0)));
    assert_eq!(p.rows[1], before.rows[1]);
    let names: Vec<_> = p.rows[0].members().iter().map(Row::name).collect();
    assert_eq!(names, [Some("Row 0"), Some("Row 2"), Some("Row 3")]);
    let grouped = p.clone();
    let mut mixed = select(&[root(0).child(0), root(1)]);
    assert!(!mixed.group(&mut p, &mut groups));
    assert_eq!(p, grouped);
}

#[test]
fn duplicate_rejects_the_entire_batch_if_only_one_copy_would_fit() {
    let mut p = Project::default();
    p.rows
        .resize(oxyshape_core::sdf::MAX_SHAPES - 1, p.rows[0].clone());
    let mut doc = Session::new(p.clone(), None, "Limit".into(), false);
    doc.current.selected = select(&[root(0), root(1)]);
    assert!(!doc.duplicate());
    assert_eq!(doc.current.project, p);
    assert_eq!(doc.current.selected.len(), 2);
    assert!(!doc.can_undo());
}
