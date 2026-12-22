//! Per-view image overlays live in the document. Placement mode and GPU
//! resources belong to this window, never to history or the SDF renderer.
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, Pos2, Rect, Vec2, pos2, vec2};
use oxy_render::Camera;
use oxyshape_core::{Project, Reference, ReferenceImage};

use crate::{
    ACCENT, Action, OxyShapeApp,
    views::{self, View, ViewExt},
};

struct Import {
    view: View,
    result: Receiver<Result<ReferenceImage, String>>,
}

pub(super) struct Guides {
    pub open: bool,
    pub viewport: Rect,
    loading: Option<Import>,
    texture: Option<(ReferenceImage, egui::TextureHandle)>,
}

// Express placement in camera right/up axes through the world origin.
// Orthographic projection makes this invariant to depth and viewport DPI.
fn units(camera: &Camera, viewport: Rect) -> f32 {
    camera.world_per_pixel(camera.target, viewport.height())
}

fn target(camera: &Camera) -> Vec2 {
    let up = camera.up();
    vec2(
        camera.target.dot(camera.forward().cross(up)),
        camera.target.dot(up),
    )
}

fn fit(reference: &mut Reference, camera: &Camera, viewport: Rect) {
    let [w, h] = reference.image.size();
    let width = viewport
        .width()
        .min(viewport.height() * w as f32 / h as f32);
    reference.width =
        (width * 0.85 * units(camera, viewport)).clamp(Reference::MIN_WIDTH, Reference::LIMIT);
    reference.center = <[f32; 2]>::from(target(camera)).map(bounded);
}

fn bounded(value: f32) -> f32 {
    value.clamp(-Reference::LIMIT, Reference::LIMIT)
}

fn frame(reference: &Reference, camera: &Camera, viewport: Rect) -> Rect {
    let unit = units(camera, viewport);
    let [w, h] = reference.image.size();
    let offset = Vec2::from(reference.center) - target(camera);
    let size = vec2(1., h as f32 / w as f32) * (reference.width / unit);
    Rect::from_center_size(viewport.center() + vec2(offset.x, -offset.y) / unit, size)
}

fn corners(rect: Rect) -> [Pos2; 4] {
    [
        rect.left_top(),
        rect.right_bottom(),
        rect.right_top(),
        rect.left_bottom(),
    ]
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    view: View,
    unit: f32,
    radius: Option<Vec2>,
}

impl Drag {
    pub fn apply(self, before: &Project, current: &mut Project, delta: Vec2) {
        let original = &before.references[&self.view];
        let Some(r) = current.references.get_mut(&self.view) else {
            return;
        };
        if let Some(radius) = self.radius {
            // Project the drag onto the diagonal. Preserve the center and aspect ratio.
            let scale = 1. + delta.dot(radius) / radius.length_sq().max(1e-12);
            r.width = (original.width * scale).clamp(Reference::MIN_WIDTH, Reference::LIMIT);
        } else {
            r.center = [
                bounded(original.center[0] + delta.x * self.unit),
                bounded(original.center[1] - delta.y * self.unit),
            ];
        }
    }
}

fn visible<'a>(project: &'a Project, camera: &Camera) -> Option<(View, &'a Reference)> {
    let view = views::current(camera)?;
    let r = project.references.get(&view)?;
    (camera.orthographic && r.visible).then_some((view, r))
}

impl Default for Guides {
    fn default() -> Self {
        Self {
            open: false,
            viewport: Rect::NOTHING,
            loading: None,
            texture: None,
        }
    }
}

impl Guides {
    pub fn busy(&self) -> bool {
        self.loading.is_some()
    }

    pub fn can_import(&self, project: &Project, camera: &Camera) -> bool {
        let view = views::current(camera).unwrap_or(View::Front);
        !self.busy() && !project.references.get(&view).is_some_and(|r| r.locked)
    }

    pub fn import(&mut self, ctx: &egui::Context, camera: &Camera) {
        let view = views::current(camera).unwrap_or(View::Front);
        let Some(path) = rfd::FileDialog::new()
            .set_title(format!("Import {view:?} reference image"))
            .add_filter("Reference image", &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return;
        };
        let (sender, result) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(ReferenceImage::open(&path));
            ctx.request_repaint();
        });
        self.loading = Some(Import { view, result });
    }

    pub fn editing(&self, project: &Project, camera: &Camera) -> bool {
        self.open && visible(project, camera).is_some_and(|(_, r)| !r.locked)
    }

    pub fn hit(&self, project: &Project, camera: &Camera, pointer: Pos2) -> Option<Drag> {
        let (view, r) = visible(project, camera)?;
        if !self.open || r.locked {
            return None;
        }
        let rect = frame(r, camera, self.viewport);
        let radius = corners(rect)
            .into_iter()
            .find(|p| p.distance(pointer) <= 9.)
            .map(|p| p - rect.center());
        (radius.is_some() || rect.contains(pointer)).then_some(Drag {
            view,
            unit: units(camera, self.viewport),
            radius,
        })
    }

    pub fn paint(
        &mut self,
        ui: &egui::Ui,
        project: &Project,
        camera: &Camera,
        response: &egui::Response,
    ) -> bool {
        let Some((_, r)) = visible(project, camera) else {
            self.texture = None;
            return false;
        };
        if self
            .texture
            .as_ref()
            .is_some_and(|(image, _)| !image.same_asset(&r.image))
        {
            self.texture = None;
        }
        let (_, texture) = self.texture.get_or_insert_with(|| {
            let image = egui::ColorImage::from_rgba_unmultiplied(r.image.size(), r.image.rgba());
            (
                r.image.clone(),
                ui.ctx()
                    .load_texture("reference", image, egui::TextureOptions::LINEAR),
            )
        });
        let rect = frame(r, camera, self.viewport);
        let painter = ui.painter().with_clip_rect(self.viewport);
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::from_white_alpha((r.opacity * 255.).round() as u8),
        );
        if !self.editing(project, camera) {
            return false;
        }
        painter.rect_stroke(rect, 0., (1., ACCENT), egui::StrokeKind::Inside);
        for corner in corners(rect) {
            painter.rect_filled(Rect::from_center_size(corner, Vec2::splat(9.)), 1., ACCENT);
        }
        if let Some(drag) = response
            .hover_pos()
            .and_then(|p| self.hit(project, camera, p))
        {
            ui.ctx().set_cursor_icon(match drag.radius {
                Some(v) if v.x * v.y > 0. => egui::CursorIcon::ResizeNwSe,
                Some(_) => egui::CursorIcon::ResizeNeSw,
                None => egui::CursorIcon::Move,
            });
        }
        true
    }
}

impl OxyShapeApp {
    pub(super) fn poll_reference(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.references.loading else {
            return;
        };
        let view = job.view;
        let result = match job.result.try_recv() {
            Err(TryRecvError::Empty) => {
                let dialog =
                    egui::Modal::new(egui::Id::unique("loading_reference")).show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Preparing reference image…");
                        });
                        ui.button("Cancel").clicked()
                    });
                if dialog.inner || dialog.should_close() {
                    self.references.loading = None;
                }
                return;
            }
            Err(TryRecvError::Disconnected) => Err("Reference import stopped unexpectedly.".into()),
            Ok(result) => result,
        };
        self.references.loading = None;
        ctx.request_repaint();
        let image = match result {
            Ok(image) => image,
            Err(message) => {
                self.status = Err(message);
                return;
            }
        };
        let mut camera = self.preview.camera;
        view.apply(&mut camera);
        camera.orthographic = true;
        let mut r = Reference {
            image,
            center: [0.; 2],
            width: 1.,
            visible: true,
            locked: false,
            opacity: 0.45,
        };
        fit(&mut r, &camera, self.references.viewport);
        let before = self.doc.current.clone();
        self.doc.current.project.references.insert(view, r);
        if !self.doc.current.project.valid() {
            self.doc.current = before;
            self.status = Err("Reference images exceed the 24 MiB embedded PNG limit.".into());
            return;
        }
        self.doc.record(before);
        self.doc.trim_image_history();
        self.preview.camera = camera;
        self.preview.redraw();
        self.references.open = true;
        self.status = Ok(format!("Imported {view:?} reference image."));
    }

    pub(super) fn reference_window(&mut self, ctx: &egui::Context) -> Option<Action> {
        if !self.references.open {
            return None;
        }
        let mut action = None;
        let before = self.doc.current.clone();
        let project = &mut self.doc.current.project;
        let camera = &self.preview.camera;
        let active = views::current(camera).filter(|_| camera.orthographic);
        // Keep the guide reachable when the viewport is barely wider than
        // the panel. Remember separate positions for narrow and wide layouts.
        let narrow = self.references.viewport.width() < 580.;
        let left = if narrow {
            ctx.content_rect().right() - 255.
        } else {
            14.
        };
        egui::Window::new("Reference images")
            .id(egui::Id::unique(("reference_images", narrow)))
            .open(&mut self.references.open)
            .collapsible(false)
            .resizable(false)
            .default_width(228.)
            .default_pos(pos2(left, 44.))
            .show(ctx, |ui| {
                ui.set_width(228.);
                for row in views::VIEWS.chunks(4) {
                    ui.horizontal(|ui| {
                        for &(name, view) in row {
                            let label = if project.references.contains_key(&view) {
                                format!("{name} •")
                            } else {
                                name.to_owned()
                            };
                            if ui.selectable_label(active == Some(view), label).clicked() {
                                action = Some(Action::ReferenceView(view));
                            }
                        }
                    });
                }
                ui.separator();
                let Some(view) = active else {
                    ui.label("Choose a view above to align the camera and show its image.");
                    return;
                };
                let Some(r) = project.references.get_mut(&view) else {
                    if ui.button(format!("Import {view:?} image…")).clicked() {
                        action = Some(Action::ImportReference);
                    }
                    ui.weak("PNG or JPEG · Up to 16 MiB");
                    return;
                };
                ui.horizontal(|ui| {
                    ui.checkbox(&mut r.visible, "Visible");
                    ui.checkbox(&mut r.locked, "Locked");
                    let [w, h] = r.image.size();
                    ui.weak(format!("{w} × {h}"));
                });
                ui.add_enabled_ui(!r.locked, |ui| {
                    ui.add(
                        egui::Slider::new(&mut r.opacity, 0.0..=1.0)
                            .text("Opacity")
                            .fixed_decimals(2),
                    );
                    egui::Grid::new("reference_placement")
                        .num_columns(2)
                        .show(ui, |ui| {
                            let speed = r.width * 0.002;
                            for (axis, label) in ["Right", "Up"].into_iter().enumerate() {
                                ui.label(label);
                                ui.add(
                                    egui::DragValue::new(&mut r.center[axis])
                                        .speed(speed)
                                        .range(-Reference::LIMIT..=Reference::LIMIT),
                                );
                                ui.end_row();
                            }
                            ui.label("Width");
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut r.width)
                                        .speed(speed)
                                        .range(Reference::MIN_WIDTH..=Reference::LIMIT),
                                );
                                if ui.button("Fit to view").clicked() {
                                    fit(r, camera, self.references.viewport);
                                }
                            });
                            ui.end_row();
                        });
                });
                ui.separator();
                if r.visible && !r.locked {
                    ui.label(
                        "Drag the image to move it or a corner to resize. Lock or close to model.",
                    );
                } else if r.locked {
                    ui.weak("Unlock to edit this image.");
                } else {
                    ui.weak("Show the image to drag it.");
                }
                let mut remove = false;
                ui.add_enabled_ui(!r.locked, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Replace…").clicked() {
                            action = Some(Action::ImportReference);
                        }
                        remove = ui.button("Remove").clicked();
                    })
                });
                if remove {
                    project.references.remove(&view);
                }
            });
        if before.project.references != self.doc.current.project.references {
            self.track_change(ctx, before);
            ctx.request_repaint();
        }
        action
    }
}

#[cfg(test)]
mod tests;
