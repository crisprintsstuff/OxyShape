//! One editor handle per source row in preorder. Snapshots share handles
//! for surviving rows so undo does not undo a later lock or fold.
use std::{cell::Cell, rc::Rc};

use super::{Project, Row, Selection, SelectionSet, egui, move_to};

#[derive(Default)]
struct View {
    folded: Option<Cell<bool>>,
    locked: Cell<bool>,
}

impl View {
    fn new(row: &Row) -> Self {
        Self {
            folded: matches!(row, Row::Group { .. }).then(Cell::default),
            locked: Cell::default(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Groups(Vec<Rc<View>>);

fn paths(project: &Project) -> Vec<Selection> {
    let (mut shapes, groups) = project.paths();
    shapes.extend(groups);
    shapes.sort_unstable();
    shapes
}

fn range(project: &Project, id: Selection) -> std::ops::Range<usize> {
    let rows = paths(project);
    let start = rows.partition_point(|&row| row < id);
    let size = rows[start..]
        .iter()
        .take_while(|&&row| id.contains(row))
        .count();
    start..start + size
}

#[derive(Default)]
pub struct Locks(Vec<Selection>);

impl Locks {
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }
    pub fn direct(&self, id: Selection) -> bool {
        self.0.contains(&id)
    }
    pub fn inherited(&self, id: Selection) -> bool {
        id.ancestors().any(|a| self.direct(a))
    }
    // Editing an ancestor could move, disable or delete a protected member.
    pub fn protects(&self, id: Selection) -> bool {
        self.0
            .iter()
            .any(|&row| row.contains(id) || id.contains(row))
    }
    pub fn blocks(&self, selection: &SelectionSet) -> bool {
        selection.iter().any(|id| self.protects(id))
    }
}

impl Groups {
    pub fn new(project: &Project) -> Self {
        Self(
            paths(project)
                .into_iter()
                .map(|id| Rc::new(View::new(id.get(project).unwrap())))
                .collect(),
        )
    }

    pub fn locks(&self, p: &Project) -> Locks {
        if !self.has_locks() {
            return Locks::default();
        }
        Locks(
            paths(p)
                .into_iter()
                .zip(&self.0)
                .filter_map(|(id, v)| v.locked.get().then_some(id))
                .collect(),
        )
    }

    pub fn has_locks(&self) -> bool {
        self.0.iter().any(|v| v.locked.get())
    }

    pub fn set_locked(&self, p: &Project, selected: &SelectionSet, value: bool) {
        for (id, view) in paths(p).into_iter().zip(&self.0) {
            if selected.contains(id) {
                view.locked.set(value);
            }
        }
    }

    pub fn unlock_all(&self) {
        for view in &self.0 {
            view.locked.set(false);
        }
    }

    pub fn insert(&mut self, project: &Project, id: Selection) {
        self.0.insert(
            range(project, id).start,
            Rc::new(View::new(id.get(project).unwrap())),
        );
    }

    pub fn copy_after(&mut self, project: &Project, id: Selection, copies: usize) {
        let span = range(project, id);
        let end = span.end;
        let state: Vec<_> = self.0[span].iter().map(|v| v.folded.clone()).collect();
        self.0.splice(
            end..end,
            (0..copies).flat_map(|_| {
                state.iter().map(|folded| {
                    Rc::new(View {
                        folded: folded.clone(),
                        locked: Cell::default(),
                    })
                })
            }),
        );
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

    pub(crate) fn move_row(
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
        self.0.iter().filter_map(|v| v.folded.as_ref())
    }
    #[cfg(test)]
    pub(super) fn at(&self, p: &Project, row: usize) -> &Cell<bool> {
        self.0[range(p, Selection::root(row)).start]
            .folded
            .as_ref()
            .unwrap()
    }

    pub fn toolbar(&self, ui: &mut egui::Ui, selected: &mut crate::selection::SelectionSet) {
        if self.iter().nth(1).is_none() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.iter().any(|g| !g.get()),
                    egui::Button::new("Collapse all"),
                )
                .clicked()
            {
                for group in self.iter() {
                    group.set(true);
                }
                selected.fold(None);
            }
            if ui
                .add_enabled(
                    self.iter().any(|g| g.get()),
                    egui::Button::new("Expand all"),
                )
                .clicked()
            {
                for group in self.iter() {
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
