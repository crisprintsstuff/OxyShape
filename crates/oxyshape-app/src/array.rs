use eframe::egui;
use glam::Vec3;
use oxyshape_core::{ArraySpace, LinearArray, Project, sdf::MAX_ARRAY_COUNT};

use crate::editor::{Selection, vector};

pub fn controls(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: Selection,
    groups: &mut crate::stack::Groups,
) {
    if !selected.has_geometry(project) {
        return;
    }
    let Selection(row, child) = selected;
    let capacity = project.array_capacity(row, child);
    let Some(slot) = project.array_mut(row, child) else {
        return;
    };
    let Some(array) = slot else {
        if ui
            .add_enabled(capacity >= 2, egui::Button::new("Add linear array"))
            .on_hover_text(
                "Repeat this operand along a line. For circular patterns use Symmetry → Radial.",
            )
            .on_disabled_hover_text("Free enough shape slots for another copy.")
            .clicked()
        {
            *slot = Some(LinearArray {
                enabled: true,
                count: 2,
                spacing: Vec3::X,
                space: ArraySpace::World,
            });
        }
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut array.enabled, "Linear array")
            .on_hover_text("Disable to show just the source and keep the settings.");
        ui.label("Count");
        // Never clamp a saved setting on re-enable. An over-budget edit is
        // rejected as a whole and the array can still be adjusted while off.
        let limit = if array.enabled {
            capacity.max(usize::from(array.count))
        } else {
            usize::from(MAX_ARRAY_COUNT)
        };
        ui.add(
            egui::DragValue::new(&mut array.count)
                .range(1..=limit as u8)
                .update_while_editing(false),
        )
        .on_hover_text("Includes the original. Each shape in a repeated group uses a slot.");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Axes");
        ui.selectable_value(&mut array.space, ArraySpace::World, "World");
        ui.selectable_value(&mut array.space, ArraySpace::Local, "Local")
            .on_hover_text("Rotate spacing with the source. Scale does not change the distance.");
    });
    // SDFM accepts any finite spacing. Validate generated centers on edit
    // without clamping disabled or count-one settings on selection.
    vector(
        ui,
        "Spacing (model units)",
        &mut array.spacing,
        f32::MIN..=f32::MAX,
        0.01,
    );
    let (convert, remove) = ui
        .horizontal_wrapped(|ui| {
            let convert = ui
                .add_enabled(array.enabled, egui::Button::new("Make independent"))
                .on_hover_text("Replace this array with separate editable rows in stack order.")
                .clicked();
            let remove = ui
                .button("Remove")
                .on_hover_text("Keep only the original and discard the array settings.")
                .clicked();
            (convert, remove)
        })
        .inner;
    if remove {
        *slot = None;
    } else if convert {
        let copies = usize::from(array.count);
        if project.make_independent(row, child) && child.is_none() {
            groups.copy_after(project, row, copies - 1);
        }
    }
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn conversion_is_one_undo_and_redo_restores_the_copies() {
        let mut p = Project::default();
        *p.array_mut(1, None).unwrap() = Some(LinearArray {
            enabled: true,
            count: 3,
            spacing: Vec3::X,
            space: ArraySpace::World,
        });
        let mut doc = Session::new(p.clone(), None, "Array".into(), false);
        doc.current.selected = Some(Selection(1, None));
        let before = doc.current.clone();
        assert!(doc.current.project.make_independent(1, None));
        doc.record(before);
        assert_eq!(doc.current.project.rows.len(), 4);
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.current.project, p);
        assert!(!doc.dirty());
        assert!(doc.redo());
        assert_eq!(doc.current.selected, Some(Selection(1, None)));
        assert_eq!(doc.current.project, p.independent_copy().unwrap());
    }
}
