use std::path::{Path, PathBuf};

use oxyshape_core::{Project, save_project};

use crate::{editor::Selection, stack::Groups};

const HISTORY_LIMIT: usize = 100;

#[derive(Clone)]
pub struct Snapshot {
    pub groups: Groups,
    pub project: Project,
    pub selected: Option<Selection>,
    pub spline_point: usize,
}

impl Snapshot {
    pub fn duplicated(&self) -> Option<Self> {
        let Selection(row, child) = self.selected?;
        let mut next = self.clone();
        let (copy, child) = next.project.duplicate(row, child)?;
        if child.is_none() {
            next.groups.copy_after(&next.project, row, 1);
        }
        next.selected = Some(Selection(copy, child));
        Some(next)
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
        let selected = (!project.rows.is_empty()).then_some(Selection(0, None));
        Self {
            saved: (!dirty).then(|| project.clone()),
            current: Snapshot {
                groups: Groups::new(&project),
                project,
                selected,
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
