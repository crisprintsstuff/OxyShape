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

    fn has_names(&self) -> bool {
        self.name().is_some() || self.members().iter().any(Row::has_names)
    }
    pub(crate) fn valid_names(&self) -> bool {
        self.name().is_none_or(valid) && self.members().iter().all(Row::valid_names)
    }

    pub fn rename(&mut self, text: &str) -> Result<(), &'static str> {
        let slot = match self {
            Row::Shape { name, .. } | Row::Group { name, .. } => name,
        };
        let name = text.trim();
        if !name.is_empty() && !valid(name) {
            return Err("Use a single line of up to 64 characters.");
        }
        *slot = (!name.is_empty()).then(|| name.to_owned());
        Ok(())
    }
}

impl Project {
    pub fn has_names(&self) -> bool {
        self.rows.iter().any(Row::has_names)
    }
    pub fn rename(
        &mut self,
        row: usize,
        child: Option<usize>,
        text: &str,
    ) -> Result<(), &'static str> {
        crate::RowPath::new(row, child)
            .get_mut(self)
            .ok_or("Select a shape or group to rename.")?
            .rename(text)
    }
}
