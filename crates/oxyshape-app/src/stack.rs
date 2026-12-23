//! Shape stack gestures. Only the release commits an edit to the document.

mod find;
mod groups;
mod rename;
pub use find::Find;
pub use groups::{Groups, Locks};
pub use rename::Rename;

use crate::{
    editor::{Selection, primitive_name},
    selection::SelectionSet,
};
use eframe::egui::{self, Rect, pos2, vec2};
use glam::Vec3;
use oxyshape_core::{
    Project, Row,
    sdf::{BrushOperation, ChiselProfile, MAX_POSITION, Operation, Primitive, Shape},
};

pub fn add_shape(
    project: &mut Project,
    groups: &mut Groups,
    selected: Option<Selection>,
    shape: Shape,
    target: Vec3,
) -> Option<Selection> {
    let group = selected.and_then(|id| match id.get(project)? {
        Row::Group { group, .. } => Some(group),
        _ => match id.parent()?.get(project)? {
            Row::Group { group, .. } => Some(group),
            _ => None,
        },
    });
    let center = match group {
        Some(g) => g.pivot,
        None if project.rows.is_empty() => {
            // A volume can start with a mesh or just a path of additive strokes.
            let bounds = project.recipe().bounds();
            if bounds.is_empty() {
                Vec3::ZERO
            } else {
                bounds
                    .center()
                    .with_y(bounds.max.y)
                    .clamp(Vec3::splat(-MAX_POSITION), Vec3::splat(MAX_POSITION))
            }
        }
        None => target + Vec3::new(0.70, 0.20, 0.30),
    };
    let primitive = Primitive::new(shape, center, Operation::Add);
    let slot = match selected {
        Some(id) => match id.get(project)? {
            Row::Group { members, .. } => id.child(members.len()),
            _ => id.sibling(id.index() + 1),
        },
        None => Selection::root(project.rows.len()),
    };
    let id = slot.insert(project, primitive.into())?;
    groups.insert(project, id);
    Some(id)
}

fn array_label(name: &str, array: Option<oxyshape_core::LinearArray>) -> std::borrow::Cow<'_, str> {
    match array {
        Some(a) if a.enabled => format!("{name} ×{}", a.count).into(),
        Some(_) => format!("{name} (array off)").into(),
        None => name.into(),
    }
}

fn operation_name(operation: Operation, paint_only: bool, named: bool) -> &'static str {
    if paint_only {
        return "Color only";
    }
    match operation {
        Operation::Add => "Add",
        Operation::Subtract => "Subtract",
        Operation::Intersect => "Intersect",
        Operation::Push { .. } => "Clearance cut",
        Operation::RetainedPush { .. } => "Push",
        Operation::Emboss { .. } => "Emboss",
        Operation::Engrave { .. } => "Engrave",
        Operation::Shell { .. } if named => "Shell",
        Operation::Shell { .. } => "",
    }
}

fn selection_id() -> egui::Id {
    egui::Id::unique("stack_selection")
}

struct Interaction {
    locks: Locks,
    click: Option<(Selection, bool)>,
}

pub fn list(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: &mut SelectionSet,
    groups: &mut Groups,
    hovered: Option<Selection>,
) -> bool {
    if let Some(base) = &project.source {
        ui.strong("Converted mesh")
            .on_hover_text("Fixed mesh base. Add shapes below to edit the result.");
        ui.weak(format!(
            "{} triangles · Sampled preview at {}",
            base.0.triangles().len(),
            project.sample_resolution()
        ));
    } else if project.is_empty() {
        ui.label("Add a shape to begin.");
        return false;
    }
    let selection_id = selection_id();
    let reveal = ui.data_mut(|data| {
        let previous = data.get_temp::<Option<Selection>>(selection_id);
        data.insert_temp(selection_id, selected.active());
        previous != Some(selected.active())
    });
    let mut click = Interaction {
        locks: groups.locks(project),
        click: None,
    };
    let targets = rows(ui, project, selected, groups, &mut click);
    if let Some(id) = hovered {
        // Hover never expands or scrolls a group. Mark the visible header
        // when the targeted member is folded away.
        let find = |s| targets.iter().find(|(target, _)| *target == s);
        if let Some((_, rect)) = find(id).or_else(|| id.ancestors().find_map(find)) {
            let mut highlight = *rect;
            highlight.set_height(ROW_HEIGHT);
            ui.painter().rect_stroke(
                highlight,
                4.,
                (1.5, crate::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
    }
    if reveal
        && let Some((_, rect)) = targets
            .iter()
            .find(|(id, _)| Some(*id) == selected.active())
    {
        // For expanded groups, reveal the header rather than the entire block.
        let mut header = *rect;
        header.set_height(ROW_HEIGHT);
        ui.scroll_to_rect(header, None);
    }
    let strokes = project.brush_strokes.as_slice();
    if !strokes.is_empty() {
        ui.collapsing(format!("Volume strokes ({})", strokes.len()), |ui| {
            ui.weak("Replayed after shapes. Edit strokes in OxyBrush.");
            for (i, stroke) in strokes.iter().enumerate() {
                ui.label(format!("{}. {}", i + 1, stroke_name(stroke.operation)));
            }
        });
        if project.source.is_none() {
            ui.weak(format!(
                "Sampled preview at {}",
                project.sample_resolution()
            ));
        }
    }
    if let Some(source) = egui::DragAndDrop::payload::<Selection>(ui.ctx())
        && let Some(drop) = drop_target(ui, project, *source, &targets, &click.locks)
        && ui.input(|i| i.pointer.primary_released())
        && let Some(next) = drop.apply(project, groups, *source)
    {
        selected.pick(Some(next), false);
    }
    if let Some((id, double)) = click.click {
        let mods = ui.input(|i| i.modifiers);
        if mods.shift {
            selected.range(id, targets.iter().map(|(id, _)| *id));
        } else {
            selected.pick(Some(id), mods.command);
        }
        ui.ctx().request_repaint();
        return double && !mods.shift && !mods.command;
    }
    false
}

fn group_label(operation: Operation) -> &'static str {
    if matches!(operation, Operation::Shell { .. }) {
        "Shell (group)"
    } else {
        "Group"
    }
}

fn rows(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: &mut SelectionSet,
    groups: &Groups,
    click: &mut Interaction,
) -> Vec<(Selection, Rect)> {
    let mut targets = Vec::new();
    let mut views = groups.iter();
    fn level<'a>(
        ui: &mut egui::Ui,
        rows: &mut [Row],
        first: Selection,
        selected: &mut SelectionSet,
        views: &mut impl Iterator<Item = &'a std::cell::Cell<bool>>,
        targets: &mut Vec<(Selection, Rect)>,
        click: &mut Interaction,
    ) {
        for (index, row) in rows.iter_mut().enumerate() {
            let id = first.sibling(index);
            let rect = match row {
                Row::Shape {
                    primitive,
                    name,
                    array,
                    style,
                    ..
                } => row_ui(
                    ui,
                    selected,
                    id,
                    &array_label(
                        name.as_deref().unwrap_or_else(|| primitive_name(primitive)),
                        *array,
                    ),
                    operation_name(primitive.operation, style.paint_only, name.is_some()),
                    &mut primitive.enabled,
                    click,
                ),
                Row::Group {
                    group,
                    name,
                    members,
                    array,
                    ..
                } => {
                    let label = name
                        .as_deref()
                        .unwrap_or_else(|| group_label(group.operation));
                    let collapsed = views.next().expect("group view");
                    let contains = selected.iter().any(|s| s != id && id.contains(s));
                    if contains {
                        collapsed.set(false);
                    }
                    let count = members.len();
                    let summary =
                        if name.is_some() && matches!(group.operation, Operation::Shell { .. }) {
                            format!("Shell · {count}")
                        } else if count == 1 {
                            "1 member".to_owned()
                        } else {
                            format!("{count} members")
                        };
                    let header = ui
                        .horizontal(|ui| {
                            if groups::disclosure(ui, collapsed) && contains {
                                selected.fold(Some(id));
                            }
                            row_ui(
                                ui,
                                selected,
                                id,
                                &array_label(label, *array),
                                &summary,
                                &mut group.enabled,
                                click,
                            )
                        })
                        .response
                        .rect;
                    if collapsed.get() {
                        fn skip(rows: &[Row]) -> usize {
                            rows.iter()
                                .map(|r| match r {
                                    Row::Shape { .. } => 0,
                                    Row::Group { members, .. } => 1 + skip(members),
                                })
                                .sum()
                        }
                        for _ in 0..skip(members) {
                            views.next();
                        }
                        header
                    } else {
                        let children = ui.scope(|ui| {
                            ui.spacing_mut().indent = if id.parent().is_some() { 14. } else { 22. };
                            ui.indent(("members", id), |ui| {
                                level(ui, members, id.child(0), selected, views, targets, click)
                            });
                        });
                        header.union(children.response.rect)
                    }
                }
            };
            targets.push((id, rect));
        }
    }
    level(
        ui,
        &mut project.rows,
        Selection::root(0),
        selected,
        &mut views,
        &mut targets,
        click,
    );
    targets
}

fn stroke_name(op: BrushOperation) -> &'static str {
    match op {
        BrushOperation::Add => "Add volume",
        BrushOperation::Subtract => "Carve volume",
        BrushOperation::Smooth => "Smooth volume",
        BrushOperation::DepthCarve => "Depth carve",
        BrushOperation::PaintMask => "Paint mask",
        BrushOperation::EraseMask => "Erase mask",
        BrushOperation::ClearMask => "Clear mask",
        BrushOperation::Chisel(ChiselProfile::Flat) => "Flat chisel",
        BrushOperation::Chisel(ChiselProfile::VGroove) => "V-groove chisel",
        BrushOperation::HeightAdd => "Height add",
        BrushOperation::Grab => "Grab volume",
        BrushOperation::AddClay => "Add clay",
    }
}

const ROW_HEIGHT: f32 = 24.;

fn row_ui(
    ui: &mut egui::Ui,
    selected: &mut SelectionSet,
    id: Selection,
    name: &str,
    detail: &str,
    enabled: &mut bool,
    click: &mut Interaction,
) -> Rect {
    ui.push_id(("operand", id), |ui| {
        ui.horizontal(|ui| {
            let protected = click.locks.protects(id);
            let direct = click.locks.direct(id);
            ui.add_enabled(!protected, egui::Checkbox::without_text(enabled))
                .on_hover_text(format!("Enable {name}"));
            let grip = egui::Atom::paint(vec2(10., 12.), move |ui, args| {
                if protected {
                    let center = args.rect.center();
                    let color = if direct { crate::ACCENT } else { ui.visuals().text_color() };
                    ui.painter().circle_stroke(center - vec2(0., 2.), 3., (1.5, color));
                    ui.painter().rect_filled(
                        Rect::from_center_size(center + vec2(0., 2.), vec2(9., 7.)),
                        1.,
                        color,
                    );
                    return;
                }
                for y in [-4.0, 0.0, 4.0] {
                    for x in [-2.0, 2.0] {
                        ui.painter().circle_filled(
                            args.rect.center() + vec2(x, y),
                            1.2,
                            ui.visuals().weak_text_color(),
                        );
                    }
                }
            });
            let active = selected.multi() && selected.active() == Some(id);
            let button = egui::Button::selectable(selected.contains(id), name)
                .truncate()
                .right_text((
                    egui::RichText::new(detail)
                        .size(11.)
                        .color(ui.visuals().text_color().gamma_multiply(0.82)),
                    grip,
                ))
                .sense(egui::Sense::click_and_drag());
            let response = ui
                .add_sized([ui.available_width(), ROW_HEIGHT], button)
                .on_hover_cursor(if protected || selected.multi() {
                    egui::CursorIcon::PointingHand
                } else {
                    egui::CursorIcon::Grab
                })
                .on_hover_ui(|ui| {
                    ui.strong(format!("{name}  {detail}"));
                    let toggle = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
                    ui.label(format!("{toggle}-click to toggle · Shift-click for a range"));
                    if protected {
                        ui.label("Locked. Select the locked row to unlock it.");
                        return;
                    }
                    ui.label("Double-click to rename (F2)");
                    if active {
                        ui.label("Active object for alignment and local axes.");
                    }
                    if selected.multi() {
                        ui.label("Select one row to drag it.");
                    } else {
                        ui.label("Drag between siblings to reorder. Drop on a sibling header to group the pair.");
                    }
                });
            if active {
                let center = response.rect.left_center() + vec2(1., 0.);
                ui.painter().vline(center.x, center.y - 7. ..=center.y + 7., (2., crate::ACCENT));
            }
            if response.clicked() {
                click.click = Some((id, !protected && response.double_clicked()));
            }
            if !protected && !selected.multi() && response.drag_started_by(egui::PointerButton::Primary) {
                response.dnd_set_drag_payload(id);
            }
            response.rect
        })
        .inner
    })
    .inner
}

enum StackDrop {
    Move(usize),
    Group(usize),
}

fn drop_target(
    ui: &mut egui::Ui,
    project: &Project,
    source: Selection,
    targets: &[(Selection, Rect)],
    locks: &Locks,
) -> Option<StackDrop> {
    let pointer = ui.input(|i| i.pointer.interact_pos())?;
    let clip = ui.clip_rect();
    if !ui.rect_contains_pointer(clip) {
        return None;
    }
    if ui.input(|i| i.pointer.primary_down()) {
        let delta = if pointer.y < clip.top() + 14.0 {
            4.0
        } else if pointer.y > clip.bottom() - 14.0 {
            -4.0
        } else {
            0.0
        };
        if delta != 0.0 {
            ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
            ui.ctx().request_repaint();
        }
    }
    let &(target, rect) = targets.iter().find(|(id, rect)| {
        let same_stack = source.parent() == id.parent();
        same_stack
            && rect
                .expand2(vec2(0.0, ui.spacing().item_spacing.y * 0.5))
                .contains(pointer)
    })?;
    if target == source {
        return None;
    }
    let stroke = egui::Stroke::new(2.0, crate::ACCENT);
    let mut header = rect;
    header.set_height(ROW_HEIGHT);
    if !locks.protects(target)
        && source.can_group_with(project, target)
        && (pointer.y - header.center().y).abs() <= ROW_HEIGHT * 0.25
    {
        let rect = header;
        ui.painter()
            .rect_stroke(rect, 4, stroke, egui::StrokeKind::Inside);
        ui.painter().text(
            rect.right_center() - vec2(24.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            "Group",
            egui::FontId::proportional(12.0),
            crate::ACCENT,
        );
        return Some(StackDrop::Group(target.index()));
    }
    let after = pointer.y >= rect.center().y;
    let from = source.index();
    let slot = target.index() + usize::from(after);
    let to = slot - usize::from(from < slot);
    if from == to {
        return None;
    }
    let y = if after { rect.bottom() } else { rect.top() };
    ui.painter().hline(rect.x_range(), y, stroke);
    ui.painter()
        .circle_filled(pos2(rect.left(), y), 3.0, crate::ACCENT);
    Some(StackDrop::Move(to))
}

pub fn step(
    project: &mut Project,
    groups: &mut Groups,
    source: Selection,
    direction: isize,
) -> Option<Selection> {
    let index = source.index();
    StackDrop::Move(index.checked_add_signed(direction)?).apply(project, groups, source)
}

impl StackDrop {
    fn apply(
        self,
        project: &mut Project,
        groups: &mut Groups,
        source: Selection,
    ) -> Option<Selection> {
        let locks = groups.locks(project);
        if locks.protects(source) {
            return None;
        }
        match self {
            Self::Move(to) => {
                groups.move_row(project, source, to)?;
                Some(source.sibling(to))
            }
            Self::Group(target)
                if target != source.index() && !locks.protects(source.sibling(target)) =>
            {
                let row = source.index();
                let first = target - usize::from(row < target);
                let header = source.sibling(first);
                let mut grouped = project.clone();
                let mut views = groups.clone();
                views.move_row(
                    &mut grouped,
                    source,
                    if row < target { first } else { first + 1 },
                )?;
                if !header.group(&mut grouped) {
                    return None;
                }
                *project = grouped;
                views.insert(project, header);
                *groups = views;
                Some(header)
            }
            _ => None,
        }
    }
}

fn move_to<T>(items: &mut Vec<T>, from: usize, to: usize) -> Option<()> {
    if from >= items.len() || to >= items.len() {
        return None;
    }
    let item = items.remove(from);
    items.insert(to, item);
    Some(())
}

#[cfg(test)]
mod tests;
