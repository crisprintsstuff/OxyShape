//! The editor keeps one v17 modifier beside each source operand. The shared
//! stack evaluates those modifiers. These iterators are for selectable
//! outlines and explicit conversion to independent operands.
use std::borrow::Cow;

use glam::{Quat, Vec3};

use crate::{ArraySpace, Group, LinearArray, MAX_SHAPES, Member, Project, Row};

fn step(array: LinearArray, rotation: Quat) -> Vec3 {
    match array.space {
        ArraySpace::World => array.spacing,
        ArraySpace::Local => rotation * array.spacing,
    }
}

pub fn instance_count(array: Option<LinearArray>) -> usize {
    array
        .filter(|a| a.enabled)
        .map_or(1, |a| usize::from(a.count))
}

impl Member {
    pub fn instances(&self, parent: &Group) -> impl Iterator<Item = Self> {
        // Centers are stored before the group transform. A unit of spacing
        // must remain one model unit even in a scaled group.
        let offset = self.array.map_or(Vec3::ZERO, |a| {
            let rotation = parent.rotation();
            step(a, rotation * self.primitive.shape.rotation())
        });
        (0..instance_count(self.array)).map(move |i| {
            let mut copy = self.clone();
            copy.array = None;
            if i != 0 {
                copy.primitive.center +=
                    parent.rotation().conjugate() * (offset * i as f32) / parent.scale;
            }
            copy
        })
    }
}

impl Row {
    pub fn array(&self) -> Option<LinearArray> {
        match self {
            Self::Shape { array, .. } | Self::Group { array, .. } => *array,
        }
    }

    pub fn instances(&self) -> impl Iterator<Item = Cow<'_, Self>> {
        let array = self.array();
        (0..instance_count(array)).map(move |i| {
            let Some(a) = array else {
                return Cow::Borrowed(self);
            };
            let mut copy = self.clone();
            match &mut copy {
                Self::Shape {
                    primitive, array, ..
                } => {
                    *array = None;
                    if i != 0 {
                        primitive.center += step(a, primitive.shape.rotation()) * i as f32;
                    }
                }
                Self::Group { group, array, .. } => {
                    *array = None;
                    if i != 0 {
                        group.center += step(a, group.rotation()) * i as f32;
                    }
                }
            }
            Cow::Owned(copy)
        })
    }

    pub(crate) fn slots(&self) -> usize {
        let size = match self {
            Self::Shape { .. } => 1,
            Self::Group { members, .. } => members.iter().map(|m| instance_count(m.array)).sum(),
        };
        size * instance_count(self.array())
    }

    // Project v17 stores modifiers on rows and members. Reject a second
    // source of truth inside an embedded engine operand before saving.
    pub(crate) fn arrays_on_rows_only(&self) -> bool {
        match self {
            Self::Shape { primitive, .. } => primitive.array.is_none(),
            Self::Group { group, members, .. } => {
                group.array.is_none() && members.iter().all(|m| m.primitive.array.is_none())
            }
        }
    }
}

impl Project {
    pub fn has_arrays(&self) -> bool {
        self.rows.iter().any(|row| row.array().is_some()
            || matches!(row, Row::Group { members, .. } if members.iter().any(|m| m.array.is_some())))
    }

    /// Shape-slot ceiling for the selected array. Radial symmetry and
    /// position bounds are checked on the entire candidate before commit.
    pub fn array_capacity(&self, row: usize, child: Option<usize>) -> usize {
        let Some(item) = self.rows.get(row) else {
            return 0;
        };
        let outer = instance_count(item.array());
        let (used, cost) = match (item, child) {
            (Row::Group { members, .. }, Some(i)) => {
                let Some(member) = members.get(i) else {
                    return 0;
                };
                (instance_count(member.array), outer)
            }
            (_, None) => (outer, item.slots().checked_div(outer).unwrap_or(0)),
            _ => return 0,
        };
        (used
            + MAX_SHAPES
                .saturating_sub(self.shape_count())
                .checked_div(cost)
                .unwrap_or(0))
        .min(usize::from(crate::sdf::MAX_ARRAY_COUNT))
    }

    pub fn array_mut(
        &mut self,
        row: usize,
        child: Option<usize>,
    ) -> Option<&mut Option<LinearArray>> {
        match (self.rows.get_mut(row)?, child) {
            (Row::Shape { array, .. } | Row::Group { array, .. }, None) => Some(array),
            (Row::Group { members, .. }, Some(i)) => Some(&mut members.get_mut(i)?.array),
            _ => None,
        }
    }

    /// Replace only the chosen modifier. Child modifiers stay editable.
    pub fn make_independent(&mut self, row: usize, child: Option<usize>) -> bool {
        if !matches!(self.array_mut(row, child), Some(Some(a)) if a.enabled) || !self.valid() {
            return false;
        }
        if let Some(i) = child {
            let Row::Group { group, members, .. } = &mut self.rows[row] else {
                return false;
            };
            let copies: Vec<_> = members[i].instances(group).collect();
            members.splice(i..=i, copies);
        } else {
            let copies: Vec<_> = self.rows[row].instances().map(Cow::into_owned).collect();
            self.rows.splice(row..=row, copies);
        }
        true
    }

    /// Materialize all copies for comparison, leaving the source editable.
    pub fn independent_copy(&self) -> Option<Self> {
        if !self.valid() {
            return None;
        }
        let mut output = self.clone();
        output.rows = self
            .rows
            .iter()
            .flat_map(Row::instances)
            .map(|instance| {
                let mut row = instance.into_owned();
                if let Row::Group { group, members, .. } = &mut row {
                    *members = members.iter().flat_map(|m| m.instances(group)).collect();
                }
                row
            })
            .collect();
        Some(output)
    }
}
