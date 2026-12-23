//! Session-only construction guides and transform increments.
use crate::views::{self, View};
use eframe::egui;
use glam::Vec3;
use oxy_render::{Camera, FloorGrid};
use oxyshape_core::{Aabb, sdf::MAX_POSITION};

#[derive(Clone, Copy, Default, PartialEq)]
enum Plane {
    #[default]
    Auto,
    Xz,
    Xy,
    Yz,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Grid {
    pub visible: bool,
    plane: Plane,
    spacing: f32,
    offset: f32,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            visible: false,
            plane: Plane::Auto,
            spacing: 0.1,
            offset: 0.,
        }
    }
}

impl Grid {
    fn axes(self, camera: &Camera) -> (Vec3, [f32; 2]) {
        let plane = match self.plane {
            Plane::Auto => match views::current(camera) {
                Some(View::Front | View::Back) => Plane::Xy,
                Some(View::Left | View::Right) => Plane::Yz,
                _ => Plane::Xz,
            },
            plane => plane,
        };
        let target = camera.target;
        match plane {
            Plane::Xy => (Vec3::Z, [target.x, target.y]),
            Plane::Yz => (Vec3::X, [target.z, target.y]),
            _ => (Vec3::Y, [target.x, target.z]),
        }
    }

    // Intersect the same finite plane as the renderer. Use the chosen spacing
    // even when the shader suppresses minor lines at distant zoom levels.
    pub fn ruler_point(
        self,
        camera: &Camera,
        floor: FloorGrid,
        origin: Vec3,
        direction: Vec3,
    ) -> Option<Vec3> {
        let normal = self.axes(camera).0;
        let dot = normal.dot(direction);
        if dot.abs() < 1e-5 {
            return None;
        }
        let t = (floor.height - normal.dot(origin)) / dot;
        let point = origin + direction * t;
        let delta = point - camera.target;
        if t < 0.
            || !point.is_finite()
            || (delta - normal * normal.dot(delta)).length() > floor.radius
        {
            return None;
        }
        let rounded = (point / self.spacing).round() * self.spacing;
        Some(rounded * (Vec3::ONE - normal) + floor.height * normal)
    }

    pub fn floor(
        self,
        camera: &Camera,
        size: egui::Vec2,
        bounds: impl FnOnce() -> Aabb,
    ) -> Option<FloorGrid> {
        if !self.visible || !self.spacing.is_finite() || self.spacing <= 0. {
            return None;
        }
        let target = camera.target;
        let (normal, center) = self.axes(camera);
        let automatic = self.plane == Plane::Auto;
        let extent = if automatic { bounds() } else { Aabb::EMPTY };
        let empty = extent.is_empty();
        let (min, max) = if empty {
            ([0.; 3], [0.; 3])
        } else {
            (extent.min.to_array(), extent.max.to_array())
        };
        // Ask the renderer to put the plane beyond the visible model.
        // Its grid lines are anchored at world zero. Only the fade follows pan.
        let forward = if camera.forward().dot(normal) > 0. {
            normal
        } else {
            -normal
        };
        let mut floor = FloorGrid::orthographic(min, max, forward)?;
        if !automatic {
            floor.height = self.offset;
        } else if empty {
            floor.height = 0.;
        }
        let pixel = camera.world_per_pixel(target, size.y);
        let mut cell = self.spacing;
        // The shader draws major lines every ten divisions. Promote them
        // at extreme zooms to prevent a dense pattern from filling the view.
        while cell < pixel * 2. {
            cell *= 10.;
        }
        floor.cell = cell;
        floor.center = center;
        floor.radius = pixel * size.length() * 1.6;
        Some(floor)
    }
}

#[derive(Clone, Copy)]
pub struct Snap {
    pub distance: f32,
    pub degrees: f32,
    pub percent: f32,
    pub grid: bool,
    pub local: bool,
}

impl Default for Snap {
    fn default() -> Self {
        Self {
            distance: 0.1,
            degrees: 15.,
            percent: 10.,
            grid: false,
            local: false,
        }
    }
}

impl Snap {
    // Single-row handles use parent units. Grid placement always uses
    // model units. A rotated local axis must stay on its own drag line.
    pub fn movement(self, delta: f32, origin: f32, parent_scale: f32) -> f32 {
        let scale = if self.grid { parent_scale } else { 1. };
        let start = if self.grid && !self.local { origin } else { 0. };
        let end = start + delta * scale;
        ((end / self.distance).round() * self.distance - start) / scale
    }
}

#[derive(Default)]
pub struct Precision {
    pub grid: Grid,
    pub always: bool,
    steps: Snap,
}

impl Precision {
    pub const BUTTON_WIDTH: f32 = 96.;

    pub fn snap(&self, shift: bool, local: bool) -> Option<Snap> {
        (self.always != shift).then_some(Snap {
            distance: if self.steps.grid {
                self.grid.spacing
            } else {
                self.steps.distance
            },
            local,
            ..self.steps
        })
    }

    pub fn toolbar(&mut self, ui: &mut egui::Ui) {
        let button = egui::Button::new("Grid & snap").selected(self.grid.visible || self.always);
        let response = ui
            .add_sized([Self::BUTTON_WIDTH, ui.spacing().interact_size.y], button)
            .on_hover_text("Grid plane and transform increments. G toggles the grid.");
        egui::Popup::menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.controls(ui));
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.set_width(248.);
        ui.checkbox(&mut self.grid.visible, "Show grid (G)");
        ui.horizontal(|ui| {
            for (plane, name) in [
                (Plane::Auto, "Auto"),
                (Plane::Xz, "XZ"),
                (Plane::Xy, "XY"),
                (Plane::Yz, "YZ"),
            ] {
                if ui
                    .selectable_value(&mut self.grid.plane, plane, name)
                    .clicked()
                {
                    self.grid.visible = true;
                }
            }
        });
        if self.grid.plane == Plane::Auto {
            ui.weak("Floor in orbit. Faces you in axis views.");
        } else {
            ui.horizontal(|ui| {
                ui.label("Plane offset");
                ui.add(
                    egui::DragValue::new(&mut self.grid.offset)
                        .speed(0.01)
                        .range(-MAX_POSITION..=MAX_POSITION),
                );
            });
        }
        ui.horizontal(|ui| {
            ui.label("Grid spacing");
            ui.add(step(&mut self.grid.spacing));
        });
        ui.separator();
        ui.checkbox(&mut self.always, "Snap transforms");
        ui.weak(if self.always {
            "Hold Shift for free movement."
        } else {
            "Hold Shift to snap."
        });
        ui.checkbox(&mut self.steps.grid, "Snap pivot to grid")
            .on_hover_text(
                "Uses grid spacing even when the grid is hidden. Local axes use relative steps.",
            );
        egui::Grid::new("transform_steps").show(ui, |ui| {
            ui.label("Move");
            if self.steps.grid {
                ui.label(format!("{} (grid)", self.grid.spacing));
            } else {
                ui.add(step(&mut self.steps.distance));
            }
            ui.end_row();
            ui.label("Rotate");
            ui.add(
                egui::DragValue::new(&mut self.steps.degrees)
                    .speed(0.5)
                    .range(0.1..=180.)
                    .suffix("°"),
            );
            ui.end_row();
            ui.label("Scale");
            ui.add(
                egui::DragValue::new(&mut self.steps.percent)
                    .speed(0.5)
                    .range(0.1..=100.)
                    .suffix("%"),
            );
            ui.end_row();
        });
        ui.separator();
        if ui.button("Reset defaults").clicked() {
            *self = Self::default();
        }
    }
}

fn step(value: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .range(0.001..=1000.)
        .speed(0.01)
        .max_decimals(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::ViewExt;
    const SIZE: egui::Vec2 = egui::vec2(800., 600.);

    #[test]
    fn ruler_uses_rendered_plane_and_rounds_only_in_plane_coordinates() {
        let camera = Camera::default();
        for (plane, normal) in [
            (Plane::Xy, Vec3::Z),
            (Plane::Xz, Vec3::Y),
            (Plane::Yz, Vec3::X),
        ] {
            let grid = Grid {
                visible: true,
                plane,
                spacing: 0.25,
                offset: -0.17,
            };
            let floor = grid.floor(&camera, SIZE, || panic!()).unwrap();
            let start = Vec3::splat(0.32) + normal;
            let hit = grid.ruler_point(&camera, floor, start, -normal).unwrap();
            assert!(hit.abs_diff_eq(Vec3::splat(0.25) - normal * 0.42, 1e-5));
            assert!(grid.ruler_point(&camera, floor, start, normal).is_none());
            assert!(
                grid.ruler_point(&camera, floor, start, normal.any_orthogonal_vector())
                    .is_none()
            );
            assert!(
                grid.ruler_point(&camera, floor, Vec3::splat(1e4), -normal)
                    .is_none()
            );
        }
    }

    #[test]
    fn shift_inverts_the_session_choice_and_preserves_custom_steps() {
        let mut settings = Precision::default();
        assert!(settings.snap(false, false).is_none());
        let snap = settings.snap(true, false).unwrap();
        assert_eq!((snap.distance, snap.degrees, snap.percent), (0.1, 15., 10.));
        settings.always = true;
        settings.steps.distance = 0.2;
        settings.grid.spacing = 0.5;
        settings.steps.grid = true;
        assert!(settings.snap(true, false).is_none());
        assert_eq!(settings.snap(false, false).unwrap().distance, 0.5);
        settings.steps.grid = false;
        assert_eq!(settings.snap(false, false).unwrap().distance, 0.2);
    }

    #[test]
    fn automatic_grid_faces_axis_views_beyond_the_visible_model() {
        let grid = Grid {
            visible: true,
            ..Grid::default()
        };
        let mut camera = Camera {
            target: Vec3::new(1., 2., 3.),
            ..Camera::default()
        };
        for (view, center, far_positive) in [
            (View::Front, [1., 2.], false),
            (View::Back, [1., 2.], true),
            (View::Right, [3., 2.], false),
            (View::Left, [3., 2.], true),
            (View::Top, [1., 3.], false),
            (View::Bottom, [1., 3.], true),
            (View::Isometric, [1., 3.], false),
        ] {
            view.apply(&mut camera);
            let floor = grid
                .floor(&camera, SIZE, || Aabb {
                    min: Vec3::splat(-1.),
                    max: Vec3::splat(2.),
                })
                .unwrap();
            assert_eq!(floor.center, center);
            assert!(if far_positive {
                floor.height > 2.
            } else {
                floor.height < -1.
            });
        }
        assert_eq!(
            grid.floor(&camera, SIZE, || Aabb::EMPTY).unwrap().height,
            0.
        );
    }

    #[test]
    fn fixed_and_hidden_grids_skip_bounds_and_zoom_only_changes_display_step() {
        let camera = Camera {
            distance: 5000.,
            ..Camera::default()
        };
        let mut grid = Grid::default();
        assert!(grid.floor(&camera, SIZE, || panic!()).is_none());
        grid.visible = true;
        grid.plane = Plane::Yz;
        grid.offset = -1.2;
        let floor = grid.floor(&camera, SIZE, || panic!()).unwrap();
        assert_eq!(floor.height, -1.2);
        assert!(floor.cell > grid.spacing);
        assert_eq!(grid.spacing, 0.1);
        assert!(floor.radius.is_finite() && floor.radius > 0.);
    }
}
