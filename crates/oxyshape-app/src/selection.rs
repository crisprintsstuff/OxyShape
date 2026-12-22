//! Ordered source rows. The last pick supplies the local axes. An ancestor
//! and descendant cannot both participate in the same edit.
use crate::{
    editor::{self, Selection},
    stack::Groups,
};
use oxyshape_core::{Project, Row};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SelectionSet {
    rows: Vec<Selection>,
    anchor: Option<Selection>,
}

impl From<Option<Selection>> for SelectionSet {
    fn from(id: Option<Selection>) -> Self {
        Self {
            rows: id.into_iter().collect(),
            anchor: id,
        }
    }
}

impl SelectionSet {
    pub fn active(&self) -> Option<Selection> {
        self.rows.last().copied()
    }
    pub fn single(&self) -> Option<Selection> {
        match self.rows.as_slice() {
            [id] => Some(*id),
            _ => None,
        }
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn multi(&self) -> bool {
        self.len() > 1
    }
    pub fn iter(&self) -> impl Iterator<Item = Selection> + '_ {
        self.rows.iter().copied()
    }
    pub fn contains(&self, id: Selection) -> bool {
        self.rows.contains(&id)
    }
    pub fn covers(&self, id: Selection) -> bool {
        self.iter().any(|s| s.contains(id))
    }
    pub fn pick(&mut self, id: Option<Selection>, toggle: bool) {
        if !toggle {
            *self = id.into();
        } else if let Some(id) = id {
            let remove = self.contains(id);
            self.rows.retain(|&s| !s.contains(id) && !id.contains(s));
            if !remove {
                self.rows.push(id)
            }
            self.anchor = self.active();
        }
    }

    /// Replace newly hidden members with their visible header, retaining
    /// selections outside the folded subtree and the active row order.
    pub fn fold(&mut self, header: Option<Selection>) {
        let mut visible = Vec::new();
        for id in self.iter() {
            let row = match header {
                Some(group) if group.contains(id) => group,
                Some(_) => id,
                None => Selection::root(id.top()),
            };
            visible.retain(|&previous| previous != row);
            visible.push(row);
        }
        self.rows = visible;
        self.anchor = self.active();
    }

    /// Ranges follow the visible stack, preserving the original click as
    /// the anchor on repeated Shift-clicks. A selected header owns its span.
    pub fn range(&mut self, end: Selection, visible: impl Iterator<Item = Selection>) {
        let Some(start) = self.anchor else {
            return self.pick(Some(end), false);
        };
        let mut ids: Vec<_> = visible
            .filter(|id| (start.min(end)..=start.max(end)).contains(id))
            .collect();
        if !ids.contains(&start) {
            return self.pick(Some(end), false);
        }
        ids.sort_unstable();
        self.rows.clear();
        for id in ids {
            if !self.covers(id) {
                self.rows.push(id)
            }
        }
        if start > end {
            self.rows.reverse()
        }
    }

    fn ordered(&self) -> Vec<Selection> {
        let mut ids = self.rows.clone();
        ids.sort_unstable();
        ids
    }

    // Each inserted copy shifts later siblings, including the parents of
    // any selected rows further down the stack.
    fn copy_path(&self, id: Selection) -> Selection {
        let index = id.index()
            + self
                .iter()
                .filter(|s| s.parent() == id.parent() && s.index() <= id.index())
                .count();
        match id.parent() {
            Some(parent) => self.copy_path(parent).child(index),
            None => Selection::root(index),
        }
    }

    /// Edit the candidate snapshot. It is discarded in full if the
    /// expanded stack exceeds a limit.
    pub fn duplicate_into(&mut self, project: &mut Project, groups: &mut Groups) -> bool {
        for id in self.ordered().into_iter().rev() {
            let Some(rows) = id.siblings_mut(project) else {
                return false;
            };
            let Some(row) = rows.get(id.index()) else {
                return false;
            };
            rows.insert(id.index() + 1, row.clone());
            groups.copy_after(project, id, 1);
        }
        if !project.valid() {
            return false;
        }
        self.rows = self.iter().map(|id| self.copy_path(id)).collect();
        self.anchor = self.active();
        true
    }

    pub fn delete(&mut self, project: &mut Project, groups: &mut Groups) {
        if groups.locks(project).blocks(self) {
            return;
        }
        let mut next = None;
        for id in self.ordered().into_iter().rev() {
            next = editor::remove(project, groups, id);
        }
        *self = next.into();
    }

    pub fn set_enabled(&self, project: &mut Project, value: bool) {
        for id in self.iter() {
            match id.get_mut(project) {
                Some(Row::Shape { primitive, .. }) => primitive.enabled = value,
                Some(Row::Group { group, .. }) => group.enabled = value,
                None => {}
            }
        }
    }

    pub fn can_group(&self, p: &Project) -> bool {
        let Some(first) = self.iter().min() else {
            return false;
        };
        self.multi()
            && self
                .iter()
                .all(|id| id == first || first.can_group_with(p, id))
    }

    pub fn group(&mut self, p: &mut Project, groups: &mut Groups) -> bool {
        if !self.can_group(p) || groups.locks(p).blocks(self) {
            return false;
        }
        let ids = self.ordered();
        let first = ids[0];
        let mut next = p.clone();
        let mut views = groups.clone();
        // Gathering toward the first selected row leaves the remaining
        // source indices stable, even with gaps between selections.
        for (offset, &id) in ids.iter().enumerate().skip(1) {
            let to = first.index() + offset;
            if id.index() != to && views.move_row(&mut next, id, to).is_none() {
                return false;
            }
        }
        if !first.group_range(&mut next, ids.len()) {
            return false;
        }
        views.insert(&next, first);
        *self = Some(first).into();
        *p = next;
        *groups = views;
        true
    }
}

#[cfg(test)]
mod tests;
