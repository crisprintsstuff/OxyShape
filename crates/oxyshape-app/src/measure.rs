//! Session-only world measurements. The ruler stores fixed points. Selection
//! overlays are derived from the current editable rows on every frame.
use crate::{ACCENT, Action, align, editor::Selection, gizmo::COLORS, session::Snapshot};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use glam::Vec3;
use oxy_render::Camera;
use oxyshape_core::Aabb;

#[derive(Default, Clone, Copy)]
pub enum Ruler {
    #[default]
    Off,
    First,
    Second(Vec3),
    Fixed(Vec3, Vec3),
}

impl Ruler {
    pub fn active(self) -> bool {
        matches!(self, Self::First | Self::Second(_))
    }

    pub fn toggle(&mut self) {
        *self = if self.active() {
            Self::Off
        } else {
            Self::First
        };
    }

    pub fn place(&mut self, point: Vec3) {
        *self = match *self {
            Self::First => Self::Second(point),
            Self::Second(a) => Self::Fixed(a, point),
            other => other,
        };
    }
}

#[derive(Default)]
pub struct Measurements {
    pub ruler: Ruler,
    pub dimensions: bool,
    pub centers: bool,
}

fn source(doc: &Snapshot, id: Selection) -> Option<Aabb> {
    let [x, y, z] = Vec3::AXES.map(|axis| align::source_span(doc, id, axis));
    let (x, y, z) = (x?, y?, z?);
    Some(Aabb {
        min: Vec3::new(x.min, y.min, z.min),
        max: Vec3::new(x.max, y.max, z.max),
    })
}

fn selection(doc: &Snapshot) -> Option<(Aabb, Option<[Vec3; 2]>)> {
    let mut ids = doc.selected.iter();
    let first = source(doc, ids.next()?)?;
    let mut bounds = first;
    let mut pair = None;
    for id in ids {
        let next = source(doc, id)?;
        bounds = bounds.union(&next);
        if doc.selected.len() == 2 {
            pair = Some([first.center(), next.center()]);
        }
    }
    Some((bounds, pair))
}

impl Measurements {
    pub const WIDTH: f32 = 78.;

    pub fn toolbar(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let active = !matches!(self.ruler, Ruler::Off) || self.dimensions || self.centers;
        let button = egui::Button::new("Measure").selected(active);
        let response = ui
            .add_sized([Self::WIDTH, ui.spacing().interact_size.y], button)
            .on_hover_text("Measure two points (M) or show live source dimensions.");
        let mut next = None;
        egui::Popup::menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(216.);
                let picking = self.ruler.active();
                let label = if picking {
                    "Cancel ruler"
                } else {
                    "Measure two points"
                };
                if ui
                    .add(egui::Button::new(label).shortcut_text("M"))
                    .clicked()
                {
                    next = Some(Action::Measure);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        !matches!(self.ruler, Ruler::Off),
                        egui::Button::new("Clear ruler").shortcut_text("Esc"),
                    )
                    .clicked()
                {
                    next = Some(Action::ClearRuler);
                    ui.close();
                }
                ui.separator();
                ui.strong("Live measurements");
                ui.checkbox(&mut self.dimensions, "Selection dimensions")
                    .on_hover_text(
                        "World X, Y and Z sizes before arrays, symmetry and Boolean operations.",
                    );
                ui.checkbox(&mut self.centers, "Center distance")
                    .on_hover_text(
                        "Select two rows to measure between their source bounds centers.",
                    );
                ui.weak("Source bounds · Model units");
            });
        next
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        doc: &Snapshot,
        hover: Option<Vec3>,
        hint: &str,
        moving_from: Option<&Snapshot>,
    ) {
        if !(self.dimensions || self.centers) && matches!(self.ruler, Ruler::Off) {
            return;
        }
        let rect = painter.clip_rect();
        let project = |v| {
            let p = camera.project(v, glam::vec2(rect.width(), rect.height()))?;
            p.is_finite().then_some(rect.min + egui::vec2(p.x, p.y))
        };
        let mut bottom = rect.left_bottom() + egui::vec2(12., -12.);
        let mut line = |text: String, color| {
            let galley = painter.layout(
                text,
                egui::FontId::proportional(14.),
                color,
                (rect.width() - 40.).max(1.),
            );
            let min = bottom - egui::vec2(0., galley.size().y);
            painter.rect_filled(
                Rect::from_min_size(min, galley.size()).expand2(egui::vec2(6., 3.)),
                4.,
                BACK,
            );
            painter.galley(min, galley, color);
            bottom.y = min.y - 10.;
        };
        if self.dimensions || self.centers {
            if let Some((bounds, pair)) = selection(doc) {
                if self.dimensions {
                    draw_bounds(painter, bounds, project);
                    line(
                        format!("Source size   {}", xyz(bounds.extent())),
                        Color32::WHITE,
                    );
                }
                if self.dimensions
                    && let Some((before, _)) = moving_from.and_then(selection)
                {
                    let movement = bounds.center() - before.center();
                    line(
                        format!("Move   {:.3}    {}", movement.length(), xyz(movement)),
                        Color32::WHITE,
                    );
                }
                if self.centers {
                    if let Some([a, b]) = pair {
                        segment(painter, project(a), project(b), CYAN);
                        line(
                            format!("Centers   {:.3}    {}", a.distance(b), xyz(b - a)),
                            CYAN,
                        );
                    } else {
                        line("Select two rows for center distance".into(), CYAN);
                    }
                }
            } else {
                line(
                    "Select enabled shapes or groups to measure".into(),
                    Color32::WHITE,
                );
            }
        }
        let (a, b) = match self.ruler {
            Ruler::Off => return,
            Ruler::First => (hover, None),
            Ruler::Second(a) => (Some(a), hover),
            Ruler::Fixed(a, b) => (Some(a), Some(b)),
        };
        segment(painter, a.and_then(project), b.and_then(project), ACCENT);
        if let (Some(a), Some(b)) = (a, b) {
            line(
                format!("Ruler   {:.3}    {}", a.distance(b), xyz(b - a)),
                ACCENT,
            );
        }
        if self.ruler.active() {
            let step = if matches!(self.ruler, Ruler::First) {
                1
            } else {
                2
            };
            line(
                format!("Point {step} of 2 · {hint} · Esc cancels"),
                Color32::WHITE,
            );
        }
    }
}

const BACK: Color32 = Color32::from_black_alpha(205);
const CYAN: Color32 = Color32::from_rgb(122, 223, 244);

fn xyz(v: Vec3) -> String {
    let [x, y, z] = v.to_array().map(|n| if n.abs() < 0.0005 { 0. } else { n });
    format!("X {x:.3}    Y {y:.3}    Z {z:.3}")
}

fn segment(painter: &egui::Painter, a: Option<Pos2>, b: Option<Pos2>, color: Color32) {
    if let (Some(a), Some(b)) = (a, b) {
        painter.line_segment([a, b], (4., BACK));
        painter.line_segment([a, b], (2., color));
    }
    for p in [a, b].into_iter().flatten() {
        painter.circle(p, 5., BACK, Stroke::new(2., color));
        painter.circle_filled(p, 1.5, Color32::WHITE);
    }
}

fn draw_bounds(painter: &egui::Painter, bounds: Aabb, project: impl Fn(Vec3) -> Option<Pos2>) {
    let corners: [_; 8] = std::array::from_fn(|i| {
        let mut p = bounds.min;
        for axis in 0..3 {
            if i & (1 << axis) != 0 {
                p[axis] = bounds.max[axis];
            }
        }
        project(p)
    });
    let Some(center) = project(bounds.center()) else {
        return;
    };
    // Highlight the outermost projected edge on each axis. Keep the full
    // readout available if an axis is foreshortened or lies off screen.
    let mut labels = Vec::new();
    for (axis, color) in COLORS.into_iter().enumerate() {
        let mut outer = None;
        let mut distance = 0.;
        for (i, start) in corners.iter().enumerate() {
            let end = i | (1 << axis);
            if i != end
                && let (Some(a), Some(b)) = (*start, corners[end])
            {
                painter.line_segment([a, b], (1., Color32::from_white_alpha(94)));
                let normal = (b - a).normalized().rot90();
                let d = (center - a).dot(normal).abs();
                if d > distance {
                    outer = Some([a, b]);
                    distance = d;
                }
            }
        }
        let Some([a, b]) = outer else { continue };
        painter.line_segment([a, b], (2., color));
        if a.distance(b) < 94. || distance < 32. {
            continue;
        }
        let name = ["X", "Y", "Z"][axis];
        let text = format!("{name} {:.3}", bounds.extent()[axis]);
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(13.), color);
        let rect = Rect::from_center_size(a.lerp(b, 0.5), galley.size());
        let bg = rect.expand2(egui::vec2(5., 3.));
        if painter.clip_rect().shrink(4.).contains_rect(bg)
            && !labels.iter().any(|&r| bg.intersects(r))
        {
            painter.rect_filled(bg, 4., BACK);
            painter.galley(rect.min, galley, color);
            labels.push(bg);
        }
    }
}

#[cfg(test)]
mod tests;
