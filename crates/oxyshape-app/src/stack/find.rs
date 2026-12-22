//! Search source operands, including folded and disabled rows. Keep
//! navigation separate from the selection until a result is accepted.
use super::{Project, Row, Selection, egui, group_label, operation_name, primitive_name};
use crate::session::Snapshot;

struct Hit {
    id: Selection,
    title: String,
    detail: String,
}

fn results(project: &Project, query: &str) -> Vec<Hit> {
    fn visit(
        rows: &[Row],
        first: Selection,
        path: &str,
        parent_enabled: bool,
        terms: &[&str],
        hits: &mut Vec<Hit>,
    ) {
        for (index, row) in rows.iter().enumerate() {
            let id = first.sibling(index);
            let (kind, style) = match row {
                Row::Group { group, style, .. } => (group_label(group.operation), style),
                Row::Shape {
                    primitive, style, ..
                } => (primitive_name(primitive), style),
            };
            let name = row.name().unwrap_or(kind);
            let mut title = match row.name() {
                Some(label) if label != kind => format!("{label} · {kind}"),
                _ => kind.to_owned(),
            };
            let enabled = parent_enabled && row.enabled();
            let detail = format!("{path}Row {}", index + 1);
            let op = operation_name(row.operation(), style.paint_only, false);
            if !op.is_empty() {
                title.push_str(&format!("  ·  {op}"));
            }
            if let Some(array) = row.array() {
                if array.enabled {
                    title.push_str(&format!("  ·  Array ×{}", array.count));
                } else {
                    title.push_str("  ·  Array off");
                }
            }
            if !enabled {
                title.push_str("  ·  Disabled");
            }
            let text = format!("{title} {detail}").to_lowercase();
            if terms.iter().all(|word| text.contains(word)) {
                hits.push(Hit { id, title, detail });
            }
            if !row.members().is_empty() {
                visit(
                    row.members(),
                    id.child(0),
                    &format!("{path}{}. {name}  ›  ", index + 1),
                    enabled,
                    terms,
                    hits,
                );
            }
        }
    }

    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let mut hits = Vec::new();
    visit(
        &project.rows,
        Selection::root(0),
        "",
        true,
        &terms,
        &mut hits,
    );
    hits
}

#[derive(Default)]
pub struct Find {
    query: String,
    cursor: usize,
    started: bool,
}

impl Find {
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Snapshot) -> bool {
        let response = egui::Modal::new(egui::Id::unique("find_in_stack")).show(ctx, |ui| {
            ui.set_width(430.);
            ui.heading("Find in stack");
            let key = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
            let up = key(egui::Key::ArrowUp);
            let down = key(egui::Key::ArrowDown);
            let field = ui.make_persistent_id("query");
            let toggle = ui.input(|i| i.modifiers.command);
            let enter = ui.memory(|m| m.has_focus(field))
                && (key(egui::Key::Enter)
                    || ctx
                        .input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)));
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .id(field)
                    .hint_text("Name, group, shape or operation")
                    .desired_width(f32::INFINITY)
                    .char_limit(256),
            );
            let reset = !self.started || edit.changed();
            if !self.started {
                self.started = true;
                edit.request_focus();
            }
            let hits = results(&doc.project, &self.query);
            let n = hits.len();
            if reset || self.cursor >= n {
                self.cursor = 0;
            }
            if n > 0 {
                if up {
                    self.cursor = (self.cursor + n - 1) % n;
                } else if down {
                    self.cursor = (self.cursor + 1) % n;
                }
            }
            let mut pick = None;
            egui::ScrollArea::vertical()
                .max_height(245.)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if hits.is_empty() {
                        ui.label("No matching shapes or groups.");
                    }
                    for (index, hit) in hits.iter().enumerate() {
                        let active = index == self.cursor;
                        let label = format!("{}\n{}", hit.title, hit.detail);
                        let button = egui::Button::selectable(active, label)
                            .wrap()
                            .min_size(egui::vec2(ui.available_width(), 40.));
                        let row = ui.add(if active {
                            button.right_text(if toggle { "Toggle" } else { "Enter" })
                        } else {
                            button
                        });
                        if active && (reset || up || down) {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() || (enter && active) {
                            pick = Some((hit.id, toggle));
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("{n} {}", if n == 1 { "result" } else { "results" }));
                if n > 0 {
                    let modifier = if cfg!(target_os = "macos") {
                        "⌘"
                    } else {
                        "Ctrl+"
                    };
                    ui.label(format!(
                        "↑ ↓ browse · Enter select · {modifier}Enter toggle"
                    ));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                });
            });
            pick
        });
        if let Some((id, toggle)) = response.inner {
            doc.selected.pick(Some(id), toggle);
            doc.spline_point = 0;
            // A user can scroll the current selection out of view and find it again.
            ctx.data_mut(|data| data.remove::<Option<Selection>>(super::selection_id()));
            return true;
        }
        response.should_close()
    }
}

#[cfg(test)]
mod tests;
