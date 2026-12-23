//! Pivot mode belongs to one unlocked group for the duration of an edit.
//! Only the resulting group coordinates are part of the document.
use crate::{
    ACCENT,
    align::source_bounds,
    editor::{self, Selection},
};
use eframe::egui;
use glam::Vec3;
use oxyshape_core::{Project, Row};

pub const LIMIT: &str = "Pivot exceeds the group's coordinate limits. Choose a closer point.";

#[derive(Clone, Copy)]
pub struct Edit {
    pub id: Selection,
    pub picking: bool,
}

impl Edit {
    pub fn matches(self, project: &Project, selected: Option<Selection>) -> bool {
        selected == Some(self.id)
            && matches!(self.id.get(project), Some(Row::Group { .. }))
            && self.id.has_geometry(project)
    }
}

pub fn surface(
    painter: &egui::Painter,
    preview: &mut crate::preview::Preview,
    scene: &Project,
    pointer: Option<egui::Pos2>,
) -> Option<Vec3> {
    let label = if preview.pick_ready(scene) {
        "Pick a surface · Esc cancels"
    } else {
        "Waiting for settled mesh"
    };
    hint(painter, label);
    let rect = painter.clip_rect();
    let pos = pointer.filter(|_| rect.is_positive())?;
    painter.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    let point = preview.viewport_point(scene, rect, pos, None)?;
    painter.circle_stroke(pos, 6., (2., ACCENT));
    Some(point)
}

pub fn hint(painter: &egui::Painter, text: &str) {
    let pos = painter.clip_rect().right_top() + egui::vec2(-12., 12.);
    let galley = painter.layout(
        text.to_owned(),
        egui::FontId::proportional(14.),
        ACCENT,
        (painter.clip_rect().width() - 24.).max(1.),
    );
    let rect = egui::Rect::from_min_size(pos - egui::vec2(galley.size().x, 0.), galley.size());
    painter.rect_filled(rect.expand(5.), 4., egui::Color32::from_black_alpha(205));
    painter.galley(rect.min, galley, ACCENT);
}

pub fn controls(
    ui: &mut egui::Ui,
    project: &mut Project,
    id: Selection,
    edit: &mut Option<Edit>,
) -> Result<(), String> {
    let Some(Row::Group { group, .. }) = id.get(project) else {
        return Ok(());
    };
    if !id.has_geometry(project) {
        return Ok(());
    }
    if edit.is_none() {
        if ui
            .button("Edit pivot")
            .on_hover_text(
                "Move the group's rotation and scale origin while keeping its members in place.",
            )
            .clicked()
        {
            *edit = Some(Edit { id, picking: false });
        }
        return Ok(());
    }
    ui.horizontal(|ui| {
        ui.heading("Edit pivot");
        if ui.button("Done").clicked() {
            *edit = None;
        }
    });
    let Some(mode) = edit else { return Ok(()) };
    let start = id.transform(project).point(group.center);
    let mut target = start;
    editor::vector(
        ui,
        "Pivot · World coordinates",
        &mut target,
        f32::MIN..=f32::MAX,
        0.01,
    );
    let bounds = source_bounds(project, id);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(bounds.is_some(), egui::Button::new("Center on geometry"))
            .on_hover_text(
                "Center on source bounds, including enabled cutters, before arrays and symmetry.",
            )
            .on_disabled_hover_text(
                "Enable the group and at least one member to measure its bounds.",
            )
            .clicked()
            && let Some(bounds) = bounds
        {
            target = bounds.center();
        }
        if ui.button("World origin").clicked() {
            target = Vec3::ZERO;
        }
    });
    let label = if mode.picking {
        "Cancel surface pick"
    } else {
        "Pick surface"
    };
    if ui
        .add(egui::Button::selectable(mode.picking, label))
        .clicked()
    {
        mode.picking = !mode.picking;
    }
    ui.weak(if mode.picking {
        "Click a visible surface. Esc cancels the pick."
    } else {
        "Drag an arrow or plane to move only the pivot. Esc finishes editing."
    });
    if target != start {
        mode.picking = false;
        if !id.set_group_pivot(project, target) {
            return Err(LIMIT.into());
        }
    }
    Ok(())
}
