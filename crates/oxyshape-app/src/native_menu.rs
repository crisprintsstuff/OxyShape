use std::sync::mpsc;

use eframe::egui;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::{Action, EDIT_ACTIONS, FILE_ACTIONS, OxyShapeApp, PREVIEW_OPTIONS, VIEW_TOGGLES};

pub struct NativeMenu {
    _menu: Menu,
    actions: Vec<(MenuItem, Action)>,
    checks: Vec<(CheckMenuItem, Action)>,
    events: mpsc::Receiver<MenuEvent>,
}

impl NativeMenu {
    pub fn install(ctx: egui::Context) -> Self {
        let (sender, events) = mpsc::channel();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        }));
        let menu = Menu::new();
        let app = Submenu::new("OxyShape", true);
        let _ = app.append_items(&[
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(Some("Hide OxyShape")),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
        ]);
        let mut actions = Vec::new();
        add(&app, &mut actions, "Quit OxyShape", Action::Close);
        let _ = menu.append(&app);

        for (title, commands) in [("File", FILE_ACTIONS), ("Edit", EDIT_ACTIONS)] {
            let submenu = Submenu::new(title, true);
            for &(label, action) in commands {
                add(&submenu, &mut actions, label, action);
            }
            let _ = menu.append(&submenu);
        }

        let view = Submenu::new("View", true);
        add(&view, &mut actions, "Frame model", Action::Frame);
        add(
            &view,
            &mut actions,
            "Frame selection",
            Action::FrameSelection,
        );
        let mut checks = Vec::new();
        let presets = Submenu::new("Standard views", true);
        for &(label, preset) in crate::views::VIEWS {
            let item = CheckMenuItem::new(label, true, false, None);
            let _ = presets.append(&item);
            checks.push((item, Action::SetView(preset)));
        }
        let _ = view.append(&presets);
        let projection = CheckMenuItem::new("Orthographic", true, false, None);
        let _ = view.append(&projection);
        checks.push((projection, Action::ToggleProjection));
        for &(label, action) in VIEW_TOGGLES {
            let item = CheckMenuItem::new(label, true, false, None);
            let _ = view.append(&item);
            checks.push((item, action));
        }
        for &(title, options) in PREVIEW_OPTIONS {
            let section = Submenu::new(title, true);
            for &(label, action) in options {
                let item = CheckMenuItem::new(label, true, false, None);
                let _ = section.append(&item);
                checks.push((item, action));
            }
            let _ = view.append(&section);
        }
        let _ = menu.append(&view);

        let window = Submenu::new("Window", true);
        let _ = window.append_items(&[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::maximize(None),
        ]);
        window.set_as_windows_menu_for_nsapp();
        let _ = menu.append(&window);
        menu.init_for_nsapp();
        Self {
            _menu: menu,
            actions,
            checks,
            events,
        }
    }

    pub fn chosen(&self) -> Vec<Action> {
        self.events
            .try_iter()
            .filter_map(|event| {
                if let Some((_, action)) =
                    self.checks.iter().find(|(item, _)| item.id() == &event.id)
                {
                    return Some(*action);
                }
                self.actions
                    .iter()
                    .find_map(|(item, action)| (item.id() == &event.id).then_some(*action))
            })
            .collect()
    }

    pub fn refresh(&self, app: &OxyShapeApp) {
        for (item, action) in &self.actions {
            let enabled = app.enabled(*action);
            if item.is_enabled() != enabled {
                item.set_enabled(enabled);
            }
        }
        for (item, action) in &self.checks {
            let enabled = app.enabled(*action);
            if item.is_enabled() != enabled {
                item.set_enabled(enabled);
            }
            let checked = app.checked(*action);
            if item.is_checked() != checked {
                item.set_checked(checked);
            }
        }
    }
}

fn add(menu: &Submenu, actions: &mut Vec<(MenuItem, Action)>, label: &str, action: Action) {
    let shortcut = match action {
        Action::Find => Some((Modifiers::META, Code::KeyF)),
        Action::Duplicate => Some((Modifiers::META, Code::KeyD)),
        Action::New => Some((Modifiers::META, Code::KeyN)),
        Action::Open => Some((Modifiers::META, Code::KeyO)),
        Action::Save => Some((Modifiers::META, Code::KeyS)),
        Action::SaveAs => Some((Modifiers::META | Modifiers::SHIFT, Code::KeyS)),
        Action::Close => Some((Modifiers::META, Code::KeyQ)),
        _ => None,
    };
    let item = MenuItem::new(
        label,
        true,
        shortcut.map(|(mods, key)| Accelerator::new(mods, key)),
    );
    let _ = menu.append(&item);
    actions.push((item, action));
}
