use std::time::{Duration, Instant};

use eframe::{
    egui,
    egui_wgpu::{RenderState, wgpu},
};
use oxy_render::{Camera, RenderTarget, SdfPreview, ViewSettings, ViewportRenderer};
use oxyshape_core::Project;

const SETTLE_TIME: Duration = Duration::from_millis(140);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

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
    dirty: bool,
    interactive_until: Option<Instant>,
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
            dirty: true,
            interactive_until: None,
        }
    }

    pub fn frame(&mut self, project: &Project) {
        let bounds = project.recipe().bounds();
        self.camera.frame(bounds);
        self.dirty = true;
    }

    pub fn change(&mut self) {
        self.interactive_until = Some(Instant::now() + SETTLE_TIME);
        self.dirty = true;
    }

    pub fn show(&mut self, ui: &egui::Ui, rect: egui::Rect, project: &Project) {
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let ppp = ui.ctx().pixels_per_point();
        let dimension_limit = self.state.device.limits().max_texture_dimension_2d as f32;
        let scale = ppp.min(dimension_limit / rect.width().max(rect.height()));
        let size = (
            (rect.width() * scale).round().max(1.0) as u32,
            (rect.height() * scale).round().max(1.0) as u32,
        );
        if self.image.as_ref().is_none_or(|image| image.size != size) {
            self.resize(size);
        }
        let now = Instant::now();
        if let Some(until) = self.interactive_until {
            if now >= until {
                self.interactive_until = None;
                self.dirty = true;
            } else {
                ui.ctx().request_repaint_after(until - now);
            }
        }
        let image = self.image.as_ref().expect("preview target");
        if self.dirty {
            let RenderState { device, queue, .. } = &self.state;
            let recipe = project.recipe();
            self.renderer.set_sdf_preview_with_styles(
                device,
                Some(SdfPreview {
                    stack: recipe.stack(),
                    material: 0,
                    matcap_color: [1.0; 4],
                    tinted: false,
                    interactive: self.interactive_until.is_some(),
                }),
                recipe.mirrors,
                &recipe.styles,
            );
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let settings = ViewSettings {
                background: [0.018, 0.020, 0.023],
                background_center: [0.070, 0.077, 0.088],
                ..ViewSettings::default()
            };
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
                &[],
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
