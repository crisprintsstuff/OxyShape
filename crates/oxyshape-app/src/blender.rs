use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

use eframe::egui;
use oxyshape_core::blender;

use crate::{Action, OxyShapeApp, Session, output_path};

const ADDON: &[u8] = include_bytes!("../../../integrations/blender/oxyshape_bridge.py");
const RECEIVE: &str = "--from-blender";

#[derive(Default)]
pub struct Bridge {
    pub open: bool,
    pub folder: Option<PathBuf>,
}

impl OxyShapeApp {
    // Use another instance so even a dirty project and its undo history stay open.
    pub fn open_blender_input(&mut self) {
        let mut args = std::env::args_os().skip(1);
        if args.next().as_deref() != Some(std::ffi::OsStr::new(RECEIVE)) {
            return;
        }
        if let Some(folder) = args.next().map(PathBuf::from) {
            match blender::receive(&folder) {
                Ok(project) => {
                    self.replace_document(Session::new(project, None, "Blender copy".into(), true));
                    self.status = Ok(
                        "Received a mesh base. Add shapes above it or save as a new project."
                            .into(),
                    );
                }
                Err(error) => self.status = Err(error),
            }
            self.blender.folder = Some(folder);
        }
    }

    pub fn blender_window(&mut self, ctx: &egui::Context) {
        let mut open = self.blender.open;
        egui::Window::new("Blender bridge")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(350.0);
                ui.label("Install the optional add-on in Blender 4.2 or later under Preferences → Add-ons → Install from Disk.");
                if ui.button("Save Blender add-on…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Blender add-on", &["py"])
                        .set_file_name("oxyshape_bridge.py")
                        .save_file()
                {
                    self.status = save_addon(path);
                }
                ui.separator();
                ui.label("Choose the same private folder here and in Blender’s 3D Viewport sidebar (N → OxyShape).");
                if ui.add_enabled(self.bake.is_none(), egui::Button::new("Choose folder…")).clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    self.blender.folder = Some(folder);
                }
                if let Some(folder) = &self.blender.folder {
                    ui.weak(folder.display().to_string());
                }
                ui.separator();
                ui.label("Each send replaces your last transfer. Receive opens the latest mesh as a new object or project.");
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.blender.folder.is_some() && self.enabled(Action::SendBlender),
                        egui::Button::new("Send to Blender")).clicked() {
                        self.request(Action::SendBlender, ctx);
                    }
                    if ui.add_enabled(self.blender.folder.is_some(), egui::Button::new("Receive from Blender")).clicked()
                        && let Some(folder) = &self.blender.folder
                    {
                        self.status = receive_window(folder);
                    }
                });
                ui.weak("Closed meshes up to 250,000 vertices and triangles. Blender returns geometry only.");
            });
        self.blender.open = open;
    }
}

fn save_addon(path: PathBuf) -> Result<String, String> {
    let path = output_path(path, "py")?;
    File::create_new(&path)
        .and_then(|mut file| file.write_all(ADDON))
        .map_err(|e| format!("Save the add-on to a new file: {e}"))?;
    Ok(format!("Saved Blender add-on to {}", path.display()))
}

fn receive_window(folder: &Path) -> Result<String, String> {
    if !folder.join(blender::FROM_BLENDER).is_file() {
        return Err("In Blender, send an active mesh to this folder first.".into());
    }
    let mut child = std::env::current_exe()
        .and_then(|exe| Command::new(exe).arg(RECEIVE).arg(folder).spawn())
        .map_err(|e| format!("Could not open a new OxyShape window: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok("Opening Blender transfer in a new window…".into())
}
