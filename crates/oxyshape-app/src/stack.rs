//! Shape stack gestures. Only the release commits an edit to the document.

use crate::editor::{Selection, primitive_name};
use eframe::egui::{self, Rect, pos2, vec2};
use glam::Vec3;
use oxyshape_core::{
    Project, Row,
    sdf::{BrushOperation, ChiselProfile, MAX_POSITION, Operation, Primitive, Shape},
};

pub fn add_shape(
    project: &mut Project,
    selected: Option<Selection>,
    shape: Shape,
    target: Vec3,
) -> Option<Selection> {
    let group = selected.and_then(|Selection(row, _)| match project.rows.get(row)? {
        Row::Group { group, .. } => Some((row, group.pivot)),
        Row::Shape { .. } => None,
    });
    let center = match group {
        Some((_, pivot)) => pivot,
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
    let (row, child) = match (selected, group) {
        // A selected header still adds to the end of that group.
        (Some(Selection(_, None)), Some((row, _))) => project.add(primitive, Some(row)),
        (Some(Selection(row, child)), _) => project.insert_after(primitive, row, child),
        (None, _) => project.add(primitive, None),
    }?;
    Some(Selection(row, child))
}

fn array_label(name: &str, array: Option<oxyshape_core::LinearArray>) -> std::borrow::Cow<'_, str> {
    match array {
        Some(a) if a.enabled => format!("{name} ×{}", a.count).into(),
        Some(_) => format!("{name} (array off)").into(),
        None => name.into(),
    }
}

pub fn list(ui: &mut egui::Ui, project: &mut Project, selected: &mut Option<Selection>) {
    if let Some(base) = &project.source {
        ui.strong("Converted mesh")
            .on_hover_text("Fixed source from OxyBrush. Add shapes below to edit the result.");
        ui.weak(format!(
            "{} triangles · Sampled preview at {}",
            base.0.triangles().len(),
            project.sample_resolution()
        ));
    } else if project.is_empty() {
        ui.label("Add a shape to begin.");
        return;
    }
    let mut targets = Vec::new();
    for (index, row) in project.rows.iter_mut().enumerate() {
        let parent = Selection(index, None);
        match row {
            Row::Shape {
                primitive, array, ..
            } => {
                let rect = row_ui(
                    ui,
                    selected,
                    parent,
                    &array_label(primitive_name(primitive), *array),
                    &mut primitive.enabled,
                );
                targets.push((parent, rect));
            }
            Row::Group {
                group,
                members,
                array,
                ..
            } => {
                let label = if matches!(group.operation, Operation::Shell { .. }) {
                    "Shell (group)"
                } else {
                    "Group"
                };
                let header = row_ui(
                    ui,
                    selected,
                    parent,
                    &array_label(label, *array),
                    &mut group.enabled,
                );
                let children = ui.indent(("members", index), |ui| {
                    for (child, member) in members.iter_mut().enumerate() {
                        let id = Selection(index, Some(child));
                        let rect = row_ui(
                            ui,
                            selected,
                            id,
                            &array_label(primitive_name(&member.primitive), member.array),
                            &mut member.primitive.enabled,
                        );
                        targets.push((id, rect));
                    }
                });
                // A group and its children occupy one slot in the parent stack.
                targets.push((parent, header.union(children.response.rect)));
            }
        }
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
        && let Some(drop) = drop_target(ui, project, *source, &targets)
        && ui.input(|i| i.pointer.primary_released())
        && let Some(next) = drop.apply(project, *source)
    {
        *selected = Some(next);
    }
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

fn row_ui(
    ui: &mut egui::Ui,
    selected: &mut Option<Selection>,
    id: Selection,
    name: &str,
    enabled: &mut bool,
) -> Rect {
    ui.push_id(("operand", id), |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(enabled, "")
                .on_hover_text(format!("Enable {name}"));
            let button = egui::Button::selectable(*selected == Some(id), name)
                .right_text("")
                .sense(egui::Sense::click_and_drag());
            let response = ui
                .add_sized([ui.available_width(), 24.0], button)
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(if id.1.is_some() {
                    "Drag to reorder within this group"
                } else {
                    "Drag between rows to reorder. Drop a shape on another shape to group them."
                });
            if response.clicked() {
                *selected = Some(id);
            }
            if response.drag_started_by(egui::PointerButton::Primary) {
                response.dnd_set_drag_payload(id);
            }
            let grip = response.rect.right_center() - vec2(12.0, 0.0);
            let color = ui.visuals().weak_text_color();
            for y in [-4.0, 0.0, 4.0] {
                for x in [-2.0, 2.0] {
                    ui.painter().circle_filled(grip + vec2(x, y), 1.2, color);
                }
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
        let same_stack = match (source.1, id.1) {
            (None, None) => true,
            (Some(_), Some(_)) => source.0 == id.0,
            _ => false,
        };
        same_stack
            && rect
                .expand2(vec2(0.0, ui.spacing().item_spacing.y * 0.5))
                .contains(pointer)
    })?;
    if target == source {
        return None;
    }
    let stroke = egui::Stroke::new(2.0, crate::ACCENT);
    let operand = |row| {
        matches!(project.rows.get(row), Some(Row::Shape { primitive, .. })
        if !matches!(primitive.operation, Operation::Shell { .. }))
    };
    if source.1.is_none()
        && operand(source.0)
        && operand(target.0)
        && (pointer.y - rect.center().y).abs() <= rect.height() * 0.25
    {
        ui.painter()
            .rect_stroke(rect, 4, stroke, egui::StrokeKind::Inside);
        ui.painter().text(
            rect.right_center() - vec2(24.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            "Group",
            egui::FontId::proportional(12.0),
            crate::ACCENT,
        );
        return Some(StackDrop::Group(target.0));
    }
    let after = pointer.y >= rect.center().y;
    let from = source.1.unwrap_or(source.0);
    let slot = target.1.unwrap_or(target.0) + usize::from(after);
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

pub fn step(project: &mut Project, source: Selection, direction: isize) -> Option<Selection> {
    let index = source.1.unwrap_or(source.0);
    StackDrop::Move(index.checked_add_signed(direction)?).apply(project, source)
}

impl StackDrop {
    fn apply(self, project: &mut Project, source: Selection) -> Option<Selection> {
        let Selection(row, child) = source;
        match (self, child) {
            (Self::Move(to), None) => {
                move_to(&mut project.rows, row, to)?;
                Some(Selection(to, None))
            }
            (Self::Move(to), Some(index)) => {
                let Row::Group { members, .. } = project.rows.get_mut(row)? else {
                    return None;
                };
                move_to(members, index, to)?;
                Some(Selection(row, Some(to)))
            }
            (Self::Group(target), None) if target != row => {
                // Keep the pair's original Boolean order, even when the first
                // shape was dragged down onto its cutter.
                let first = target - usize::from(row < target);
                let mut grouped = project.clone();
                move_to(
                    &mut grouped.rows,
                    row,
                    if row < target { first } else { first + 1 },
                )?;
                if !grouped.group_with_next(first) {
                    return None;
                }
                *project = grouped;
                Some(Selection(first, None))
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
