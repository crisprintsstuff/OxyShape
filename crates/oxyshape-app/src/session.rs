use std::path::{Path, PathBuf};

use oxyshape_core::{Project, save_project};

use crate::{editor::Selection, selection::SelectionSet, stack::Groups};

const HISTORY_LIMIT: usize = 100;

#[derive(Clone)]
pub struct Snapshot {
    pub groups: Groups,
    pub project: Project,
    pub selected: SelectionSet,
    pub spline_point: usize,
}

impl Snapshot {
    pub fn protected(&self) -> bool {
        self.groups.locks(&self.project).blocks(&self.selected)
    }

    pub fn duplicated(&self) -> Option<Self> {
        self.selected.active()?;
        if self.protected() {
            return None;
        }
        let mut next = self.clone();
        next.selected
            .duplicate_into(&mut next.project, &mut next.groups)
            .then_some(next)
    }
}

pub struct Session {
    pub current: Snapshot,
    pub path: Option<PathBuf>,
    pub name: String,
    saved: Option<Project>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Session {
    pub fn new(project: Project, path: Option<PathBuf>, name: String, dirty: bool) -> Self {
        let selected = (!project.rows.is_empty()).then_some(Selection::new(0, None));
        Self {
            saved: (!dirty).then(|| project.clone()),
            current: Snapshot {
                groups: Groups::new(&project),
                project,
                selected: selected.into(),
                spline_point: 0,
            },
            path,
            name,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.current.project)
    }

    pub fn save(&mut self, path: PathBuf) -> Result<(), String> {
        save_project(&self.current.project, &path)?;
        self.name = file_name(&path);
        self.path = Some(path);
        self.saved = Some(self.current.project.clone());
        Ok(())
    }

    pub fn record(&mut self, before: Snapshot) {
        if before.project != self.current.project {
            if self.undo.len() == HISTORY_LIMIT {
                self.undo.remove(0);
            }
            self.undo.push(before);
            self.redo.clear();
        }
    }

    pub fn apply_tandem(&mut self, project: Project) {
        if self.current.project == project {
            return;
        }
        let before = self.current.clone();
        if before.project.rows != project.rows {
            self.current.groups = Groups::new(&project);
            self.current.selected = Default::default();
            self.current.spline_point = 0;
        }
        self.current.project = project;
        self.record(before);
        self.trim_asset_history();
    }

    // Imports and tandem pulls can introduce new allocations. Keep the usual 100-step
    // history for ordinary edits, but cap memory after repeated replacements.
    pub fn trim_asset_history(&mut self) {
        let mut seen = Vec::new();
        let mut bases = Vec::new();
        let mut bytes = 0;
        for (index, snapshot) in self.undo.iter().enumerate().rev() {
            if let Some(base) = &snapshot.project.source
                && !bases
                    .iter()
                    .any(|other| std::sync::Arc::ptr_eq(other, &base.0))
            {
                bytes += base.0.bytes();
                bases.push(base.0.clone());
            }
            for r in snapshot.project.references.values() {
                if !seen.iter().any(|other| r.image.same_asset(other)) {
                    bytes += r.image.storage_bytes();
                    seen.push(r.image.clone());
                }
            }
            // Keep the immediate undo even for a full seven-view document.
            if bytes > 160 * 1024 * 1024 && index + 1 < self.undo.len() {
                self.undo.drain(..=index);
                break;
            }
        }
    }

    pub fn duplicate(&mut self) -> bool {
        let Some(next) = self.current.duplicated() else {
            return false;
        };
        let before = std::mem::replace(&mut self.current, next);
        self.record(before);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        if let Some(before) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.current, before));
            return true;
        }
        false
    }

    pub fn redo(&mut self) -> bool {
        if let Some(after) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.current, after));
            return true;
        }
        false
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use oxyshape_core::{MeshBase, sdf::MeshSource};

    #[test]
    fn tandem_pull_is_one_undoable_edit_and_retains_document_identity() {
        let initial = Project::default();
        let path = PathBuf::from("part.oxyshape");
        let mut doc = Session::new(initial.clone(), Some(path.clone()), "part".into(), false);
        let mut edited = initial.clone();
        edited.source = Some(MeshBase(std::sync::Arc::new(
            MeshSource::new(
                vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
                vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]],
            )
            .unwrap(),
        )));
        assert!(edited.group_with_next(0));
        doc.apply_tandem(edited.clone());
        doc.apply_tandem(edited.clone());
        assert!(doc.dirty() && doc.current.selected.active().is_none());
        assert!(doc.undo());
        assert!(!doc.dirty() && !doc.can_undo());
        assert_eq!(doc.current.project, initial);
        assert!(doc.redo());
        assert_eq!(doc.current.project, edited);
        assert_eq!(doc.path, Some(path));
    }
}
