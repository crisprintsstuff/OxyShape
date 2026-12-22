use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
};
use oxyshape_core::{MAX_NAME_CHARS, Row};

use super::group_label;
use crate::{
    editor::{Selection, primitive_name},
    session::{Session, Snapshot},
};

/// Keep drafts out of the document, history and live bridge until accepted.
pub struct Rename {
    target: Selection,
    automatic: &'static str,
    draft: String,
    focus: bool,
    error: Option<&'static str>,
}

impl Rename {
    pub fn start(snapshot: &Snapshot) -> Option<Self> {
        let target @ Selection(row, child) = snapshot.selected?;
        let (automatic, name) = match snapshot.project.rows.get(row)? {
            Row::Shape {
                primitive, name, ..
            } => (primitive_name(primitive), name),
            Row::Group {
                group,
                name,
                members,
                ..
            } => match child {
                Some(i) => {
                    let member = members.get(i)?;
                    (primitive_name(&member.primitive), &member.name)
                }
                None => (group_label(group.operation), name),
            },
        };
        Some(Self {
            target,
            automatic,
            draft: name.clone().unwrap_or_default(),
            focus: true,
            error: None,
        })
    }

    fn apply(&self, doc: &mut Session) -> Result<(), &'static str> {
        let before = doc.current.clone();
        let Selection(row, child) = self.target;
        doc.current.project.rename(row, child, &self.draft)?;
        doc.record(before);
        Ok(())
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Session) -> bool {
        let response = egui::Modal::new(egui::Id::unique("rename_operand")).show(ctx, |ui| {
            ui.set_width(305.);
            ui.heading("Rename stack row");
            let mut edit = egui::TextEdit::singleline(&mut self.draft)
                .desired_width(f32::INFINITY)
                .hint_text(self.automatic)
                .show(ui);
            if self.focus {
                self.focus = false;
                edit.response.request_focus();
                // A previous rename may have used this same text field.
                edit.state = Default::default();
                edit.state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(self.draft.chars().count()),
                )));
                edit.state.store(ctx, edit.response.id);
            }
            if edit.response.changed() {
                self.error = None;
            }
            if let Some(error) = self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            } else {
                ui.weak(format!(
                    "Leave blank for “{}” · {MAX_NAME_CHARS} characters max",
                    self.automatic
                ));
            }
            let enter = edit.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button("Rename").clicked() || enter {
                    match self.apply(doc) {
                        Ok(()) => return true,
                        Err(error) => {
                            self.error = Some(error);
                            edit.response.request_focus();
                            ctx.request_repaint();
                        }
                    }
                }
                ui.button("Cancel").clicked()
            })
            .inner
        });
        response.inner || response.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxyshape_core::Project;

    #[test]
    fn only_a_changed_name_commits_history() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        let mut doc = Session::new(p, None, "Test".into(), false);
        doc.current.selected = Some(Selection(0, Some(1)));
        let mut edit = Rename::start(&doc.current).unwrap();
        assert_eq!(edit.automatic, "Cylinder");
        edit.draft = "Bore".into();
        assert!(!doc.dirty());
        edit.apply(&mut doc).unwrap();
        assert!(doc.dirty());
        let mut same = Rename::start(&doc.current).unwrap();
        assert_eq!(same.draft, "Bore");
        same.draft.push(' ');
        same.apply(&mut doc).unwrap();
        assert!(doc.undo());
        assert!(!doc.dirty() && !doc.can_undo());
        edit.draft = "a\nb".into();
        assert!(edit.apply(&mut doc).is_err());
        assert!(!doc.dirty() && doc.redo());
        assert_eq!(doc.current.selected, Some(Selection(0, Some(1))));
        assert_eq!(Rename::start(&doc.current).unwrap().draft, "Bore");
        doc.current.selected = None;
        assert!(Rename::start(&doc.current).is_none());
    }
}
