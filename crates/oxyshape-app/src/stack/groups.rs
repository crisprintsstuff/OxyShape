//! Group visibility belongs to the open editor, never the saved recipe.
//! Keep one handle per group in stack order. Snapshots share the handle
//! for a surviving group so undoing a model edit doesn't undo a later fold.
use std::{cell::Cell, rc::Rc};

use super::{Project, Row, Selection, egui, move_to};

#[derive(Clone, Default)]
pub struct Groups(Vec<Rc<Cell<bool>>>);

fn index(project: &Project, row: usize) -> usize {
    project.rows[..row]
        .iter()
        .filter(|r| matches!(r, Row::Group { .. }))
        .count()
}

impl Groups {
    pub fn new(project: &Project) -> Self {
        Self(
            (0..index(project, project.rows.len()))
                .map(|_| Rc::default())
                .collect(),
        )
    }

    pub fn insert(&mut self, project: &Project, row: usize) {
        self.0.insert(index(project, row), Rc::default());
    }

    pub fn copy_after(&mut self, project: &Project, row: usize, copies: usize) {
        if matches!(project.rows[row], Row::Group { .. }) {
            let i = index(project, row);
            let collapsed = self.0[i].get();
            self.0.splice(
                i + 1..i + 1,
                (0..copies).map(|_| Rc::new(Cell::new(collapsed))),
            );
        }
    }

    pub fn remove(&mut self, project: &Project, row: usize) {
        self.0.remove(index(project, row));
    }

    pub(super) fn move_row(&mut self, project: &mut Project, from: usize, to: usize) -> Option<()> {
        project.rows.get(to)?;
        if matches!(project.rows.get(from)?, Row::Group { .. }) {
            // Moving down crosses the destination row as well.
            let end = to + usize::from(from < to);
            let next = index(project, end) - usize::from(from < to);
            move_to(&mut self.0, index(project, from), next)?;
        }
        move_to(&mut project.rows, from, to)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Cell<bool>> {
        self.0.iter().map(Rc::as_ref)
    }

    pub(super) fn at(&self, project: &Project, row: usize) -> &Cell<bool> {
        &self.0[index(project, row)]
    }

    pub fn toolbar(&self, ui: &mut egui::Ui, selected: &mut Option<Selection>) {
        if self.0.len() < 2 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.0.iter().any(|g| !g.get()),
                    egui::Button::new("Collapse all"),
                )
                .clicked()
            {
                for group in &self.0 {
                    group.set(true);
                }
                if let Some(s) = selected {
                    s.1 = None;
                }
            }
            if ui
                .add_enabled(
                    self.0.iter().any(|g| g.get()),
                    egui::Button::new("Expand all"),
                )
                .clicked()
            {
                for group in &self.0 {
                    group.set(false);
                }
            }
        });
    }
}

pub(super) fn disclosure(ui: &mut egui::Ui, collapsed: &Cell<bool>) -> bool {
    let label = if collapsed.get() {
        "Expand group"
    } else {
        "Collapse group"
    };
    let response = ui
        .add_sized(
            [18., 22.],
            egui::Button::new(if collapsed.get() { "▶" } else { "▼" }).frame(false),
        )
        .on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if response.clicked() {
        collapsed.set(!collapsed.get());
    }
    collapsed.get()
}
