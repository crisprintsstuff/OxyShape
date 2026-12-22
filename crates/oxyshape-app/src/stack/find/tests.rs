use super::*;
use crate::session::Session;
use egui::{Context, Event, Key};
use oxyshape_core::{
    ArraySpace, LinearArray,
    sdf::{MAX_SHAPES, Operation},
};

fn bracket() -> Project {
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    project.rows.push(project.rows[0].clone());
    project.rows[0].rename("Front").unwrap();
    project.rows[1].rename("Rear").unwrap();
    assert!(project.group_with_next(0));
    project.rows[0].rename("Bracket").unwrap();
    project
}

fn matches(project: &Project, query: &str) -> Vec<Selection> {
    results(project, query).into_iter().map(|r| r.id).collect()
}

#[test]
fn duplicate_names_and_renamed_cutters_keep_their_paths_and_types() {
    let mut p = bracket();
    let root = Selection::root(0);
    let a = root.child(0).child(1);
    let b = root.child(1).child(1);
    for id in [a, b] {
        id.get_mut(&mut p).unwrap().rename("Côté").unwrap();
    }
    assert_eq!(matches(&p, "CÔTÉ"), [a, b]);
    assert_eq!(matches(&p, "  cyl  rear SUBTRACT  "), [b]);
    assert_eq!(matches(&p, "group"), [root, root.child(0), root.child(1)]);
    assert!(matches(&p, "side").is_empty());
    assert_ne!(results(&p, "côté")[0].detail, results(&p, "côté")[1].detail);
    b.get_mut(&mut p).unwrap().rename("Slot").unwrap();
    assert_eq!(matches(&p, "côté"), [a]);
    assert_eq!(matches(&p, "slot"), [b]);
}

#[test]
fn disabled_ancestors_masks_arrays_and_shell_follow_source_labels() {
    let mut p = bracket();
    let front = Selection::root(0).child(0);
    let mask = front.child(1);
    let Row::Group { group, .. } = front.get_mut(&mut p).unwrap() else {
        unreachable!()
    };
    group.enabled = false;
    let row = mask.get_mut(&mut p).unwrap();
    row.style_mut().paint_only = true;
    *row.array_mut() = Some(LinearArray {
        enabled: true,
        count: 4,
        spacing: glam::Vec3::X,
        space: ArraySpace::World,
    });
    let shell = Selection::root(0).child(1).child(1);
    shell
        .get_mut(&mut p)
        .unwrap()
        .primitive_mut()
        .unwrap()
        .operation = Operation::Shell { thickness: 0.1 };
    assert_eq!(matches(&p, "disabled"), [front, front.child(0), mask]);
    assert_eq!(matches(&p, "array color only"), [mask]);
    assert_eq!(matches(&p, "shell"), [shell]);
    assert!(matches(&p, "subtract").is_empty());
    assert_eq!(matches(&p, "").len(), 7);
}

#[test]
fn full_stack_returns_every_source_in_order() {
    let mut p = Project::default();
    p.rows.resize(MAX_SHAPES, p.rows[0].clone());
    let ids = matches(&p, "  ");
    assert_eq!(
        ids,
        (0..MAX_SHAPES).map(Selection::root).collect::<Vec<_>>()
    );
    assert_eq!(matches(&p, "rounded box").len(), MAX_SHAPES - 1);
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn input(ctx: &Context, find: &mut Find, doc: &mut Session, events: Vec<Event>) -> bool {
    let mut closed = false;
    let raw = egui::RawInput {
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(620., 420.),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        closed = find.show(ui.ctx(), &mut doc.current);
    });
    out.textures_delta.clear();
    closed
}

#[test]
fn keyboard_navigation_changes_selection_only_on_accept_and_reveals_ancestors() {
    let ctx = Context::default();
    let mut doc = Session::new(bracket(), None, "Pair".into(), false);
    for view in doc.current.groups.iter() {
        view.set(true);
    }
    let folds = |doc: &Session| {
        doc.current
            .groups
            .iter()
            .map(|v| v.get())
            .collect::<Vec<_>>()
    };
    let mut find = Find::default();
    assert!(!input(&ctx, &mut find, &mut doc, vec![]));
    assert!(!input(
        &ctx,
        &mut find,
        &mut doc,
        vec![Event::Text("cylinder".into())]
    ));
    assert!(!input(&ctx, &mut find, &mut doc, vec![key(Key::ArrowUp)]));
    assert_eq!(find.cursor, 1);
    assert_eq!(folds(&doc), [true, true, true]);
    assert_eq!(doc.current.selected.single(), Some(Selection::root(0)));
    assert!(input(&ctx, &mut find, &mut doc, vec![key(Key::Enter)]));
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::root(0).child(1).child(1))
    );
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let s = &mut doc.current;
        super::super::list(ui, &mut s.project, &mut s.selected, &mut s.groups, None);
    });
    out.textures_delta.clear();
    assert_eq!(folds(&doc), [false, true, false]);
    assert!(!doc.can_undo() && !doc.dirty());
}

#[test]
fn no_result_enter_and_escape_leave_the_document_untouched() {
    let ctx = Context::default();
    let mut doc = Session::new(bracket(), None, "Pair".into(), false);
    doc.current
        .selected
        .pick(Some(Selection::root(0).child(0)), false);
    doc.current
        .selected
        .pick(Some(Selection::root(0).child(1)), true);
    let before = doc.current.clone();
    let mut find = Find::default();
    assert!(!input(&ctx, &mut find, &mut doc, vec![]));
    assert!(!input(
        &ctx,
        &mut find,
        &mut doc,
        vec![Event::Text("unknown".into())]
    ));
    assert!(!input(&ctx, &mut find, &mut doc, vec![key(Key::Enter)]));
    assert!(input(&ctx, &mut find, &mut doc, vec![key(Key::Escape)]));
    assert_eq!(doc.current.selected, before.selected);
    assert_eq!(doc.current.project, before.project);
    assert!(!doc.can_undo() && !doc.dirty());
}

#[test]
fn command_enter_adds_a_second_result_without_a_history_entry() {
    let ctx = Context::default();
    let mut doc = Session::new(bracket(), None, "Pair".into(), false);
    let a = Selection::root(0).child(0).child(1);
    let b = Selection::root(0).child(1).child(1);
    doc.current.selected.pick(Some(a), false);
    let mut find = Find::default();
    assert!(!input(&ctx, &mut find, &mut doc, vec![]));
    assert!(!input(
        &ctx,
        &mut find,
        &mut doc,
        vec![Event::Text("rear cylinder".into())]
    ));
    let command = egui::Modifiers::COMMAND;
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: command,
    };
    assert!(input(
        &ctx,
        &mut find,
        &mut doc,
        vec![Event::ModifiersChanged(command), enter]
    ));
    assert_eq!(doc.current.selected.len(), 2);
    assert!(doc.current.selected.contains(a));
    assert_eq!(doc.current.selected.active(), Some(b));
    assert!(!doc.dirty() && !doc.can_undo());
}
