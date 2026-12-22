use std::{path::PathBuf, process::Command};

use oxyshape_core::{Project, bake_brush_link, bake_glb, export_brush_project};

pub enum BakeTarget {
    Glb(PathBuf),
    Editable(PathBuf),
    Brush(PathBuf),
    Blender(PathBuf),
    Tandem(PathBuf, oxyshape_core::blender::tandem::Link),
}

pub enum BakeOutput {
    Glb(usize),
    Blender(usize),
    Tandem(usize),
    Editable(PathBuf),
    Sent { path: PathBuf, name: String },
}

impl BakeTarget {
    pub fn run(self, project: &Project, name: String) -> Result<BakeOutput, String> {
        match self {
            Self::Tandem(folder, link) => link.publish(project, &folder).map(BakeOutput::Tandem),
            Self::Blender(folder) => {
                oxyshape_core::blender::send(project, &folder).map(BakeOutput::Blender)
            }
            Self::Glb(path) => bake_glb(project, &path, &name).map(BakeOutput::Glb),
            Self::Editable(path) => {
                export_brush_project(project, &path, &name)?;
                Ok(BakeOutput::Editable(path))
            }
            Self::Brush(path) => {
                let link = bake_brush_link(project, &name)?;
                let mut child = Command::new(&path)
                    .arg("--link")
                    .arg(link.manifest())
                    .spawn()
                    .map_err(|e| format!("Could not start OxyBrush at {}: {e}", path.display()))?;
                link.keep();
                // A fresh window can stay open for the entire sculpting session.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                Ok(BakeOutput::Sent { path, name })
            }
        }
    }
}

pub fn pick_oxybrush() -> Option<PathBuf> {
    let picker = rfd::FileDialog::new().set_title("Choose the OxyBrush application to launch");
    #[cfg(windows)]
    let picker = picker.add_filter("OxyBrush executable", &["exe"]);
    picker.pick_file()
}

pub fn executable(path: PathBuf) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    let path = if path.is_dir() {
        path.join("Contents/MacOS/oxybrush")
    } else {
        path
    };
    #[cfg(windows)]
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err("Choose the OxyBrush .exe file.".into());
    }
    if !path.is_absolute() || !path.is_file() {
        return Err("OxyBrush not found. Send again to choose its executable.".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_must_be_an_explicit_local_file() {
        let file = std::env::current_exe().unwrap();
        assert!(executable(file.file_name().unwrap().into()).is_err());
        assert!(executable(file.join("missing")).is_err());
        assert_eq!(executable(file.clone()).unwrap(), file);
    }
}
