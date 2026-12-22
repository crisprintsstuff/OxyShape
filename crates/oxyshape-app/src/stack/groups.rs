//! Group visibility belongs to the open editor, never the saved recipe.
//! Keep one handle per group in stack order. Snapshots share the handle
//! for a surviving group so undoing a model edit doesn't undo a later fold.
use std::{cell::Cell, rc::Rc};

use super::{Project, Selection, egui, move_to};

#[derive(Clone, Default)]
pub struct Groups(Vec<Rc<Cell<bool>>>);

fn range(project: &Project, id: Selection) -> std::ops::Range<usize> {
    let groups = project.paths().1;
    let start = groups.iter().position(|&g| g == id).unwrap_or(groups.len());
    let size = groups[start..]
        .iter()
        .take_while(|&&g| id.contains(g))
        .count();
    start..start + size
}

impl Groups {
    pub fn new(project: &Project) -> Self {
        Self(project.paths().1.iter().map(|_| Rc::default()).collect())
    }
    pub fn insert(&mut self, project: &Project, id: Selection) {
        self.0.insert(range(project, id).start, Rc::default());
    }
    pub fn copy_after(&mut self, project: &Project, id: Selection, copies: usize) {
        let span = range(project, id);
        if span.is_empty() {
            return;
        }
        let end = span.end;
        let state: Vec<_> = self.0[span].iter().map(|g| g.get()).collect();
        if !state.is_empty() {
            self.0.splice(
                end..end,
                (0..copies).flat_map(|_| state.iter().map(|&v| Rc::new(Cell::new(v)))),
            );
        }
    }
    pub fn promote(&mut self, p: &mut Project, id: Selection) -> Option<Selection> {
        let parent = id.parent()?;
        let end = range(p, parent).end;
        let span = range(p, id);
        let next = id.promote(p)?;
        if next == parent {
            self.0.remove(end - span.len() - 1);
        } else if !span.is_empty() {
            self.0[span.start..end].rotate_left(span.len());
        }
        Some(next)
    }
    pub fn remove(&mut self, project: &Project, id: Selection) {
        self.0.drain(range(project, id));
    }

    pub(super) fn move_row(
        &mut self,
        project: &mut Project,
        from: Selection,
        to: usize,
    ) -> Option<()> {
        let span = range(project, from);
        move_to(from.siblings_mut(project)?, from.index(), to)?;
        if !span.is_empty() {
            let moved: Vec<_> = self.0.drain(span).collect();
            let start = range(project, from.sibling(to)).start;
            self.0.splice(start..start, moved);
        }
        Some(())
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Cell<bool>> {
        self.0.iter().map(Rc::as_ref)
    }

    #[cfg(test)]
    pub(super) fn at(&self, project: &Project, row: usize) -> &Cell<bool> {
        &self.0[range(project, Selection::root(row)).start]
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
                    *s = Selection::root(s.top());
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
