//! Camera commands are session state. Keep the orbit pivot and zoom on every snap.
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use eframe::egui;
use oxy_render::Camera;

use crate::{Action, measure::Measurements, precision::Precision};

pub use oxyshape_core::StandardView as View;

pub trait ViewExt {
    fn angles(self) -> (f32, f32);
    fn apply(self, camera: &mut Camera);
    fn active(self, camera: &Camera) -> bool;
}

pub fn current(camera: &Camera) -> Option<View> {
    VIEWS
        .iter()
        .find(|(_, view)| view.active(camera))
        .map(|(_, view)| *view)
}

pub const VIEWS: &[(&str, View)] = &[
    ("Front", View::Front),
    ("Back", View::Back),
    ("Left", View::Left),
    ("Right", View::Right),
    ("Top", View::Top),
    ("Bottom", View::Bottom),
    ("Isometric", View::Isometric),
];

impl ViewExt for View {
    fn angles(self) -> (f32, f32) {
        match self {
            Self::Front => (0., 0.),
            Self::Back => (PI, 0.),
            Self::Left => (-FRAC_PI_2, 0.),
            Self::Right => (FRAC_PI_2, 0.),
            Self::Top => (0., FRAC_PI_2),
            Self::Bottom => (0., -FRAC_PI_2),
            // Equal foreshortening along X, Y and Z.
            Self::Isometric => (FRAC_PI_4, (1. / 3_f32.sqrt()).asin()),
        }
    }

    fn apply(self, camera: &mut Camera) {
        let (yaw, pitch) = self.angles();
        camera.snap(yaw, pitch);
        camera.roll = 0.;
        if self == Self::Isometric {
            camera.orthographic = true;
        }
    }

    fn active(self, camera: &Camera) -> bool {
        let (yaw, pitch) = self.angles();
        camera.roll == 0.
            && (self != Self::Isometric || camera.orthographic)
            && (camera.yaw, camera.pitch) == (yaw, pitch)
    }
}

pub fn choices(ui: &mut egui::Ui, camera: &Camera) -> Option<Action> {
    for &(name, view) in VIEWS {
        if ui.selectable_label(view.active(camera), name).clicked() {
            ui.close();
            return Some(Action::SetView(view));
        }
    }
    None
}

pub fn toolbar(
    ui: &mut egui::Ui,
    camera: &Camera,
    title: String,
    precision: &mut Precision,
    measurements: &mut Measurements,
) -> Option<Action> {
    const VIEW_WIDTH: f32 = 100.;
    const PROJECTION_WIDTH: f32 = 102.;
    let width = (ui.available_width()
        - VIEW_WIDTH
        - PROJECTION_WIDTH
        - Precision::BUTTON_WIDTH
        - Measurements::WIDTH
        - ui.spacing().item_spacing.x * 4.)
        .max(0.);
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(title).truncate());
        },
    );

    let measure = measurements.toolbar(ui);
    precision.toolbar(ui);
    let name = VIEWS
        .iter()
        .find(|(_, v)| v.active(camera))
        .map_or("Free orbit", |(name, _)| *name);
    let choice = egui::ComboBox::from_id_salt("standard_views")
        .width(VIEW_WIDTH)
        .selected_text(name)
        .show_ui(ui, |ui| choices(ui, camera));
    choice.response.on_hover_text("Standard views");
    let projection = if camera.orthographic {
        "Orthographic"
    } else {
        "Perspective"
    };
    if ui
        .add_sized(
            [PROJECTION_WIDTH, ui.spacing().interact_size.y],
            egui::Button::new(projection).selected(camera.orthographic),
        )
        .on_hover_text("Switch between perspective and orthographic projection (O)")
        .clicked()
    {
        return Some(Action::ToggleProjection);
    }
    measure.or(choice.inner.flatten())
}

// Accept a single unmodified press. Holding a key must not cycle a toggle,
// and Command/Ctrl+O belongs to Open (including the native macOS menu).
pub fn shortcut(input: &mut egui::InputState) -> Option<Action> {
    let mut pressed = None;
    input.events.retain(|event| {
        if let egui::Event::Key {
            key: key @ (egui::Key::O | egui::Key::G | egui::Key::M),
            pressed: true,
            repeat,
            modifiers,
            ..
        } = event
            && modifiers.is_none()
        {
            if !repeat {
                pressed = Some(match key {
                    egui::Key::G => Action::ToggleGrid,
                    egui::Key::M => Action::Measure,
                    _ => Action::ToggleProjection,
                });
            }
            return false;
        }
        true
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};

    #[test]
    fn axis_views_keep_pan_zoom_and_projection_and_have_stable_screen_axes() {
        let viewport = Vec2::new(798., 507.);
        for (view, eye, up) in [
            (View::Front, Vec3::Z, Vec3::Y),
            (View::Back, -Vec3::Z, Vec3::Y),
            (View::Left, -Vec3::X, Vec3::Y),
            (View::Right, Vec3::X, Vec3::Y),
            (View::Top, Vec3::Y, -Vec3::Z),
            (View::Bottom, -Vec3::Y, Vec3::Z),
        ] {
            for orthographic in [true, false] {
                let mut camera = Camera {
                    target: Vec3::new(2., -1., 3.),
                    distance: 7.,
                    roll: 0.5,
                    orthographic,
                    ..Camera::default()
                };
                let before = camera;
                view.apply(&mut camera);
                assert!(view.active(&camera));
                assert_eq!(camera.target, before.target);
                assert_eq!(camera.distance, before.distance);
                assert_eq!(camera.orthographic, orthographic);
                assert!(camera.forward().abs_diff_eq(-eye, 1e-6));
                assert!(camera.up().abs_diff_eq(up, 1e-6));
                let point = camera.target + up * 0.3 + up.cross(eye) * 0.4;
                let pixel = camera.project(point, viewport).unwrap();
                assert!(pixel.x > viewport.x * 0.5 && pixel.y < viewport.y * 0.5);
                let (origin, ray) = camera.ray(pixel, viewport);
                assert!((point - origin).cross(ray).length() < 0.001);
                camera.orthographic = !orthographic;
                assert!(
                    camera
                        .project(point, viewport)
                        .unwrap()
                        .abs_diff_eq(pixel, 0.001)
                );
                camera.orbit(Vec2::new(5., 2.));
                assert!(!view.active(&camera));
            }
        }
    }

    #[test]
    fn isometric_has_equal_projected_axis_lengths_and_no_perspective() {
        let mut camera = Camera::default();
        View::Isometric.apply(&mut camera);
        assert!(camera.orthographic && View::Isometric.active(&camera));
        let size = Vec2::new(900., 600.);
        let pixels =
            [Vec3::X, Vec3::Y, Vec3::Z].map(|p| camera.project(p, size).unwrap() - size * 0.5);
        for delta in pixels {
            assert!((delta.length() - pixels[0].length()).abs() < 0.001);
        }
        assert!(pixels.iter().sum::<Vec2>().length() < 0.001);
        camera.orthographic = false;
        assert!(!View::Isometric.active(&camera));
    }

    #[test]
    fn view_toggles_ignore_repeats_and_leave_modified_and_spline_keys_alone() {
        use egui::{Event, Key, Modifiers};
        let mut input = egui::InputState::default();
        let press = |key, modifiers, repeat| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers,
        };
        input.events = vec![
            press(Key::O, Modifiers::COMMAND, false),
            press(Key::M, Modifiers::COMMAND, false),
            press(Key::M, Modifiers::NONE, true),
            press(Key::G, Modifiers::COMMAND, false),
            press(Key::G, Modifiers::NONE, true),
            press(Key::Num1, Modifiers::NONE, false),
            press(Key::O, Modifiers::NONE, true),
        ];
        assert!(shortcut(&mut input).is_none());
        input.events.push(press(Key::M, Modifiers::NONE, false));
        assert!(matches!(shortcut(&mut input), Some(Action::Measure)));
        assert!(input.consume_key(Modifiers::COMMAND, Key::M));
        input.events.push(press(Key::G, Modifiers::NONE, false));
        assert!(matches!(shortcut(&mut input), Some(Action::ToggleGrid)));
        assert!(shortcut(&mut input).is_none());
        assert!(input.consume_key(Modifiers::COMMAND, Key::G));
        input.events.push(press(Key::O, Modifiers::NONE, false));
        assert!(matches!(
            shortcut(&mut input),
            Some(Action::ToggleProjection)
        ));
        assert!(shortcut(&mut input).is_none());
        assert!(input.consume_key(Modifiers::COMMAND, Key::O));
        assert!(input.consume_key(Modifiers::NONE, Key::Num1));
    }
}
