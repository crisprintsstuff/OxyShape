#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod align;
mod array;
mod bake;
mod blender;
mod cutters;
mod editor;
mod gizmo;
mod isolation;
mod measure;
#[cfg(target_os = "macos")]
mod native_menu;
mod picking;
mod pivot;
mod precision;
mod preview;
mod references;
mod scale;
mod selection;
mod session;
mod spline;
mod stack;
mod symmetry;
mod views;

use std::{path::PathBuf, sync::mpsc};

use eframe::{
    egui,
    egui_wgpu::{self, wgpu},
};
use oxyshape_core::sdf::{MAX_SHAPES, Operation};
use oxyshape_core::{
    BrushRecipe, PROJECT_EXTENSION, Project, check_brush_export, open_brush_recipes, open_project,
};

use bake::{BakeOutput, BakeTarget};
use cutters::Outlines;
use editor::{Selection, item};
use gizmo::{Gizmo, Handle};
use preview::{Motion, Preview, Resolution};
use session::{Session, Snapshot, file_name};
use spline::{PointDrag, SplinePlacement, Target};
use views::ViewExt;

const APP_NAME: &str = "OxyShape";
const ACCENT: egui::Color32 = egui::Color32::from_rgb(232, 149, 104);

#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Import,
    Close,
    Save,
    SaveAs,
    ExportBrush,
    Bake,
    Inspect,
    Wireframe,
    Send,
    Blender,
    SendBlender,
    PublishTandem,
    Undo,
    Redo,
    Duplicate,
    Rename,
    Find,
    Frame,
    FrameSelection,
    SetView(views::View),
    ToggleProjection,
    References,
    ReferenceView(views::View),
    ImportReference,
    Measure,
    ClearRuler,
    ToggleGrid,
    ToggleSnap,
    ToggleAxes,
    Isolate,
    ToggleSymmetryGuides,
    ToggleAmbientOcclusion,
    SetResolution(Resolution),
    SetMotion(Motion),
    SetOutlines(Outlines),
}

const VIEW_TOGGLES: &[(&str, Action)] = &[
    ("Reference images", Action::References),
    ("Isolate selection", Action::Isolate),
    ("Baked mesh preview", Action::Inspect),
    ("Baked mesh wireframe", Action::Wireframe),
    ("Show grid", Action::ToggleGrid),
    ("Snap transforms", Action::ToggleSnap),
    ("Local gizmo axes", Action::ToggleAxes),
    ("Ambient occlusion", Action::ToggleAmbientOcclusion),
    ("Symmetry guides", Action::ToggleSymmetryGuides),
];

const PREVIEW_OPTIONS: &[(&str, &[(&str, Action)])] = &[
    (
        "Viewport resolution",
        &[
            ("100%", Action::SetResolution(Resolution::Full)),
            ("75%", Action::SetResolution(Resolution::ThreeQuarters)),
            ("50%", Action::SetResolution(Resolution::Half)),
        ],
    ),
    (
        "During motion",
        &[
            ("Half resolution", Action::SetMotion(Motion::Half)),
            ("Adaptive", Action::SetMotion(Motion::Adaptive)),
            ("Full detail", Action::SetMotion(Motion::Full)),
        ],
    ),
    (
        "Cutter outlines",
        &[
            ("Selected", Action::SetOutlines(Outlines::Selected)),
            ("All", Action::SetOutlines(Outlines::All)),
            ("Off", Action::SetOutlines(Outlines::Off)),
        ],
    ),
];

const FILE_ACTIONS: &[(&str, Action)] = &[
    ("New", Action::New),
    ("Open…", Action::Open),
    ("Import reference image…", Action::ImportReference),
    ("Import OxyBrush recipe…", Action::Import),
    ("Save", Action::Save),
    ("Save as…", Action::SaveAs),
    ("Export editable OxyBrush project…", Action::ExportBrush),
    ("Bake mesh for OxyBrush…", Action::Bake),
    ("Send to OxyBrush", Action::Send),
    ("Blender bridge…", Action::Blender),
];
const EDIT_ACTIONS: &[(&str, Action)] = &[
    ("Undo", Action::Undo),
    ("Redo", Action::Redo),
    ("Duplicate", Action::Duplicate),
    ("Rename…", Action::Rename),
    ("Find in stack…", Action::Find),
];

#[derive(Clone, Copy)]
enum ViewportDrag {
    Transform(Handle),
    Pivot(Handle),
    Point(PointDrag),
    Reference(references::Drag),
}

struct BakeJob {
    inspection: bool,
    result: mpsc::Receiver<Result<BakeOutput, String>>,
}

struct OxyShapeApp {
    doc: Session,
    preview: Preview,
    references: references::Guides,
    gesture: Option<Snapshot>,
    hovered: Option<Selection>,
    viewport_drag: Option<ViewportDrag>,
    viewport_drag_cancelled: bool,
    precision: precision::Precision,
    measurements: measure::Measurements,
    exact_gap: f32,
    pivot: Option<pivot::Edit>,
    local_axes: bool,
    align_target: align::Target,
    isolate: bool,
    symmetry_guides: bool,
    outlines: Outlines,
    rename: Option<stack::Rename>,
    find: Option<stack::Find>,
    pending: Option<Action>,
    recipes: Vec<BrushRecipe>,
    blender: blender::Bridge,
    brush_path: Option<PathBuf>,
    bake: Option<BakeJob>,
    status: Result<String, String>,
    allow_close: bool,
    #[cfg(target_os = "macos")]
    native_menu: Option<native_menu::NativeMenu>,
}

impl OxyShapeApp {
    fn new(state: egui_wgpu::RenderState) -> Self {
        let project = Project::new_document();
        let mut preview = Preview::new(state);
        preview.frame(&project);
        Self {
            doc: Session::new(project, None, "Untitled".into(), false),
            preview,
            references: Default::default(),
            gesture: None,
            hovered: None,
            viewport_drag: None,
            viewport_drag_cancelled: false,
            precision: Default::default(),
            measurements: Default::default(),
            exact_gap: 0.1,
            pivot: None,
            local_axes: false,
            align_target: Default::default(),
            isolate: false,
            symmetry_guides: true,
            outlines: Outlines::Selected,
            rename: None,
            find: None,
            pending: None,
            recipes: Vec::new(),
            blender: Default::default(),
            brush_path: std::env::var_os("OXYBRUSH_PATH").map(PathBuf::from),
            bake: None,
            status: Ok(String::new()),
            allow_close: false,
            #[cfg(target_os = "macos")]
            native_menu: None,
        }
    }

    fn enabled(&self, action: Action) -> bool {
        match action {
            Action::ImportReference => self
                .references
                .can_import(&self.doc.current.project, &self.preview.camera),
            Action::Rename => {
                self.doc.current.selected.single().is_some()
                    && !self.doc.current.protected()
                    && self.viewport_drag.is_none()
            }
            Action::Inspect => {
                self.preview.inspecting()
                    || (self.bake.is_none()
                        && !self.isolate
                        && self.pivot.is_none()
                        && !self.doc.current.project.is_empty())
            }
            Action::Wireframe => self.preview.can_wireframe(),
            Action::FrameSelection => self.selection_bounds().is_some(),
            Action::Isolate => {
                self.isolate
                    || self
                        .doc
                        .current
                        .selected
                        .can_isolate(&self.doc.current.project)
            }
            Action::Find => {
                !self.doc.current.project.rows.is_empty() && self.viewport_drag.is_none()
            }
            Action::Undo => self.doc.can_undo(),
            Action::Redo => self.doc.can_redo(),
            Action::Duplicate => {
                self.viewport_drag.is_none() && self.doc.current.duplicated().is_some()
            }
            Action::Bake
            | Action::Send
            | Action::SendBlender
            | Action::PublishTandem
            | Action::ExportBrush => self.bake.is_none() && !self.doc.current.project.is_empty(),
            _ => true,
        }
    }

    fn selection_bounds(&self) -> Option<oxyshape_core::Aabb> {
        let scene = self.doc.current.isolated(self.isolate);
        cutters::selection_bounds(scene.as_ref().unwrap_or(&self.doc.current))
    }

    fn checked(&self, action: Action) -> bool {
        match action {
            Action::SetView(view) => view.active(&self.preview.camera),
            Action::References => self.references.open,
            Action::ToggleProjection => self.preview.camera.orthographic,
            Action::Isolate => self.isolate,
            Action::Inspect => self.preview.inspecting(),
            Action::Wireframe => self.preview.wireframe(),
            Action::ToggleGrid => self.precision.grid.visible,
            Action::ToggleSnap => self.precision.always,
            Action::ToggleAxes => self.local_axes,
            Action::ToggleSymmetryGuides => self.symmetry_guides,
            Action::ToggleAmbientOcclusion => self.preview.ambient_occlusion(),
            Action::SetOutlines(value) => self.outlines == value,
            Action::SetResolution(value) => self.preview.quality.resolution == value,
            Action::SetMotion(value) => self.preview.quality.motion == value,
            _ => false,
        }
    }

    fn request(&mut self, action: Action, ctx: &egui::Context) {
        if self.rename.is_some() || self.find.is_some() {
            if matches!(action, Action::Close) {
                self.rename = None;
                self.find = None;
            } else {
                return;
            }
        }
        if matches!(
            action,
            Action::Frame
                | Action::Find
                | Action::FrameSelection
                | Action::Inspect
                | Action::Isolate
                | Action::SetView(_)
                | Action::ReferenceView(_)
                | Action::Measure
                | Action::ClearRuler
                | Action::ToggleGrid
                | Action::ToggleSnap
                | Action::ToggleProjection
                | Action::References
                | Action::ImportReference
        ) && (self.gesture.is_some()
            || self.viewport_drag.is_some()
            || egui::DragAndDrop::has_any_payload(ctx))
        {
            return;
        }
        if matches!(action, Action::Duplicate | Action::Rename)
            && (ctx.text_edit_focused()
                || self.viewport_drag.is_some()
                || egui::DragAndDrop::has_any_payload(ctx))
        {
            return;
        }
        egui::DragAndDrop::clear_payload(ctx);
        self.finish_gesture();
        if matches!(
            action,
            Action::New | Action::Open | Action::Import | Action::Close
        ) && self.doc.dirty()
        {
            self.pending = Some(action);
        } else {
            self.action(action, ctx);
        }
    }

    fn replace_document(&mut self, session: Session) {
        self.blender.disconnect();
        self.doc = session;
        self.find = None;
        self.isolate = false;
        self.measurements.ruler = measure::Ruler::Off;
        self.pivot = None;
        self.rename = None;
        self.hovered = None;
        self.references = Default::default();
        self.gesture = None;
        self.viewport_drag = None;
        self.preview.replace_document(&self.doc.current.project);
    }

    fn finish_gesture(&mut self) {
        if let Some(before) = self.gesture.take() {
            self.doc.record(before);
        }
    }
}

impl OxyShapeApp {
    fn action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::New => {
                let project = Project {
                    rows: Vec::new(),
                    ..Project::new_document()
                };
                self.replace_document(Session::new(project, None, "Untitled".into(), false));
                self.status = Ok(String::new());
            }
            Action::Open => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("OxyShape project", &[PROJECT_EXTENSION])
                    .pick_file()
                {
                    match open_project(&path) {
                        Ok(project) => {
                            let name = file_name(&path);
                            self.replace_document(Session::new(project, Some(path), name, false));
                            self.status = Ok("Project opened".into());
                        }
                        Err(error) => self.status = Err(error),
                    }
                }
            }
            Action::Blender => self.blender.open = true,
            Action::References => {
                self.references.open = !self.references.open;
                ctx.request_repaint();
            }
            Action::ImportReference => {
                if self.enabled(action) {
                    self.references.import(ctx, &self.preview.camera);
                }
            }
            Action::Import => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("OxyBrush project", &["oxb"])
                    .pick_file()
                {
                    match open_brush_recipes(&path) {
                        Ok(recipes) => self.recipes = recipes,
                        Err(error) => self.status = Err(error),
                    }
                }
            }
            Action::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Save | Action::SaveAs => {
                self.save(matches!(action, Action::SaveAs));
            }
            Action::Bake
            | Action::Send
            | Action::SendBlender
            | Action::PublishTandem
            | Action::ExportBrush => self.bake(ctx, action),
            Action::Inspect => {
                if self.enabled(action) {
                    if self.preview.toggle_inspection(&self.doc.current.project) {
                        self.start_bake(ctx, BakeTarget::Preview, self.doc.current.project.clone());
                    }
                    ctx.request_repaint();
                }
            }
            Action::Wireframe => {
                self.preview.toggle_wireframe();
                ctx.request_repaint();
            }
            Action::Undo | Action::Redo => {
                let sampled = self.doc.current.project.requires_sampling();
                let changed = if matches!(action, Action::Undo) {
                    self.doc.undo()
                } else {
                    self.doc.redo()
                };
                if changed && self.blender.stop_live() {
                    self.status = Ok("Live sync paused for history changes.".into());
                }
                if sampled != self.doc.current.project.requires_sampling() {
                    self.preview.replace_document(&self.doc.current.project);
                } else if changed {
                    self.preview.change();
                }
            }
            Action::Find => {
                if self.enabled(action) {
                    self.find = Some(stack::Find::default());
                    ctx.request_repaint();
                }
            }
            Action::Rename => {
                self.rename = stack::Rename::start(&self.doc.current);
                ctx.request_repaint();
            }
            Action::Duplicate => {
                if self.doc.current.protected() {
                    self.status = Err("Unlock the selection before duplicating it.".into());
                } else if self.doc.duplicate() {
                    self.preview.change();
                    self.status = Ok("Duplicated selection in place.".into());
                    ctx.request_repaint();
                } else if self.doc.current.selected.active().is_some() {
                    self.status =
                        Err("Cannot duplicate within the shape and symmetry limits.".into());
                }
            }
            Action::FrameSelection => {
                if let Some(bounds) = self.selection_bounds() {
                    self.preview.camera.frame(bounds);
                    let rect = self.references.viewport;
                    if rect.is_positive() && rect.width() < rect.height() {
                        self.preview.camera.distance =
                            (self.preview.camera.distance / rect.aspect_ratio()).min(1e5);
                    }
                    self.preview.redraw();
                    ctx.request_repaint();
                }
            }
            Action::Isolate => {
                if self.enabled(action) {
                    self.isolate = !self.isolate;
                    ctx.request_repaint();
                }
            }
            Action::Frame => {
                let scene = self.doc.current.isolated(self.isolate);
                self.preview
                    .frame(&scene.as_ref().unwrap_or(&self.doc.current).project);
                ctx.request_repaint();
            }
            Action::SetView(view) | Action::ReferenceView(view) => {
                if matches!(action, Action::ReferenceView(_)) {
                    self.preview.camera.orthographic = true;
                }
                view.apply(&mut self.preview.camera);
                self.preview.redraw();
                ctx.request_repaint();
            }
            Action::ToggleProjection => {
                self.preview.camera.orthographic = !self.preview.camera.orthographic;
                self.preview.redraw();
                ctx.request_repaint();
            }
            Action::Measure => {
                self.pivot = None;
                self.measurements.ruler.toggle();
                ctx.request_repaint();
            }
            Action::ClearRuler => {
                self.measurements.ruler = measure::Ruler::Off;
                ctx.request_repaint();
            }
            Action::ToggleGrid => {
                self.precision.grid.visible = !self.precision.grid.visible;
                self.preview.redraw();
                ctx.request_repaint();
            }
            Action::ToggleSnap => {
                self.precision.always = !self.precision.always;
                ctx.request_repaint();
            }
            Action::ToggleAxes => self.local_axes = !self.local_axes,
            Action::ToggleSymmetryGuides => {
                self.symmetry_guides = !self.symmetry_guides;
                ctx.request_repaint();
            }
            Action::ToggleAmbientOcclusion => {
                self.preview.toggle_ambient_occlusion();
                ctx.request_repaint();
            }
            Action::SetResolution(value) => {
                self.preview.quality.resolution = value;
                ctx.request_repaint();
            }
            Action::SetOutlines(value) => {
                self.outlines = value;
                ctx.request_repaint();
            }
            Action::SetMotion(value) => {
                self.preview.quality.motion = value;
                ctx.request_repaint();
            }
        }
    }

    fn save(&mut self, save_as: bool) -> bool {
        let path = if !save_as {
            self.doc.path.clone()
        } else {
            None
        };
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("OxyShape project", &[PROJECT_EXTENSION])
                .set_file_name(format!("{}.{}", self.doc.name, PROJECT_EXTENSION))
                .save_file()
        });
        let Some(path) = path else { return false };
        let result = output_path(path, PROJECT_EXTENSION).and_then(|path| self.doc.save(path));
        self.status = result.map(|()| "Project saved".into());
        self.status.is_ok()
    }

    fn bake(&mut self, ctx: &egui::Context, action: Action) {
        if !self.enabled(action) {
            return;
        }
        let project = self.doc.current.project.clone();
        let target = if matches!(action, Action::PublishTandem) {
            let (Some(folder), Some(link)) = (&self.blender.folder, &self.blender.link) else {
                return;
            };
            Ok(BakeTarget::Tandem(folder.clone(), link.clone()))
        } else if matches!(action, Action::SendBlender) {
            let Some(folder) = self.blender.folder.clone() else {
                return;
            };
            Ok(BakeTarget::Blender(folder))
        } else if matches!(action, Action::Send) {
            let Some(path) = self.brush_path.take().or_else(bake::pick_oxybrush) else {
                return;
            };
            bake::executable(path).map(BakeTarget::Brush)
        } else if matches!(action, Action::ExportBrush) {
            if let Err(error) = check_brush_export(&project) {
                self.status = Err(error);
                return;
            }
            // A piece name imported from a document may contain path separators.
            let Some(mut path) = rfd::FileDialog::new()
                .add_filter("Editable OxyBrush project", &["oxb"])
                .set_title("Export a new editable OxyBrush project")
                .set_file_name("OxyShape copy.oxb")
                .save_file()
            else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension("oxb");
            }
            Ok(BakeTarget::Editable(path))
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("GLB mesh", &["glb"])
                .set_file_name(format!("{}.glb", self.doc.name))
                .set_title("Bake mesh for OxyBrush")
                .save_file()
            else {
                return;
            };
            output_path(path, "glb").map(BakeTarget::Glb)
        };
        let target = match target {
            Ok(target) => target,
            Err(error) => {
                self.status = Err(error);
                return;
            }
        };
        self.start_bake(ctx, target, project);
    }

    fn start_bake(&mut self, ctx: &egui::Context, target: BakeTarget, project: Project) {
        let name = self.doc.name.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.bake = Some(BakeJob {
            inspection: matches!(target, BakeTarget::Preview),
            result: rx,
        });
        self.status = if matches!(target, BakeTarget::Preview) {
            Ok(String::new())
        } else {
            Ok(format!(
                "Baking {} at resolution {}…",
                name, project.bake_resolution
            ))
        };
        std::thread::spawn(move || {
            let result = target.run(&project, name);
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    fn poll_bake(&mut self) {
        let Some(job) = &self.bake else { return };
        let result = match job.result.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("The bake did not finish.".into()),
            Ok(result) => result,
        };
        let inspection = job.inspection;
        self.bake = None;
        if inspection {
            // An edit, Escape or a document switch may have retired this job.
            if !self.preview.inspection_pending() {
                return;
            }
            if result.is_err() {
                self.preview.discard_inspection();
            }
        }
        self.status = result.map(|output| match output {
            BakeOutput::Preview(result) => {
                self.preview.receive_mesh(result);
                String::new()
            }
            BakeOutput::Tandem(count) => format!(
                "Published {count} triangles. In Blender, choose Update result."
            ),
            BakeOutput::Blender(count) => format!(
                "Sent {count} triangles. In Blender’s OxyShape sidebar, choose Receive from OxyShape."
            ),
            BakeOutput::Glb(count) => format!(
                "Baked {count} triangles. In OxyBrush, choose File → Import mesh as piece…"
            ),
            BakeOutput::Editable(path) => format!(
                "Exported {}. In OxyBrush, choose Tools → SDF modeling…",
                path.display()
            ),
            BakeOutput::Sent { path, name } => {
                self.brush_path = Some(path);
                format!("Asked OxyBrush to open {name} (geometry only).")
            }
        });
    }
}

fn output_path(mut path: PathBuf, extension: &str) -> Result<PathBuf, String> {
    match path.extension() {
        Some(ext) if !ext.eq_ignore_ascii_case(extension) => {
            return Err(format!("Choose a .{extension} filename."));
        }
        None => {
            path.set_extension(extension);
            if path.exists() {
                return Err(format!(
                    "Enter the full .{extension} filename to confirm replacement."
                ));
            }
        }
        _ => {}
    }
    Ok(path)
}

impl OxyShapeApp {
    fn stack_panel(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let can_inspect = self.enabled(Action::Inspect);
        let can_find = self.enabled(Action::Find);
        let can_duplicate = self.enabled(Action::Duplicate);
        let before = self.doc.current.clone();
        let Snapshot {
            groups,
            project,
            selected,
            spline_point,
        } = &mut self.doc.current;
        let mut action = None;
        ui.horizontal(|ui| {
            ui.heading("Shapes");
            if ui
                .add_enabled(can_find, egui::Button::new("Find").small())
                .on_hover_text(if cfg!(target_os = "macos") {
                    "Find in stack (⌘F)"
                } else {
                    "Find in stack (Ctrl+F)"
                })
                .clicked()
            {
                action = Some(Action::Find);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = project.shape_count();
                ui.label(egui::RichText::new(format!("{count} / {MAX_SHAPES}")).weak());
                let locks = groups.locks(project);
                let blocked = selected.active().is_some_and(|id| {
                    locks.inherited(id)
                        || (locks.direct(id)
                            && matches!(id.get(project), Some(oxyshape_core::Row::Group { .. })))
                });
                ui.add_enabled_ui(!blocked && count < MAX_SHAPES, |ui| {
                    ui.menu_button("Add shape", |ui| {
                        if let Some(shape) = editor::shape_menu(ui) {
                            if let Some(next) = stack::add_shape(
                                project,
                                groups,
                                selected.active(),
                                shape,
                                self.preview.camera.target,
                            ) {
                                selected.pick(Some(next), false);
                            }
                            ui.close();
                            if count == 0 {
                                self.preview.frame(project);
                            }
                        }
                    });
                });
            });
        });
        ui.separator();
        groups.toolbar(ui, selected);
        // Reserve space for the three axis rows on short windows.
        let stack_height = if selected.multi() {
            (ui.available_height() - 300.).clamp(77., 194.)
        } else {
            194.
        };
        egui::ScrollArea::vertical()
            .id_salt("stack")
            .max_height(stack_height)
            .show(ui, |ui| {
                ui.set_min_height(77.0);
                if stack::list(ui, project, selected, groups, self.hovered) {
                    action = Some(Action::Rename);
                }
            });
        let locks = groups.locks(project);
        let blocked = locks.blocks(selected);
        if selected.active().is_some() || locks.any() || self.isolate {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.isolate || selected.can_isolate(project),
                        egui::Button::selectable(
                            self.isolate,
                            if self.isolate { "Show all" } else { "Isolate" },
                        ),
                    )
                    .on_hover_text("Show only the current selection in the viewport (I)")
                    .on_disabled_hover_text("Select an enabled shape or group with geometry.")
                    .clicked()
                {
                    action = Some(Action::Isolate);
                }
                if selected.active().is_some() {
                    let unlock = selected.iter().any(|id| locks.direct(id));
                    if ui
                        .add_enabled(
                            unlock || !blocked,
                            egui::Button::new(if unlock { "Unlock" } else { "Lock" }),
                        )
                        .on_hover_text("Protect selected rows from edits in this session")
                        .clicked()
                    {
                        groups.set_locked(project, selected, !unlock);
                    }
                }
                if locks.any() && ui.button("Unlock all").clicked() {
                    groups.unlock_all();
                }
            });
        }
        if blocked {
            ui.weak(if selected.iter().any(|id| locks.inherited(id)) {
                "Locked by a parent group."
            } else if selected.iter().any(|id| locks.direct(id)) {
                "Selection locked."
            } else {
                "Group contains a locked row."
            });
        }
        if selected.multi() {
            ui.horizontal(|ui| {
                ui.strong(format!("{} selected", selected.len()));
                if ui.button("Clear").clicked() {
                    selected.pick(None, false);
                }
            });
        }
        if !blocked && selected.active().is_some() {
            ui.horizontal_wrapped(|ui| {
                if let Some(s) = selected.single() {
                    let index = s.index();
                    let len = s.siblings(project).map_or(0, Vec::len);
                    for (text, direction) in [("Move up", -1), ("Move down", 1)] {
                        let can_move = index.checked_add_signed(direction).is_some_and(|i| i < len);
                        if ui.add_enabled(can_move, egui::Button::new(text)).clicked()
                            && let Some(next) = stack::step(project, groups, s, direction)
                        {
                            selected.pick(Some(next), false);
                        }
                    }
                } else if ui
                    .add_enabled(selected.can_group(project), egui::Button::new("Group selected"))
                    .on_hover_text("Gather at the first selected row in stack order. This can change the Boolean result.")
                    .on_disabled_hover_text("Choose siblings within the three-level limit. Shell cannot start a group.")
                    .clicked() && !selected.group(project, groups)
                {
                    self.status = Err("Grouping would exceed the stack limits.".into());
                }
                if ui
                    .add_enabled(can_duplicate, egui::Button::new("Duplicate"))
                    .on_hover_text(if cfg!(target_os = "macos") {
                        "Copy in place (⌘D)"
                    } else {
                        "Copy in place (Ctrl+D)"
                    })
                    .on_disabled_hover_text("The copies would exceed the shape or symmetry limit.")
                    .clicked()
                {
                    action = Some(Action::Duplicate);
                }
                if selected.multi() {
                    for (label, value) in [("Enable", true), ("Disable", false)] {
                        if ui.button(label).clicked() {
                            selected.set_enabled(project, value);
                        }
                    }
                } else if ui
                    .button("Rename…")
                    .on_hover_text("Rename the selected row (F2)")
                    .clicked()
                {
                    action = Some(Action::Rename);
                }
                if ui.button("Delete").clicked() {
                    selected.delete(project, groups);
                }
            });
        }
        if !blocked && let Some(id) = selected.single() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!locks.protects(id.sibling(id.index() + 1)) && id.can_group(project), egui::Button::new("Group with next"))
                    .on_hover_text("Group this row with the next sibling")
                    .on_disabled_hover_text("Select a row before another at the same level. Groups can be three levels deep. Shell cannot start a group.")
                    .clicked()
                {
                    if id.group(project) {
                        groups.insert(project, id);
                    } else {
                        self.status = Err("Grouping would exceed the stack limits.".into());
                    }
                }
                if id.parent().is_some() && ui.button("Move out of group")
                    .on_hover_text("Move up one level and keep the world transform")
                    .clicked()
                {
                    if let Some(next) = groups.promote(project, id) {
                        selected.pick(Some(next), false);
                    } else {
                        self.status = Err("Cannot move out. The transformed operand exceeds the model limits.".into());
                    }
                }
                if ui.add_enabled(project.shape_count() < MAX_SHAPES, egui::Button::new("Add shell"))
                    .on_hover_text("Hollow the result up to the selected row, keeping its outer surface.")
                    .clicked()
                {
                    use oxyshape_core::sdf::{Primitive, Shape};
                    let shell = Primitive::new(Shape::Sphere { radius: 0.5 }, glam::Vec3::ZERO, Operation::Shell { thickness: 0.1 });
                    if let Some(next) = id.sibling(id.index() + 1).insert(project, shell.into()) {
                        groups.insert(project, next);
                        selected.pick(Some(next), false);
                    } else {
                        self.status = Err("The Shell would exceed the stack limits.".into());
                    }
                }
            });
        }
        if *selected != before.selected {
            *spline_point = 0;
        }
        ui.separator();
        if self.pivot.is_some_and(|edit| {
            project.rows != before.project.rows
                || !edit.matches(project, selected.single())
                || groups.locks(project).protects(edit.id)
        }) {
            self.pivot = None;
        }
        let mut arrangement = None;
        egui::ScrollArea::vertical()
            .id_salt("properties")
            .show(ui, |ui| {
                if !blocked && selected.multi() {
                    if selected.iter().all(|id| id.has_geometry(project)) {
                        arrangement = align::controls(ui, project, selected, &mut self.align_target, &mut self.exact_gap);
                        ui.weak("Drag the gizmo to move or rotate together. Square grips scale uniformly.");
                    } else {
                        ui.weak("Deselect Shell steps to transform together.");
                    }
                    ui.separator();
                }
                if let Some(s) = selected.single() {
                    // Some numeric controls clamp values while drawing. Inspect
                    // a copy so even a focused field cannot change a locked row.
                    let locked = groups.locks(project).protects(s);
                    let mut copy = locked.then(|| project.clone());
                    let inspected = copy.as_mut().unwrap_or(&mut *project);
                    ui.add_enabled_ui(!locked, |ui| {
                        let result = ui.push_id(("pivot", s), |ui| {
                            pivot::controls(ui, inspected, s, &mut self.pivot)
                        }).inner;
                        if let Err(error) = result {
                            self.status = Err(error);
                        }
                        if self.pivot.is_some() {
                            if self.measurements.ruler.active() {
                                self.measurements.ruler = measure::Ruler::Off;
                            }
                            return;
                        }
                        ui.push_id(("array", s), |ui| {
                            array::controls(ui, inspected, s, groups);
                        });
                        ui.push_id(("inspector", s), |ui| {
                            let limit = symmetry::copy_limit(inspected, s);
                            if let Some(target) = item(inspected, s) {
                                editor::inspector(ui, target, spline_point, limit);
                            }
                        });
                    });
                    ui.separator();
                }
                editor::boolean_colors(ui, project);
                ui.separator();
                ui.heading("Mesh bake");
                if self.isolate {
                    ui.label("Saves and exports include the full stack.");
                }
                editor::bake_settings(ui, project);
                editor::smoothing(ui, project);
                ui.horizontal_wrapped(|ui| {
                    let mut inspect = self.preview.inspecting();
                    if ui.add_enabled(can_inspect, egui::Checkbox::new(&mut inspect, "Baked preview"))
                        .on_hover_text("Inspect the full stack at export resolution without writing a file.")
                        .on_disabled_hover_text("Finish baking or pivot editing and leave isolation to inspect the full stack.")
                        .changed() {
                        action = Some(Action::Inspect);
                    }
                    let mut wires = self.preview.wireframe();
                    if ui.add_enabled(self.preview.can_wireframe(), egui::Checkbox::new(&mut wires, "Wireframe"))
                        .on_hover_text("Overlay polygon edges on the baked surface.")
                        .changed() {
                        action = Some(Action::Wireframe);
                    }
                });
                self.preview.mesh_statistics(ui);
                ui.add_enabled_ui(self.bake.is_none() && !project.is_empty(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Bake GLB…").clicked() {
                            action = Some(Action::Bake);
                        }
                        if ui.button("Send to OxyBrush")
                            .on_hover_text("Send a baked mesh without vertex colors. Use Bake GLB to keep colors.")
                            .clicked() {
                            action = Some(Action::Send);
                        }
                    });
                });
            });
        if let Some(command) = arrangement {
            self.status = command.apply(&mut self.doc.current, self.align_target);
        }
        self.track_change(ui.ctx(), before);
        action
    }

    fn track_change(&mut self, ctx: &egui::Context, before: Snapshot) {
        let dragging = ctx.input(|i| i.pointer.primary_down());
        if before.project != self.doc.current.project {
            // Stack edits (including enabling a group) can multiply copies at every level.
            // Reject the whole edit before sending an invalid stack to the renderer.
            if !self.doc.current.project.valid() {
                self.doc.current = before;
                self.status = Err(format!(
                    "Check positions and limits of {MAX_SHAPES} shapes, {MAX_SHAPES} groups and {} active symmetry copies.",
                    oxyshape_core::sdf::MAX_SYMMETRY_EVALUATIONS
                ));
                ctx.request_repaint();
                return;
            }
            if before.project.rows != self.doc.current.project.rows
                || before.project.color_blend_mode != self.doc.current.project.color_blend_mode
            {
                self.preview.change();
                if dragging {
                    self.preview.edit_motion();
                }
            }
            self.gesture.get_or_insert(before);
        }
        if !dragging {
            self.finish_gesture();
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        #[cfg(target_os = "macos")]
        let mut next = ui.horizontal(|ui| self.document_bar(ui)).inner;
        #[cfg(not(target_os = "macos"))]
        let mut next = None;
        #[cfg(not(target_os = "macos"))]
        egui::MenuBar::new().ui(ui, |ui| {
            for (title, commands) in [("File", FILE_ACTIONS), ("Edit", EDIT_ACTIONS)] {
                ui.menu_button(title, |ui| {
                    for &(label, action) in commands {
                        let mut button = egui::Button::new(label);
                        if matches!(action, Action::Duplicate) {
                            button = button.shortcut_text("Ctrl+D");
                        } else if matches!(action, Action::Rename) {
                            button = button.shortcut_text("F2");
                        } else if matches!(action, Action::Find) {
                            button = button.shortcut_text("Ctrl+F");
                        }
                        if ui.add_enabled(self.enabled(action), button).clicked() {
                            next = Some(action);
                            ui.close();
                        }
                    }
                });
            }
            ui.menu_button("View", |ui| {
                ui.menu_button("Standard views", |ui| {
                    if let Some(command) = views::choices(ui, &self.preview.camera) {
                        next = Some(command);
                    }
                });
                if ui
                    .add(
                        egui::Button::selectable(self.preview.camera.orthographic, "Orthographic")
                            .shortcut_text("O"),
                    )
                    .clicked()
                {
                    next = Some(Action::ToggleProjection);
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Frame model").shortcut_text("F"))
                    .clicked()
                {
                    next = Some(Action::Frame);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.enabled(Action::FrameSelection),
                        egui::Button::new("Frame selection").shortcut_text("Shift+F"),
                    )
                    .clicked()
                {
                    next = Some(Action::FrameSelection);
                    ui.close();
                }
                ui.separator();
                for &(label, action) in VIEW_TOGGLES {
                    let mut checked = self.checked(action);
                    if ui
                        .add_enabled(
                            self.enabled(action),
                            egui::Checkbox::new(&mut checked, label),
                        )
                        .changed()
                    {
                        next = Some(action);
                    }
                }
                ui.separator();
                for &(title, options) in PREVIEW_OPTIONS {
                    ui.menu_button(title, |ui| {
                        for &(label, action) in options {
                            if ui.radio(self.checked(action), label).clicked() {
                                next = Some(action);
                                ui.close();
                            }
                        }
                    });
                }
            });
            ui.separator();
            next = self.document_bar(ui).or(next);
        });
        #[cfg(target_os = "macos")]
        {
            let ctx = ui.ctx().clone();
            let native = self
                .native_menu
                .get_or_insert_with(|| native_menu::NativeMenu::install(ctx.clone()));
            for action in native.chosen() {
                if self.pending.is_none() && self.recipes.is_empty() && !self.references.busy() {
                    next = Some(action);
                }
            }
            if let Some(native) = &self.native_menu {
                native.refresh(self);
            }
        }
        next
    }

    fn document_bar(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let title = if self.doc.dirty() {
            format!("{} *", self.doc.name)
        } else {
            self.doc.name.clone()
        };
        let grid = self.precision.grid;
        let choice = views::toolbar(
            ui,
            &self.preview.camera,
            title,
            &mut self.precision,
            &mut self.measurements,
        );
        if self.precision.grid != grid {
            self.preview.redraw();
        }
        choice
    }
}

impl OxyShapeApp {
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(find) = &mut self.find {
            if find.show(ctx, &mut self.doc.current) {
                self.find = None;
                ctx.request_repaint();
            }
            return;
        }
        if let Some(rename) = &mut self.rename {
            if rename.show(ctx, &mut self.doc) {
                self.rename = None;
                ctx.request_repaint();
            }
            return;
        }
        if let Some(next) = self.pending {
            let response = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
                ui.heading("Save changes?");
                ui.label(format!(
                    "Save changes to {} before continuing?",
                    self.doc.name
                ));
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() && self.save(false) {
                        return Some(true);
                    }
                    if ui.button("Discard").clicked() {
                        return Some(true);
                    }
                    ui.button("Cancel").clicked().then_some(false)
                })
                .inner
            });
            if response.inner.is_some() || response.should_close() {
                self.pending = None;
            }
            if response.inner == Some(true) {
                self.action(next, ctx);
            }
        }

        if !self.recipes.is_empty() {
            let response = egui::Modal::new(egui::Id::unique("recipes")).show(ctx, |ui| {
                ui.heading("Import a saved SDF recipe");
                ui.label("Choose a piece from the OxyBrush project.");
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (index, recipe) in self.recipes.iter().enumerate() {
                            let mut label = recipe.name.clone();
                            if recipe.project.source.is_some() {
                                label.push_str(" · Converted mesh");
                            }
                            if !recipe.project.brush_strokes.is_empty() {
                                label.push_str(" · Volume strokes");
                            }
                            if ui.button(label).clicked() {
                                return Some(index);
                            }
                            if recipe.diverged {
                                ui.label(
                                    "This recipe excludes later sculpt or vertex paint edits.",
                                );
                            }
                        }
                        None
                    })
                    .inner
            });
            if let Some(index) = response.inner {
                let recipe = self.recipes.swap_remove(index);
                self.recipes.clear();
                self.replace_document(Session::new(recipe.project, None, recipe.name, true));
                self.status = Ok("Saved OxyBrush recipe imported".into());
            } else if response.should_close() {
                self.recipes.clear();
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.references.busy()
            || self.rename.is_some()
            || self.find.is_some()
            || ctx.text_edit_focused()
            || self.pending.is_some()
            || !self.recipes.is_empty()
        {
            return;
        }
        if (self.pivot.is_some() || !matches!(self.measurements.ruler, measure::Ruler::Off))
            && !self.viewport_drag_cancelled
            && self.viewport_drag.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if let Some(edit) = &mut self.pivot {
                if edit.picking {
                    edit.picking = false;
                } else {
                    self.pivot = None;
                }
                ctx.request_repaint();
            } else {
                self.request(Action::ClearRuler, ctx);
            }
            return;
        }
        if self.preview.inspecting()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.request(Action::Inspect, ctx);
            return;
        }
        if !self.measurements.ruler.active()
            && self.viewport_drag.is_none()
            && !self
                .references
                .editing(&self.doc.current.project, &self.preview.camera)
            && let Some(spline) = self.spline_for()
            && let Some(index) = spline.point_shortcut(ctx)
        {
            self.doc.current.spline_point = index;
        }
        let command = egui::Modifiers::COMMAND;
        let shift_command = command | egui::Modifiers::SHIFT;
        let next = ctx.input_mut(|input| {
            [
                #[cfg(not(target_os = "macos"))]
                (command, egui::Key::N, Action::New),
                #[cfg(not(target_os = "macos"))]
                (command, egui::Key::O, Action::Open),
                #[cfg(not(target_os = "macos"))]
                (shift_command, egui::Key::S, Action::SaveAs),
                #[cfg(not(target_os = "macos"))]
                (command, egui::Key::S, Action::Save),
                #[cfg(not(target_os = "macos"))]
                (command, egui::Key::D, Action::Duplicate),
                #[cfg(not(target_os = "macos"))]
                (command, egui::Key::F, Action::Find),
                (shift_command, egui::Key::Z, Action::Redo),
                (command, egui::Key::Y, Action::Redo),
                (command, egui::Key::Z, Action::Undo),
                (egui::Modifiers::NONE, egui::Key::I, Action::Isolate),
                (egui::Modifiers::NONE, egui::Key::F2, Action::Rename),
                (egui::Modifiers::SHIFT, egui::Key::F, Action::FrameSelection),
                (egui::Modifiers::NONE, egui::Key::F, Action::Frame),
            ]
            .into_iter()
            .find_map(|(mods, key, action)| input.consume_key(mods, key).then_some(action))
        });
        let next = next.or_else(|| ctx.input_mut(views::shortcut));
        if let Some(action) = next {
            self.request(action, ctx);
        }
    }
}

impl eframe::App for OxyShapeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.doc.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Action::Close, &ctx);
        }
        // egui has already cleared the dragged widget on Escape. Restore
        // the snapshot before the inspector can commit a simultaneous release.
        if self.viewport_drag.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if let Some(before) = self.gesture.take() {
                self.doc.current = before;
                self.preview.change();
            }
            self.viewport_drag = None;
            self.viewport_drag_cancelled = true;
        }
        self.poll_bake();
        self.shortcuts(&ctx);
        let menu = egui::Panel::top("menu").show(ui, |ui| self.menus(ui)).inner;
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.blender.syncing() && ui.button("Stop live sync").clicked() {
                    self.blender.stop_live();
                    self.status = Ok("Live sync stopped.".into());
                }
                match &self.status {
                    Ok(status) if !status.is_empty() => {
                        ui.label(status);
                    }
                    Err(error) => {
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    }
                    Ok(_) if self.preview.inspecting() => {
                        ui.label("Drag to orbit · Middle or right drag to pan · Wheel to zoom · M to measure · Esc to return to live");
                    }
                    Ok(_) => {
                        let toggle = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
                        ui.label(format!("{toggle}-click to toggle selection · Shift-click for group · Drag to orbit · Middle or right drag to pan · Wheel to zoom · F to frame"));
                    }
                }
            });
        });
        let panel = egui::Panel::right("shapes")
            .default_size(280.0)
            .size_range(232.0..=420.0)
            .show(ui, |ui| self.stack_panel(ui))
            .inner;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.viewport(ui));
        let reference = self.reference_window(&ctx);
        if let Some(action) = menu.or(panel).or(reference) {
            self.request(action, &ctx);
        }
        self.blender_window(&ctx);
        self.poll_live(&ctx);
        self.poll_reference(&ctx);
        self.dialogs(&ctx);
    }
}

impl OxyShapeApp {
    fn viewport(&mut self, ui: &mut egui::Ui) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if self.preview.inspection_stale(&self.doc.current.project)
            || (self.preview.inspecting() && (self.pivot.is_some() || self.isolate))
        {
            self.preview.discard_inspection();
            ui.ctx().request_repaint();
        }
        self.references.viewport = rect;
        let delta = response.drag_delta();
        let mut navigated = false;
        if !self.viewport_drag_cancelled && response.drag_started_by(egui::PointerButton::Primary) {
            self.viewport_drag = ui.input(|i| i.pointer.press_origin()).and_then(|pointer| {
                if self
                    .references
                    .editing(&self.doc.current.project, &self.preview.camera)
                {
                    return self
                        .references
                        .hit(&self.doc.current.project, &self.preview.camera, pointer)
                        .map(ViewportDrag::Reference);
                }
                if self.preview.inspecting() || self.measurements.ruler.active() {
                    return None;
                }
                if let Some(edit) = self.pivot {
                    if edit.picking {
                        return None;
                    }
                    return self.gizmo_for(rect)?.hit(pointer).map(ViewportDrag::Pivot);
                }
                self.spline_for()
                    .and_then(|spline| {
                        spline.drag(
                            &self.preview.camera,
                            rect,
                            pointer,
                            self.doc.current.spline_point,
                        )
                    })
                    .map(ViewportDrag::Point)
                    .or_else(|| {
                        self.gizmo_for(rect)?
                            .hit(pointer)
                            .map(ViewportDrag::Transform)
                    })
            });
            if let Some(drag) = self.viewport_drag {
                self.gesture = Some(self.doc.current.clone());
                if let ViewportDrag::Point(point) = drag {
                    self.doc.current.spline_point = point.index;
                }
            }
        }
        let primary = response.dragged_by(egui::PointerButton::Primary);
        if primary && let Some(drag) = self.viewport_drag {
            if let (Some(before), Some(delta)) = (&self.gesture, response.total_drag_delta()) {
                let mut project = before.project.clone();
                let snap = self
                    .precision
                    .snap(ui.input(|i| i.modifiers.shift), self.local_axes);
                let model_edit = match (drag, before.selected.active()) {
                    (ViewportDrag::Reference(drag), _) => {
                        drag.apply(&before.project, &mut self.doc.current.project, delta);
                        false
                    }
                    (ViewportDrag::Transform(handle), Some(_)) if before.selected.multi() => handle
                        .transform_many(
                            &mut project,
                            &before.selected,
                            delta,
                            self.local_axes,
                            snap,
                        ),
                    (ViewportDrag::Transform(handle), Some(selected)) => {
                        handle.transform(&mut project, selected, delta, self.local_axes, snap)
                    }
                    (ViewportDrag::Pivot(handle), Some(selected)) => {
                        let valid =
                            handle.move_pivot(&mut project, selected, delta, self.local_axes, snap);
                        if !valid {
                            self.status = Err(pivot::LIMIT.into());
                        } else if matches!(&self.status, Err(e) if e == pivot::LIMIT) {
                            self.status = Ok(String::new());
                        }
                        valid
                    }
                    (ViewportDrag::Point(point), Some(selected)) => {
                        point.apply(&mut project, selected, delta);
                        true
                    }
                    (_, None) => false,
                };
                if model_edit && project != self.doc.current.project {
                    self.doc.current.project = project;
                    self.preview.change();
                    self.preview.edit_motion();
                }
            }
        } else if primary && !self.viewport_drag_cancelled {
            self.preview.camera.orbit(glam::vec2(delta.x, delta.y));
            navigated |= delta != egui::Vec2::ZERO;
        } else if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
        {
            self.preview
                .camera
                .pan(glam::vec2(delta.x, delta.y), rect.height());
            navigated |= delta != egui::Vec2::ZERO;
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.viewport_drag = None;
            self.viewport_drag_cancelled = false;
            self.finish_gesture();
        }
        if response.hovered() && self.viewport_drag.is_none() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.preview.camera.zoom(scroll / 55.0);
                navigated = true;
            }
        }
        if navigated {
            self.preview.motion();
        }
        let isolated = self.doc.current.isolated(self.isolate);
        if self.isolate && isolated.is_none() {
            self.isolate = false;
            ui.ctx().request_repaint();
        }
        self.preview
            .isolation(isolated.as_ref().map(|s| &s.selected));
        let scene = isolated.as_ref().unwrap_or(&self.doc.current);
        self.preview
            .show(ui, rect, &scene.project, self.precision.grid);
        if self.isolate {
            ui.painter().text(
                rect.left_top() + egui::vec2(12., 10.),
                egui::Align2::LEFT_TOP,
                "Isolated · I to show all",
                egui::FontId::proportional(14.),
                ACCENT,
            );
        }
        let previous_hover = self.hovered.take();
        if self.references.paint(
            ui,
            &self.doc.current.project,
            &self.preview.camera,
            &response,
        ) {
            if self.pivot.is_some() {
                pivot::hint(
                    &ui.painter().with_clip_rect(rect),
                    "Lock the reference or close its panel to edit the pivot",
                );
            }
            if self.measurements.ruler.active() {
                self.measurements.paint(
                    &ui.painter().with_clip_rect(rect),
                    &self.preview.camera,
                    &self.doc.current,
                    None,
                    "Lock the reference or close its panel",
                    None,
                );
            }
            if previous_hover.is_some() {
                ui.ctx().request_repaint();
            }
            return;
        }
        let clicked = response.clicked_by(egui::PointerButton::Primary);
        let pointer = if clicked {
            response.interact_pointer_pos()
        } else if !navigated && !response.dragged() && self.viewport_drag.is_none() {
            response.hover_pos()
        } else {
            None
        };
        if let Some(edit) = self.pivot {
            let painter = ui.painter().with_clip_rect(rect);
            if edit.picking {
                let point = pivot::surface(&painter, &mut self.preview, &scene.project, pointer);
                if clicked && let Some(point) = point {
                    let before = self.doc.current.clone();
                    if edit
                        .id
                        .set_group_pivot(&mut self.doc.current.project, point)
                    {
                        self.pivot = Some(pivot::Edit {
                            picking: false,
                            ..edit
                        });
                        self.track_change(ui.ctx(), before);
                    } else {
                        self.status = Err(pivot::LIMIT.into());
                    }
                    ui.ctx().request_repaint();
                }
                return;
            }
            pivot::hint(&painter, "Edit pivot · Esc to finish");
        }
        if self.measurements.ruler.active() {
            let grid = self.precision.grid;
            let on_grid = grid.visible && ui.input(|i| i.modifiers.shift);
            let point = pointer.filter(|_| rect.is_positive()).and_then(|pos| {
                self.preview
                    .viewport_point(&scene.project, rect, pos, on_grid.then_some(grid))
            });
            if pointer.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if clicked && let Some(point) = point {
                self.measurements.ruler.place(point);
                ui.ctx().request_repaint();
            }
            let hint = if on_grid {
                if point.is_some() {
                    "Grid"
                } else {
                    "Aim at the grid"
                }
            } else if !self.preview.pick_ready(&scene.project) {
                "Waiting for settled mesh"
            } else if grid.visible {
                "Surface or Shift for grid"
            } else {
                "Pick a surface"
            };
            self.measurements.paint(
                &ui.painter().with_clip_rect(rect),
                &self.preview.camera,
                &self.doc.current,
                point,
                hint,
                None,
            );
            if previous_hover.is_some() {
                ui.ctx().request_repaint();
            }
            return;
        }
        if self.preview.inspecting() {
            let painter = ui.painter().with_clip_rect(rect);
            pivot::hint(&painter, &self.preview.inspection_hint());
            self.measurements.paint(
                &painter,
                &self.preview.camera,
                &self.doc.current,
                None,
                "",
                None,
            );
            return;
        }
        if self.symmetry_guides {
            symmetry::paint(ui.painter(), rect, &self.preview.camera, scene);
        }
        let overlay = self
            .spline_for()
            .map(|s| s.overlay(&self.preview.camera, rect));
        let hover = overlay
            .as_ref()
            .and_then(|s| s.hit(pointer?, self.doc.current.spline_point));
        let gizmo = self.gizmo_for(rect);
        let handle = gizmo.as_ref().and_then(|g| g.hit(pointer?));
        // Controls take priority. Only pick on click release, never on
        // press: a primary drag over a surface must still orbit.
        let pick_at = pointer.filter(|_| {
            self.pivot.is_none()
                && hover.is_none()
                && handle.is_none()
                && !self.viewport_drag_cancelled
                && rect.is_positive()
        });
        let guide = self
            .outlines
            .paint(ui.painter(), rect, &self.preview.camera, scene, pick_at);
        if self.doc.current.selected.multi() {
            cutters::highlight(ui.painter(), rect, &self.preview.camera, scene, None);
        }
        if let Some(pos) = pick_at
            && (guide.is_some() || self.preview.pick_ready(&scene.project))
        {
            let hit = guide.or_else(|| self.preview.pick(&scene.project, rect, pos));
            let group = ui.input(|i| i.modifiers.shift);
            self.hovered = hit.map(|id| if group { id.parent().unwrap_or(id) } else { id });
            if let Some(target) = self.hovered {
                cutters::highlight(
                    ui.painter(),
                    rect,
                    &self.preview.camera,
                    scene,
                    Some(target),
                );
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if clicked {
                let current = &mut self.doc.current;
                let previous = current.selected.single();
                current
                    .selected
                    .pick(self.hovered, ui.input(|i| i.modifiers.command));
                if current.selected.single() != previous {
                    current.spline_point = 0;
                }
                ui.ctx().request_repaint();
            }
        }
        if self.hovered != previous_hover {
            ui.ctx().request_repaint();
        }
        if let Some(gizmo) = gizmo {
            let active = match self.viewport_drag {
                Some(ViewportDrag::Transform(handle) | ViewportDrag::Pivot(handle)) => {
                    handle.plane()
                }
                None if hover.is_none() => {
                    if let Some(hint) = handle.and_then(Handle::hint) {
                        response
                            .clone()
                            .on_hover_cursor(egui::CursorIcon::Grab)
                            .on_hover_text_at_pointer(hint);
                    }
                    handle.and_then(Handle::plane)
                }
                _ => None,
            };
            gizmo.paint(ui.painter(), active);
            if self.pivot.is_some() {
                gizmo.mark_pivot(ui.painter());
            }
        }
        if let Some(overlay) = overlay {
            overlay.paint(
                &ui.painter().with_clip_rect(rect),
                self.doc.current.spline_point,
                hover,
            );
        }
        if let Some(target) = hover {
            if clicked {
                let before = self.doc.current.clone();
                target.activate(&mut self.doc.current);
                self.track_change(ui.ctx(), before);
                ui.ctx().request_repaint();
            }
            match target {
                Target::Point(_) => {
                    response.on_hover_cursor(egui::CursorIcon::Grab);
                }
                Target::Insert(_) => {
                    response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text_at_pointer("Insert a point here");
                }
            }
        }
        self.measurements.paint(
            &ui.painter().with_clip_rect(rect),
            &self.preview.camera,
            &self.doc.current,
            None,
            "",
            match self.viewport_drag {
                Some(ViewportDrag::Transform(handle)) if handle.moves() => self.gesture.as_ref(),
                _ => None,
            },
        );
    }

    fn spline_for(&self) -> Option<SplinePlacement> {
        if self.preview.inspecting() || self.doc.current.protected() {
            return None;
        }
        SplinePlacement::selected(
            &self.doc.current.project,
            self.doc.current.selected.single()?,
        )
    }

    fn gizmo_for(&self, rect: egui::Rect) -> Option<Gizmo> {
        if self.doc.current.protected() {
            return None;
        }
        if self.doc.current.selected.multi() {
            return Gizmo::many(
                &self.doc.current.project,
                &self.doc.current.selected,
                &self.preview.camera,
                rect,
                self.local_axes,
            );
        }
        let gizmo = Gizmo::new(
            &self.doc.current.project,
            self.doc.current.selected.single()?,
            &self.preview.camera,
            rect,
            self.local_axes,
        )?;
        Some(if self.pivot.is_some() {
            gizmo.for_pivot()
        } else {
            gizmo
        })
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1160.0, 760.0])
        .with_min_inner_size([620.0, 420.0]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../packaging/icons/oxyshape.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration {
            wgpu_setup: egui_wgpu::WgpuSetupCreateNew {
                device_descriptor: std::sync::Arc::new(|adapter| wgpu::DeviceDescriptor {
                    label: Some("OxyShape GPU"),
                    required_limits: adapter.limits(),
                    required_features: adapter.features() & oxy_render::optional_features(),
                    ..Default::default()
                }),
                ..egui_wgpu::WgpuSetupCreateNew::without_display_handle()
            }
            .into(),
            ..Default::default()
        },
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|creation| {
            let mut visuals = egui::Visuals::dark();
            visuals.selection.bg_fill = egui::Color32::from_rgb(106, 66, 48);
            visuals.selection.stroke.color = ACCENT;
            visuals.window_fill = egui::Color32::from_rgb(34, 35, 39);
            visuals.panel_fill = egui::Color32::from_rgb(29, 30, 33);
            creation.egui_ctx.set_visuals(visuals);
            let state = creation
                .wgpu_render_state
                .clone()
                .ok_or("OxyShape needs a WGPU render device.")?;
            let mut app = OxyShapeApp::new(state);
            app.open_blender_input();
            Ok(Box::new(app))
        }),
    )
}
