mod live;

use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

use eframe::egui;
use oxyshape_core::blender::{self, tandem};

use crate::{Action, OxyShapeApp, Session, output_path};

const ADDON: &[u8] = include_bytes!("../../../integrations/blender/oxyshape_bridge.py");
const RECEIVE: &str = "--from-blender";

#[derive(Default)]
pub struct Bridge {
    pub open: bool,
    live: Option<live::Live>,
    pub link: Option<tandem::Link>,
    pub folder: Option<PathBuf>,
}

impl Bridge {
    pub fn disconnect(&mut self) {
        self.link = None;
        self.live = None;
    }

    pub fn stop_live(&mut self) -> bool {
        self.live.take().is_some()
    }

    pub fn syncing(&self) -> bool {
        self.live.is_some()
    }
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

    fn pull_tandem(&mut self, frame: bool) -> Result<String, String> {
        let folder = self
            .blender
            .folder
            .as_ref()
            .ok_or("Choose a folder first.")?;
        let project = &self.doc.current.project;
        let (next, link) = tandem::pull(project, folder, self.blender.link.as_ref())?;
        if self.doc.current.groups.has_locks() && next.rows != project.rows {
            return Err("Unlock the stack before pulling Blender edits to its rows.".into());
        }
        let reframe = project.source != next.source && frame;
        self.finish_gesture();
        self.doc.apply_tandem(next);
        self.blender.link = Some(link);
        if reframe {
            self.preview.replace_document(&self.doc.current.project);
        } else {
            self.preview.change();
        }
        Ok("Linked. Edit this stack and publish the result to Blender.".into())
    }

    pub fn blender_window(&mut self, ctx: &egui::Context) {
        let mut open = self.blender.open;
        egui::Window::new("Blender bridge")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(350.0);
                ui.label("Install the Blender 4.2+ add-on under Preferences → Add-ons → Install from Disk.");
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
                    self.blender.disconnect();
                    self.blender.folder = Some(folder);
                }
                if let Some(folder) = &self.blender.folder {
                    ui.weak(folder.display().to_string());
                }
                ui.separator();
                ui.strong("Tandem modeling");
                if let Some(link) = &self.blender.link {
                    let kind = if link.uses_mesh() { "Mesh and stack" } else { "Stack only" };
                    ui.label(format!("{kind} · {}", link.id()));
                    let mut enabled = self.blender.syncing();
                    if ui.add_enabled(self.bake.is_none() || enabled,
                        egui::Checkbox::new(&mut enabled, "Live sync"))
                        .on_hover_text("Automatically pull edits and publish after changes settle. Enable Live sync in Blender too.")
                        .changed() {
                        self.blender.live = enabled.then(live::Live::default);
                        self.status = Ok(if enabled {
                            "Live sync started. Enable Live sync in Blender too.".into()
                        } else {
                            "Live sync stopped.".into()
                        });
                    }
                } else {
                    ui.label("Start a link in Blender. Pull applies changes to this project. A linked mesh replaces its base.");
                }
                ui.add_enabled_ui(self.blender.folder.is_some() && self.bake.is_none(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.blender.syncing(), egui::Button::new("Pull changes")).clicked() {
                            self.status = self.pull_tandem(true);
                        }
                        if ui.add_enabled(!self.blender.syncing() && self.blender.link.is_some() && self.enabled(Action::PublishTandem),
                            egui::Button::new("Publish result")).clicked() {
                            self.request(Action::PublishTandem, ctx);
                        }
                        if self.blender.link.is_some() && ui.button("Disconnect").clicked() {
                            self.blender.disconnect();
                            self.status = Ok("Disconnected. The project is unchanged.".into());
                        }
                    });
                });
                ui.separator();
                ui.strong("Independent copies");
                ui.label("Each send replaces your last transfer. Receive opens a new object or project.");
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
                ui.weak("Use closed meshes up to 250,000 vertices and triangles. Independent copies return geometry only.");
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
