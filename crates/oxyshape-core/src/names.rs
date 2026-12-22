//! Stack names belong to source operands. Engine recipes never use them as IDs.
use crate::{Project, Row};

pub const MAX_NAME_CHARS: usize = 64;

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MAX_NAME_CHARS
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

impl Row {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Shape { name, .. } | Self::Group { name, .. } => name.as_deref(),
        }
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        let members = match self {
            Self::Group { members, .. } => members.as_slice(),
            Self::Shape { .. } => &[],
        };
        self.name()
            .into_iter()
            .chain(members.iter().filter_map(|m| m.name.as_deref()))
    }

    pub(crate) fn valid_names(&self) -> bool {
        self.names().all(valid)
    }
}

impl Project {
    pub fn has_names(&self) -> bool {
        self.rows.iter().any(|row| row.names().next().is_some())
    }

    /// Empty input restores the automatic type label. Invalid addresses and
    /// invalid names leave the project untouched.
    pub fn rename(
        &mut self,
        row: usize,
        child: Option<usize>,
        text: &str,
    ) -> Result<(), &'static str> {
        let missing = "Select a shape or group to rename.";
        let slot = match (self.rows.get_mut(row).ok_or(missing)?, child) {
            (Row::Shape { name, .. } | Row::Group { name, .. }, None) => name,
            (Row::Group { members, .. }, Some(i)) => &mut members.get_mut(i).ok_or(missing)?.name,
            _ => return Err(missing),
        };
        let name = text.trim();
        if !name.is_empty() && !valid(name) {
            return Err("Use a single line of up to 64 characters.");
        }
        *slot = (!name.is_empty()).then(|| name.to_owned());
        Ok(())
    }
}
