use super::*;
use crate::session::Session;
use egui::{Context, Event, Pos2};

fn frame(ctx: &Context, doc: &mut Session, events: Vec<Event>) -> Vec<(String, Pos2)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 320.0))),
        events,
        ..Default::default()
    };
    let before = doc.current.clone();
    let mut output = ctx.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .max_height(194.0)
            .show(ui, |ui| {
                list(ui, &mut doc.current.project, &mut doc.current.selected);
            });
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
    assert_eq!(doc.current.selected, Some(Selection(1, None)));
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, original);

    drag(&ctx, &mut doc, "Cylinder", "Rounded box", 0.0, false);
    let mut expected = original.clone();
    assert!(expected.group_with_next(0));
    assert_eq!(doc.current.project, expected);
    assert_eq!(doc.current.selected, Some(Selection(0, None)));
    assert!(doc.undo() && !doc.can_undo());
    assert!(doc.redo());
    assert_eq!(doc.current.project, expected);

    drag(&ctx, &mut doc, "Cylinder", "Rounded box", -6.0, false);
    assert_eq!(doc.current.selected, Some(Selection(0, Some(0))));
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
            StackDrop::Group(to).apply(&mut p, Selection(from, None)),
            Some(Selection(first, None))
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
        add(&mut project, Some(Selection(0, None))),
        Selection(1, None)
    );
    assert!(project.group_with_next(0));
    assert_eq!(
        add(&mut project, Some(Selection(0, Some(0)))),
        Selection(0, Some(1))
    );
    assert_eq!(
        add(&mut project, Some(Selection(0, None))),
        Selection(0, Some(3))
    );
    assert_eq!(
        project.recipe().primitives[4].operation,
        Operation::Subtract
    );
    assert_eq!(add(&mut project, None), Selection(2, None));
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
    assert_eq!(doc.current.selected, None);
    let before = doc.current.clone();
    doc.current.selected = add_shape(
        &mut doc.current.project,
        None,
        Shape::Sphere { radius: 0.5 },
        Vec3::ZERO,
    );
    doc.record(before);
    let Row::Shape { primitive, .. } = doc.current.project.rows[0] else {
        panic!()
    };
    assert_eq!(primitive.center, Vec3::new(5., 2., 1.));
    assert!(doc.undo());
    assert!(!doc.dirty() && !doc.current.project.is_empty());
    assert_eq!(doc.current.project.shape_count(), 0);
    assert!(doc.redo());
    assert_eq!(doc.current.selected, Some(Selection(0, None)));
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
    );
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
    doc.current.selected = Some(Selection(0, Some(1)));
    doc.current.spline_point = 1;
    assert!(doc.duplicate());
    assert_eq!(doc.current.selected, Some(Selection(0, Some(2))));
    assert_eq!(doc.current.spline_point, 1);
    assert!(doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.selected, Some(Selection(0, Some(1))));
    assert_eq!(doc.current.project, project);
    assert!(doc.redo());
    assert_eq!(doc.current.selected, Some(Selection(0, Some(2))));
    let Row::Group { members, .. } = &mut doc.current.project.rows[0] else {
        unreachable!()
    };
    assert_eq!(members[1], members[2]);
    let original = members[1];
    let Shape::Spline { controls, .. } = &mut members[2].primitive.shape else {
        unreachable!()
    };
    controls.as_mut_slice()[0].y = 0.33;
    assert!(controls.set_radius(1, 0.38, 0.2));
    members[2].style.color = None;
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
    members[1].primitive.symmetry = OperandSymmetry::Radial {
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
