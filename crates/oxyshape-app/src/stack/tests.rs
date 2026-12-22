use super::*;
use crate::session::Session;
use egui::{Context, Event, Pos2};

fn frame(ctx: &Context, doc: &mut Session, events: Vec<Event>) -> Vec<(String, Pos2)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 520.0))),
        events,
        ..Default::default()
    };
    let before = doc.current.clone();
    let mut output = ctx.run_ui(input, |ui| {
        doc.current.groups.toolbar(ui, &mut doc.current.selected);
        egui::ScrollArea::vertical()
            .max_height(194.0)
            .show(ui, |ui| {
                list(
                    ui,
                    &mut doc.current.project,
                    &mut doc.current.selected,
                    &mut doc.current.groups,
                    None,
                );
            });
        if let Some(s) = doc.current.selected.single() {
            crate::array::controls(ui, &mut doc.current.project, s, &mut doc.current.groups);
        }
    });
    doc.record(before);
    output.textures_delta.clear();
    output
        .shapes
        .into_iter()
        .filter_map(|s| {
            let egui::Shape::Text(text) = s.shape else {
                return None;
            };
            Some((
                text.galley.text().to_owned(),
                text.visual_bounding_rect().center(),
            ))
        })
        .collect()
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn drag(ctx: &Context, doc: &mut Session, from: &str, to: &str, offset: f32, cancel: bool) {
    let rows = frame(ctx, doc, vec![]);
    let center = |name| rows.iter().find(|(text, _)| text == name).unwrap().1;
    let start = center(from);
    let end = center(to) + vec2(0.0, offset);
    let original = doc.current.project.clone();
    frame(
        ctx,
        doc,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    frame(ctx, doc, vec![Event::PointerMoved(end)]);
    assert!(egui::DragAndDrop::has_payload_of_type::<Selection>(ctx));
    assert_eq!(doc.current.project, original);
    if cancel {
        frame(
            ctx,
            doc,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(ctx, doc, vec![pointer(end, false)]);
}

#[test]
fn drop_edges_move_and_centers_group_in_one_undo_step() {
    let ctx = Context::default();
    let mut doc = Session::new(Project::default(), None, "Test".into(), false);
    let original = doc.current.project.clone();
    drag(&ctx, &mut doc, "Cylinder", "Rounded box", 0.0, true);
    assert!(!doc.dirty() && !doc.can_undo());
    drag(&ctx, &mut doc, "Rounded box", "Cylinder", 9.0, false);
    assert_eq!(doc.current.project.rows[1], original.rows[0]);
    assert_eq!(doc.current.selected.single(), Some(Selection::new(1, None)));
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, original);

    drag(&ctx, &mut doc, "Cylinder", "Rounded box", 0.0, false);
    let mut expected = original.clone();
    assert!(expected.group_with_next(0));
    assert_eq!(doc.current.project, expected);
    assert_eq!(doc.current.selected.single(), Some(Selection::new(0, None)));
    assert!(doc.undo() && !doc.can_undo());
    assert!(doc.redo());
    assert_eq!(doc.current.project, expected);

    drag(&ctx, &mut doc, "Cylinder", "Rounded box", -6.0, false);
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::new(0, Some(0)))
    );
    assert_eq!(
        doc.current.project.recipe().primitives[0].operation,
        Operation::Subtract
    );
    assert!(doc.undo());
    assert_eq!(doc.current.project, expected);
}

#[test]
fn distant_group_drop_keeps_order_and_intervening_rows() {
    for (from, to, first) in [(0, 2, 1), (2, 0, 0)] {
        let mut p = Project::default();
        p.insert_shell_after(0, None, 0.12).unwrap();
        let shell = p.rows[1].clone();
        assert_eq!(
            StackDrop::Group(to).apply(&mut p, &mut Groups::default(), Selection::new(from, None)),
            Some(Selection::new(first, None))
        );
        assert_eq!(p.rows[1 - first], shell);
        let mut expected = Project::default();
        expected.group_with_next(0);
        assert_eq!(p.rows[first], expected.rows[0]);
        assert!(p.valid());
    }
}

#[test]
fn adding_after_a_selection_keeps_the_new_shape_in_the_same_stack() {
    let mut project = Project::default();
    let sphere = Shape::Sphere { radius: 0.25 };
    let add =
        |project: &mut Project, selected| add_shape(project, selected, sphere, Vec3::ZERO).unwrap();
    assert_eq!(
        add(&mut project, Some(Selection::new(0, None))),
        Selection::new(1, None)
    );
    assert!(project.group_with_next(0));
    assert_eq!(
        add(&mut project, Some(Selection::new(0, Some(0)))),
        Selection::new(0, Some(1))
    );
    assert_eq!(
        add(&mut project, Some(Selection::new(0, None))),
        Selection::new(0, Some(3))
    );
    assert_eq!(
        project.recipe().primitives[4].operation,
        Operation::Subtract
    );
    assert_eq!(add(&mut project, None), Selection::new(2, None));
}

#[test]
fn edits_above_a_converted_mesh_undo_to_the_source_alone() {
    use oxyshape_core::{MeshBase, sdf::MeshSource};
    use std::sync::Arc;

    let source = Arc::new(
        MeshSource::new(
            vec![
                Vec3::X * 4.,
                Vec3::X * 6.,
                Vec3::new(5., 2., 0.),
                Vec3::new(5., 0., 2.),
            ],
            vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
        )
        .unwrap(),
    );
    let project = Project {
        source: Some(MeshBase(source.clone())),
        rows: vec![],
        ..Project::default()
    };
    let mut doc = Session::new(project, None, "Base".into(), false);
    assert_eq!(doc.current.selected.single(), None);
    let before = doc.current.clone();
    doc.current.selected = add_shape(
        &mut doc.current.project,
        None,
        Shape::Sphere { radius: 0.5 },
        Vec3::ZERO,
    )
    .into();
    doc.record(before);
    let Row::Shape { primitive, .. } = doc.current.project.rows[0] else {
        panic!()
    };
    assert_eq!(primitive.center, Vec3::new(5., 2., 1.));
    assert!(doc.undo());
    assert!(!doc.dirty() && !doc.current.project.is_empty());
    assert_eq!(doc.current.project.shape_count(), 0);
    assert!(doc.redo());
    assert_eq!(doc.current.selected.single(), Some(Selection::new(0, None)));
    assert!(Arc::ptr_eq(
        &source,
        &doc.current.project.source.as_ref().unwrap().0
    ));
}

#[test]
fn stroke_only_history_survives_adding_and_undoing_the_first_shape() {
    use oxyshape_core::{VolumeStrokes, sdf::BrushStroke};

    let strokes = VolumeStrokes::new(vec![BrushStroke::new(
        BrushOperation::Add,
        0.5,
        0.,
        vec![Vec3::X * 4.],
    )])
    .unwrap();
    let project = Project {
        brush_strokes: strokes.clone(),
        rows: vec![],
        ..Project::default()
    };
    let mut doc = Session::new(project, None, "Dab".into(), false);
    assert!(
        frame(&Context::default(), &mut doc, vec![])
            .iter()
            .any(|(text, _)| text == "Volume strokes (1)")
    );
    let before = doc.current.clone();
    doc.current.selected = add_shape(
        &mut doc.current.project,
        None,
        Shape::Sphere { radius: 0.5 },
        Vec3::ZERO,
    )
    .into();
    doc.record(before);
    let Row::Shape { primitive, .. } = doc.current.project.rows[0] else {
        panic!()
    };
    assert_eq!(primitive.center, Vec3::new(4., 0.5, 0.));
    assert!(doc.undo());
    assert!(!doc.dirty() && !doc.current.project.is_empty());
    assert_eq!(doc.current.project.brush_strokes, strokes);
    assert!(doc.redo());
    assert_eq!(doc.current.project.brush_strokes, strokes);
}

#[test]
fn duplicate_in_place_has_one_undo_and_independent_member_controls() {
    use oxyshape_core::{
        Axis,
        sdf::{BlendProfile, OperandSymmetry, SplinePoints},
    };
    let mut project = Project::default();
    let controls = SplinePoints::new(&[Vec3::ZERO, Vec3::X])
        .unwrap()
        .with_radii(&[0.1, 0.25])
        .unwrap();
    let Row::Shape {
        primitive, style, ..
    } = &mut project.rows[1]
    else {
        unreachable!()
    };
    primitive.shape = Shape::Spline {
        controls,
        radius: 0.2,
        degrees: Vec3::Y * 38.,
    };
    primitive.local_scale = Vec3::new(1.4, 0.6, 1.);
    primitive.enabled = false;
    primitive.symmetry = OperandSymmetry::Radial {
        axis: Axis::Z,
        repetitions: 3,
    };
    primitive.blend_profile = BlendProfile::Chamfer;
    primitive.blend = 0.1;
    style.color = Some([23, 201, 156]);
    assert!(project.group_with_next(0));
    let mut doc = Session::new(project.clone(), None, "Sweep".into(), false);
    doc.current.selected = Some(Selection::new(0, Some(1))).into();
    doc.current.spline_point = 1;
    assert!(doc.duplicate());
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::new(0, Some(2)))
    );
    assert_eq!(doc.current.spline_point, 1);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::new(0, Some(1)))
    );
    assert_eq!(doc.current.project, project);
    assert!(doc.redo());
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::new(0, Some(2)))
    );
    let Row::Group { members, .. } = &mut doc.current.project.rows[0] else {
        unreachable!()
    };
    assert_eq!(members[1], members[2]);
    let original = members[1].clone();
    let Shape::Spline { controls, .. } = &mut members[2].primitive_mut().unwrap().shape else {
        unreachable!()
    };
    controls.as_mut_slice()[0].y = 0.33;
    assert!(controls.set_radius(1, 0.38, 0.2));
    members[2].style_mut().color = None;
    assert_eq!(members[1], original);
    assert_ne!(members[1], members[2]);
}

#[test]
fn duplicate_group_is_atomic_at_slot_and_nested_symmetry_limits() {
    use oxyshape_core::{
        Axis,
        sdf::{MAX_SHAPES, OperandSymmetry},
    };
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    let Row::Group { group, members, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.symmetry = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 10,
    };
    members[1].primitive_mut().unwrap().symmetry = OperandSymmetry::Radial {
        axis: Axis::Y,
        repetitions: 10,
    };
    assert!(project.valid());
    let mut doc = Session::new(project.clone(), None, "Budget".into(), false);
    assert!(!doc.duplicate());
    assert!(!doc.dirty() && !doc.can_undo());
    assert_eq!(doc.current.project, project);
    let Row::Group { group, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    group.enabled = false;
    assert_eq!(project.duplicate(0, None), Some((1, None)));
    assert_eq!(project.rows[0], project.rows[1]);
    while project.shape_count() < MAX_SHAPES - 1 {
        project.duplicate(0, Some(0)).unwrap();
    }
    let before = project.clone();
    assert!(project.duplicate(1, None).is_none());
    assert!(project.duplicate(1, Some(45)).is_none());
    assert_eq!(project, before);
    assert!(project.duplicate(0, Some(0)).is_some());
    assert!(project.duplicate(0, Some(0)).is_none());
}

fn grouped() -> Session {
    let mut project = Project::default();
    assert!(project.group_with_next(0));
    Session::new(project, None, "Groups".into(), false)
}

fn click(ctx: &Context, doc: &mut Session, label: &str) {
    modified_click(ctx, doc, label, egui::Modifiers::NONE);
}

fn modified_click(ctx: &Context, doc: &mut Session, label: &str, modifiers: egui::Modifiers) {
    let pos = frame(ctx, doc, vec![])
        .into_iter()
        .find(|(text, _)| text == label)
        .unwrap()
        .1;
    for pressed in [true, false] {
        let event = Event::PointerButton {
            pos,
            pressed,
            modifiers,
            button: egui::PointerButton::Primary,
        };
        frame(
            ctx,
            doc,
            vec![
                Event::ModifiersChanged(modifiers),
                Event::PointerMoved(pos),
                event,
            ],
        );
    }
}

fn labels(ctx: &Context, doc: &mut Session) -> Vec<String> {
    frame(ctx, doc, vec![])
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn folding_a_selected_member_selects_the_header_without_editing_the_model() {
    let ctx = Context::default();
    let mut doc = grouped();
    let original = doc.current.project.clone();
    let visible = labels(&ctx, &mut doc);
    for label in ["2 members", "Add", "Subtract"] {
        assert!(visible.iter().any(|t| t == label));
    }
    assert!(!visible.iter().any(|t| t == "Collapse all"));
    click(&ctx, &mut doc, "Cylinder");
    assert_eq!(
        doc.current.selected.single(),
        Some(Selection::new(0, Some(1)))
    );
    click(&ctx, &mut doc, "▼");
    assert_eq!(doc.current.selected.single(), Some(Selection::new(0, None)));
    let hidden = labels(&ctx, &mut doc);
    assert!(hidden.iter().any(|t| t == "▶"));
    assert!(!hidden.iter().any(|t| t == "Cylinder" || t == "Rounded box"));
    assert_eq!(doc.current.project, original);
    assert!(!doc.dirty() && !doc.can_undo());
    let before = doc.current.clone();
    doc.current.selected = add_shape(
        &mut doc.current.project,
        doc.current.selected.single(),
        Shape::Sphere { radius: 0.5 },
        Vec3::ZERO,
    )
    .into();
    doc.record(before);
    assert!(labels(&ctx, &mut doc).iter().any(|t| t == "Sphere"));
    assert!(doc.undo() && !doc.can_undo());
    click(&ctx, &mut doc, "▼");
    assert!(doc.redo());
    assert!(labels(&ctx, &mut doc).iter().any(|t| t == "Sphere"));
}

#[test]
fn duplicated_groups_fold_independently_and_bulk_actions_leave_history_intact() {
    let ctx = Context::default();
    let mut doc = grouped();
    click(&ctx, &mut doc, "▼");
    assert!(doc.duplicate());
    let folded = |doc: &Session| {
        doc.current
            .groups
            .iter()
            .map(|g| g.get())
            .collect::<Vec<_>>()
    };
    assert_eq!(folded(&doc), [true, true]);
    click(&ctx, &mut doc, "▶");
    assert_eq!(folded(&doc), [false, true]);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(folded(&doc), [false]);
    assert!(doc.redo());
    click(&ctx, &mut doc, "Cylinder");
    click(&ctx, &mut doc, "Collapse all");
    assert_eq!(doc.current.selected.single(), Some(Selection::new(0, None)));
    assert_eq!(folded(&doc), [true, true]);
    click(&ctx, &mut doc, "Expand all");
    assert_eq!(folded(&doc), [false, false]);
    assert!(doc.undo() && !doc.can_undo() && !doc.dirty());
}

#[test]
fn folded_group_moves_as_a_unit_and_keeps_its_state_through_history() {
    let ctx = Context::default();
    let mut doc = grouped();
    assert!(doc.duplicate());
    let Row::Group { group, .. } = &mut doc.current.project.rows[1] else {
        unreachable!()
    };
    group.enabled = false;
    add_shape(
        &mut doc.current.project,
        None,
        Shape::Sphere { radius: 0.4 },
        Vec3::ZERO,
    )
    .unwrap();
    let original = doc.current.project.clone();
    click(&ctx, &mut doc, "▼");
    drag(&ctx, &mut doc, "Group", "Sphere", 8., false);
    assert_eq!(doc.current.project.rows[2], original.rows[0]);
    assert!(doc.current.groups.at(&doc.current.project, 2).get());
    assert!(!doc.current.groups.at(&doc.current.project, 0).get());
    assert!(doc.undo());
    assert_eq!(doc.current.project, original);
    assert!(doc.current.groups.at(&original, 0).get());
    assert!(doc.redo());
    let s = &mut doc.current;
    assert_eq!(
        step(&mut s.project, &mut s.groups, Selection::new(2, None), -2),
        Some(Selection::new(0, None))
    );
    assert!(s.groups.at(&s.project, 0).get());
    crate::editor::remove(&mut s.project, &mut s.groups, Selection::new(0, None));
    assert_eq!(s.groups.iter().count(), 1);
    assert!(!s.groups.at(&s.project, 0).get());
}

#[test]
fn independent_array_groups_inherit_the_fold_and_expand_separately() {
    let ctx = Context::default();
    let mut doc = grouped();
    *doc.current.project.array_mut(0, None).unwrap() = Some(oxyshape_core::LinearArray {
        enabled: true,
        count: 3,
        spacing: Vec3::X,
        space: oxyshape_core::ArraySpace::World,
    });
    click(&ctx, &mut doc, "▼");
    click(&ctx, &mut doc, "Make independent");
    assert_eq!(doc.current.project.rows.len(), 3);
    assert_eq!(
        labels(&ctx, &mut doc).iter().filter(|t| *t == "▶").count(),
        3
    );
    click(&ctx, &mut doc, "▶");
    assert_eq!(
        labels(&ctx, &mut doc).iter().filter(|t| *t == "▶").count(),
        2
    );
    assert!(doc.undo() && !doc.can_undo());
    assert!(labels(&ctx, &mut doc).iter().any(|t| t == "Group ×3"));
    assert!(doc.redo());
    assert_eq!(
        labels(&ctx, &mut doc).iter().filter(|t| *t == "▶").count(),
        2
    );
}

#[test]
fn named_rows_remain_drag_targets_and_keep_their_details() {
    let ctx = Context::default();
    let mut project = Project::default();
    project.rename(0, None, "Housing").unwrap();
    project.rename(1, None, "Bore").unwrap();
    let mut doc = Session::new(project, None, "Test".into(), false);
    drag(&ctx, &mut doc, "Bore", "Housing", 0.0, false);
    doc.current.project.rename(0, None, "Bracket").unwrap();
    let labels = frame(&ctx, &mut doc, vec![]);
    for label in ["Bracket", "2 members", "Housing", "Bore", "Subtract"] {
        assert!(labels.iter().any(|(text, _)| text == label), "{label}");
    }
}

#[test]
fn nested_selection_reveals_ancestors_and_subtrees_edit_in_one_step() {
    let ctx = Context::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../oxyshape-core/tests/data/nested-groups-v29.oxb");
    let p = oxyshape_core::open_brush_recipes(&path)
        .unwrap()
        .remove(0)
        .project;
    let mut doc = Session::new(p.clone(), None, "Plate".into(), false);
    let cutter = Selection::root(0).child(0).child(1);
    click(&ctx, &mut doc, "Collapse all");
    assert!(doc.current.groups.iter().all(|g| g.get()));
    doc.current.selected = Some(cutter.child(0)).into();
    labels(&ctx, &mut doc);
    assert!(doc.current.groups.iter().all(|g| !g.get()));
    doc.current.selected = Some(cutter).into();
    assert!(doc.duplicate());
    let copy = cutter.sibling(2);
    assert_eq!(doc.current.selected.single(), Some(copy));
    assert_eq!(copy.get(&doc.current.project), cutter.get(&p));
    assert_eq!(doc.current.groups.iter().count(), 4);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, p);
    assert!(doc.redo());
    let s = &mut doc.current;
    assert_eq!(step(&mut s.project, &mut s.groups, copy, -1), Some(cutter));
    assert_eq!(
        s.groups.promote(&mut s.project, cutter),
        Some(Selection::root(0).child(1))
    );
    crate::editor::remove(
        &mut s.project,
        &mut s.groups,
        Selection::root(0).child(1).child(0),
    );
    assert_eq!(s.groups.iter().count(), 3);
    assert_eq!(s.project, p);
}

#[test]
fn grouping_selected_siblings_stops_at_three_levels() {
    let mut doc = grouped();
    for _ in 0..2 {
        let before = doc.current.clone();
        let id = Selection::root(0);
        assert!(id.child(0).group(&mut doc.current.project));
        doc.current.groups.insert(&doc.current.project, id.child(0));
        assert!(
            add_shape(
                &mut doc.current.project,
                Some(id),
                Shape::Sphere { radius: 0.1 },
                Vec3::ZERO
            )
            .is_some()
        );
        doc.record(before);
    }
    let before = doc.current.project.clone();
    assert!(!Selection::root(0).child(0).group(&mut doc.current.project));
    assert_eq!(doc.current.project, before);
    assert!(doc.undo() && doc.redo());
    assert_eq!(doc.current.project, before);
}

#[test]
fn drag_group_headers_preserves_both_subtrees_and_their_fold_states() {
    let ctx = Context::default();
    let mut doc = grouped();
    assert!(doc.duplicate());
    doc.current.project.rename(0, None, "Front").unwrap();
    doc.current.project.rename(1, None, "Rear").unwrap();
    let before = doc.current.project.clone();
    click(&ctx, &mut doc, "Collapse all");
    drag(&ctx, &mut doc, "Rear", "Front", 0., false);
    assert_eq!(doc.current.project.rows[0].members(), before.rows);
    assert_eq!(
        doc.current
            .groups
            .iter()
            .map(|g| g.get())
            .collect::<Vec<_>>(),
        [false, true, true]
    );
    assert_eq!(doc.current.selected.single(), Some(Selection::root(0)));
    assert!(doc.undo());
    assert_eq!(doc.current.project, before);
    assert!(doc.redo());
    assert_eq!(doc.current.project.rows.len(), 1);
}

#[test]
fn modified_clicks_and_folding_leave_other_selections_and_history_intact() {
    let ctx = Context::default();
    let mut p = Project::default();
    assert!(p.group_with_next(0));
    p.rows.push(p.rows[0].clone());
    p.rows[1].rename("Back").unwrap();
    let mut doc = Session::new(p, None, "Pair".into(), false);
    click(&ctx, &mut doc, "Rounded box");
    modified_click(&ctx, &mut doc, "Cylinder", egui::Modifiers::SHIFT);
    assert_eq!(doc.current.selected.len(), 2);
    modified_click(&ctx, &mut doc, "Back", egui::Modifiers::COMMAND);
    assert_eq!(doc.current.selected.len(), 3);
    click(&ctx, &mut doc, "▼");
    assert_eq!(doc.current.selected.len(), 2);
    assert!(doc.current.selected.contains(Selection::root(0)));
    assert_eq!(doc.current.selected.active(), Some(Selection::root(1)));
    modified_click(&ctx, &mut doc, "Back", egui::Modifiers::COMMAND);
    assert_eq!(doc.current.selected.single(), Some(Selection::root(0)));
    assert!(!doc.dirty() && !doc.can_undo());
}
