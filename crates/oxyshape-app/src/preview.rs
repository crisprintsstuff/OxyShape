mod inspection;
mod pages;
mod sampled;

use std::time::{Duration, Instant};

use crate::{editor::Selection, picking::Scene, precision::Grid, selection::SelectionSet};
use eframe::{
    egui,
    egui_wgpu::{RenderState, wgpu},
};
use oxy_render::{Camera, RenderTarget, SdfPreview, ViewSettings, ViewportRenderer};
use oxyshape_core::{Aabb, Project};

const SETTLE_TIME: Duration = Duration::from_millis(140);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Resolution {
    #[default]
    Full,
    ThreeQuarters,
    Half,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Half,
    Adaptive,
    Full,
}

#[derive(Default)]
pub struct Quality {
    pub resolution: Resolution,
    pub motion: Motion,
    until: Option<Instant>,
    // Camera motion changes pixel density but never the sampling grid.
    edit_until: Option<Instant>,
}

impl Quality {
    fn moving(&mut self, now: Instant) {
        self.until = Some(now + SETTLE_TIME);
    }

    fn editing(&mut self, now: Instant) {
        self.moving(now);
        self.edit_until = self.until;
    }

    fn remaining(&mut self, now: Instant) -> Option<Duration> {
        for deadline in [&mut self.until, &mut self.edit_until] {
            if self.motion == Motion::Full || deadline.is_some_and(|end| now >= end) {
                *deadline = None;
            }
        }
        self.until
            .into_iter()
            .chain(self.edit_until)
            .min()
            .map(|end| end - now)
    }

    fn target(&self, points: egui::Vec2, pixels_per_point: f32, limit: u32) -> ((u32, u32), bool) {
        let scale = match self.resolution {
            Resolution::Full => 1.0,
            Resolution::ThreeQuarters => 0.75,
            Resolution::Half => 0.5,
        };
        let mut density = pixels_per_point.min(limit as f32 / points.max_elem()) * scale;
        let moving = self.until.is_some();
        // Adaptive already starts with a coarse trace. Never halve it again.
        if moving && self.motion == Motion::Half {
            density *= 0.5;
        }
        let pixels = (points * density).round().max(egui::Vec2::splat(1.0));
        (
            (pixels.x as u32, pixels.y as u32),
            moving && self.motion == Motion::Adaptive,
        )
    }
}

fn view_settings(ambient_occlusion: bool) -> ViewSettings {
    let mut settings = ViewSettings {
        background: [0.018, 0.020, 0.023],
        background_center: [0.070, 0.077, 0.088],
        ..ViewSettings::default()
    };
    if !ambient_occlusion {
        settings.ambient_occlusion = 0.0;
    }
    settings
}

struct Image {
    id: egui::TextureId,
    view: wgpu::TextureView,
    size: (u32, u32),
}

pub struct Preview {
    state: RenderState,
    renderer: ViewportRenderer,
    image: Option<Image>,
    pub camera: Camera,
    ambient_occlusion: bool,
    dirty: bool,
    pub quality: Quality,
    // None means the scene changed. Camera-only redraws can reuse the uploaded stack.
    scene_interactive: Option<bool>,
    grid_bounds: Option<Aabb>,
    picker: Option<Box<Scene>>,
    isolated: Option<SelectionSet>,
    inspection: Option<inspection::Inspection>,
    sampler: sampled::Sampler,
    pages: pages::Pages,
    message: Option<String>,
}

impl Preview {
    pub fn new(state: RenderState) -> Self {
        let renderer = ViewportRenderer::new(&state.device, &state.queue, FORMAT);
        Self {
            state,
            renderer,
            image: None,
            camera: Camera {
                yaw: 0.58,
                pitch: 0.45,
                ..Camera::default()
            },
            ambient_occlusion: true,
            dirty: true,
            quality: Quality::default(),
            scene_interactive: None,
            grid_bounds: None,
            picker: None,
            isolated: None,
            inspection: None,
            sampler: sampled::Sampler::default(),
            pages: pages::Pages::default(),
            message: None,
        }
    }

    pub fn ambient_occlusion(&self) -> bool {
        self.ambient_occlusion
    }

    pub fn toggle_ambient_occlusion(&mut self) {
        self.ambient_occlusion = !self.ambient_occlusion;
        self.redraw();
    }

    // Redraw the cached scene without rebuilding it or ending motion.
    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    pub fn replace_document(&mut self, project: &Project) {
        self.isolated = None;
        self.reset_scene();
        self.frame(project);
    }

    // Drop sampled pages and in-flight jobs when switching between a mesh
    // base and isolated analytic shapes. Keep the user's camera untouched.
    pub fn isolation(&mut self, selection: Option<&SelectionSet>) {
        if self.isolated.as_ref() != selection {
            if self.isolated.is_some() != selection.is_some() {
                self.reset_scene();
            }
            self.isolated = selection.cloned();
            self.change();
        }
    }

    fn reset_scene(&mut self) {
        self.inspection = None;
        self.renderer.set_sdf_preview(&self.state.device, None);
        self.renderer.retain(|_| false);
        self.sampler.invalidate();
        self.pages = pages::Pages::default();
        self.message = None;
    }

    pub fn frame(&mut self, project: &Project) {
        let bounds = project.recipe().bounds();
        self.camera.frame(bounds);
        self.change();
    }

    // A click while refining must not select a stale row or clear a selection.
    pub fn pick_ready(&self, project: &Project) -> bool {
        if self.inspecting() {
            return self.inspected_mesh().is_some();
        }
        !project.requires_sampling()
            || (!self.sampler.busy() && self.quality.edit_until.is_none() && self.message.is_none())
    }

    fn ray(&self, rect: egui::Rect, pointer: egui::Pos2) -> (glam::Vec3, glam::Vec3) {
        let pos = pointer - rect.min;
        self.camera.ray(
            glam::vec2(pos.x, pos.y),
            glam::vec2(rect.width(), rect.height()),
        )
    }

    pub fn viewport_point(
        &mut self,
        project: &Project,
        rect: egui::Rect,
        pointer: egui::Pos2,
        grid: Option<Grid>,
    ) -> Option<glam::Vec3> {
        let (origin, direction) = self.ray(rect, pointer);
        if let Some(grid) = grid {
            let floor = grid.floor(&self.camera, rect.size(), || {
                *self
                    .grid_bounds
                    .get_or_insert_with(|| project.recipe().bounds())
            })?;
            return grid.ruler_point(&self.camera, floor, origin, direction);
        }
        if !self.pick_ready(project) {
            return None;
        }
        if let Some(mesh) = self.inspected_mesh() {
            return mesh.raycast(origin, direction).map(|hit| hit.point);
        }
        if project.requires_sampling() {
            // The settled surface counts even when no editable row owns it.
            return self.pages.hit(origin, direction);
        }
        let scene = self
            .picker
            .get_or_insert_with(|| Box::new(Scene::new(project)));
        let pixel = self
            .camera
            .world_per_pixel(self.camera.target, rect.height());
        scene
            .hit(origin, direction, (0.01 * pixel).clamp(1e-6, 0.0001))
            .map(|(point, _)| point)
    }

    pub fn pick(
        &mut self,
        project: &Project,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Option<Selection> {
        let (origin, direction) = self.ray(rect, pointer);
        let scene = self
            .picker
            .get_or_insert_with(|| Box::new(Scene::new(project)));
        if project.requires_sampling() {
            let hit = self.pages.hit(origin, direction)?;
            return scene.on_mesh(hit, project.sample_resolution());
        }
        scene.trace(
            origin,
            direction,
            self.camera
                .world_per_pixel(self.camera.target, rect.height()),
        )
    }

    pub fn change(&mut self) {
        self.picker = None;
        self.grid_bounds = None;
        self.dirty = true;
        self.quality.until = None;
        self.quality.edit_until = None;
        self.scene_interactive = None;
    }

    pub fn edit_motion(&mut self) {
        self.quality.editing(Instant::now());
        self.dirty = true;
    }

    pub fn motion(&mut self) {
        self.quality.moving(Instant::now());
        self.dirty = true;
    }

    pub fn show(&mut self, ui: &egui::Ui, rect: egui::Rect, project: &Project, grid: Grid) {
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        if let Some(delay) = self.quality.remaining(Instant::now()) {
            ui.ctx().request_repaint_after(delay);
        }
        let (size, interactive) = self.quality.target(
            rect.size(),
            ui.ctx().pixels_per_point(),
            self.state.device.limits().max_texture_dimension_2d,
        );
        if self.image.as_ref().is_none_or(|image| image.size != size) {
            self.resize(size);
        }
        let image = self.image.as_ref().expect("preview target");
        let RenderState { device, queue, .. } = &self.state;
        let resolution = sampled::resolution(project, self.quality.edit_until.is_some());
        let dragging = self.quality.edit_until.is_some() && ui.input(|i| i.pointer.primary_down());
        let sampled = if self.inspected_mesh().is_none() {
            self.sampler.update(ui.ctx(), project, resolution, dragging)
        } else {
            None
        };
        let mut baked = None;
        if let Some(view) = &mut self.inspection
            && view.visible
            && let Some(result) = &mut view.result
        {
            if view.upload {
                self.renderer.sync(
                    device,
                    queue,
                    inspection::MESH_ID,
                    &mut result.mesh,
                    oxy_render::DEFAULT_SPLIT_ANGLE_DEG,
                    view.wireframe,
                );
                view.upload = false;
            }
            baked = Some(pages::piece(inspection::MESH_ID));
        } else if project.requires_sampling() {
            if let Some(update) = sampled {
                self.message = self.pages.apply(update, |id, mesh| {
                    self.renderer.sync(
                        device,
                        queue,
                        id,
                        mesh,
                        oxy_render::DEFAULT_SPLIT_ANGLE_DEG,
                        false,
                    );
                });
                let resident = self.pages.resident();
                self.renderer
                    .retain(|id| id == inspection::MESH_ID || resident.contains(&id));
                self.dirty = true;
            }
        } else if self.scene_interactive != Some(interactive) {
            let recipe = project.recipe();
            self.renderer.set_sdf_preview_with_appearance(
                device,
                Some(SdfPreview {
                    stack: recipe.stack(),
                    material: 0,
                    matcap_color: [1.0; 4],
                    tinted: false,
                    interactive,
                }),
                recipe.mirrors,
                recipe.appearance(),
            );
            self.scene_interactive = Some(interactive);
            self.dirty = true;
        }
        if self.dirty {
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let mut settings = view_settings(self.ambient_occlusion);
            settings.wireframe = self.wireframe();
            settings.floor = grid.floor(&self.camera, rect.size(), || {
                *self
                    .grid_bounds
                    .get_or_insert_with(|| project.recipe().bounds())
            });
            let target = RenderTarget {
                view: &image.view,
                size,
                viewport: [0.0, 0.0, size.0 as f32, size.1 as f32],
                clear: true,
            };
            self.renderer.render(
                device,
                queue,
                &mut encoder,
                &target,
                &self.camera,
                &settings,
                if baked.is_some() {
                    baked.as_slice()
                } else {
                    &self.pages.items
                },
            );
            queue.submit([encoder.finish()]);
            self.dirty = false;
        }
        ui.painter().image(
            image.id,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        if project.requires_sampling() && baked.is_none() {
            let message = if self.sampler.busy() {
                Some("Updating sampled preview…")
            } else if resolution < project.sample_resolution() {
                Some("Draft preview")
            } else {
                self.message.as_deref()
            };
            if let Some(text) = message {
                ui.painter().text(
                    rect.left_top() + egui::vec2(10.0, 10.0),
                    egui::Align2::LEFT_TOP,
                    text,
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    fn resize(&mut self, size: (u32, u32)) {
        let device = &self.state.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("OxyShape viewport"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[FORMAT],
        });
        let mut egui = self.state.renderer.write();
        if let Some(old) = self.image.take() {
            egui.free_texture(&old.id);
        }
        let id = egui.register_native_texture(
            device,
            &texture.create_view(&wgpu::TextureViewDescriptor::default()),
            wgpu::FilterMode::Linear,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(FORMAT),
            ..Default::default()
        });
        self.image = Some(Image { id, view, size });
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn ambient_occlusion_uses_the_renderer_strength_or_skips_the_pass() {
        let on = view_settings(true);
        let off = view_settings(false);
        assert!(on.ambient_occlusion > 0.0);
        assert_eq!(
            on.ambient_occlusion,
            ViewSettings::default().ambient_occlusion
        );
        assert_eq!(off.ambient_occlusion, 0.0);
        assert_eq!(off.cavity, on.cavity);
        assert_eq!(off.anti_aliasing, on.anti_aliasing);
        assert_eq!(off.background, on.background);
        assert_eq!(off.background_center, on.background_center);
    }

    #[test]
    fn moving_halves_each_dimension_then_restores_the_selected_scale() {
        let mut quality = Quality::default();
        let points = vec2(800.0, 600.0);
        assert_eq!(quality.target(points, 2.0, 4096), ((1600, 1200), false));
        quality.resolution = Resolution::ThreeQuarters;
        let start = Instant::now();
        quality.moving(start);
        assert_eq!(quality.target(points, 2.0, 4096), ((600, 450), false));
        let next = start + SETTLE_TIME / 2;
        quality.moving(next);
        assert_eq!(
            quality.remaining(start + SETTLE_TIME),
            Some(SETTLE_TIME / 2)
        );
        assert_eq!(quality.remaining(next + SETTLE_TIME), None);
        assert_eq!(quality.target(points, 2.0, 4096), ((1200, 900), false));
    }

    #[test]
    fn adaptive_uses_the_selected_size_and_full_detail_needs_no_settle_redraw() {
        let mut quality = Quality {
            resolution: Resolution::Half,
            motion: Motion::Adaptive,
            ..Default::default()
        };
        let points = vec2(801.0, 601.0);
        let start = Instant::now();
        quality.moving(start);
        assert_eq!(quality.target(points, 1.0, 4096), ((401, 301), true));
        assert_eq!(quality.remaining(start + SETTLE_TIME), None);
        assert_eq!(quality.target(points, 1.0, 4096), ((401, 301), false));
        quality.motion = Motion::Full;
        quality.moving(start);
        assert_eq!(quality.remaining(start), None);
        assert_eq!(quality.target(points, 1.0, 4096), ((401, 301), false));
    }

    #[test]
    fn camera_motion_does_not_start_or_extend_draft_sampling() {
        let mut quality = Quality::default();
        let start = Instant::now();
        quality.moving(start);
        assert!(quality.edit_until.is_none());
        quality.editing(start);
        let pan = start + SETTLE_TIME / 2;
        quality.moving(pan);
        assert_eq!(quality.remaining(pan), Some(SETTLE_TIME / 2));
        assert_eq!(
            quality.remaining(start + SETTLE_TIME),
            Some(SETTLE_TIME / 2)
        );
        assert!(quality.edit_until.is_none());
        quality.motion = Motion::Full;
        quality.editing(pan);
        assert_eq!(quality.remaining(pan), None);
        assert!(quality.edit_until.is_none());
    }

    #[test]
    fn target_respects_device_limits_and_never_has_a_zero_side() {
        let mut quality = Quality::default();
        assert_eq!(
            quality.target(vec2(3000.0, 6000.0), 2.0, 4096).0,
            (2048, 4096)
        );
        quality.resolution = Resolution::Half;
        quality.moving(Instant::now());
        assert_eq!(quality.target(vec2(1.0, 1.0), 1.0, 4096).0, (1, 1));
        assert_eq!(
            quality.target(vec2(3000.0, 6000.0), 2.0, 4096).0,
            (512, 1024)
        );
    }
}
