//! Linear instances share an editable source. Only the evaluation stack and
//! explicit conversion commands receive separate operands.
use std::borrow::Cow;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Group, MAX_SHAPES, Member, Operation, Project, Row, sdf::MAX_POSITION};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArraySpace {
    World,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinearArray {
    pub enabled: bool,
    pub count: u8,
    pub spacing: Vec3,
    pub space: ArraySpace,
}

impl LinearArray {
    fn valid(self, operation: Operation) -> bool {
        !matches!(operation, Operation::Shell { .. })
            && (1..=MAX_SHAPES).contains(&usize::from(self.count))
            && self.spacing.is_finite()
            && self.spacing.abs().max_element() <= MAX_POSITION
    }

    fn step(self, rotation: Quat) -> Vec3 {
        match self.space {
            ArraySpace::World => self.spacing,
            ArraySpace::Local => rotation * self.spacing,
        }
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
        let step = self.array.map_or(Vec3::ZERO, |a| {
            let rotation = parent.rotation();
            rotation.conjugate() * a.step(rotation * self.primitive.shape.rotation()) / parent.scale
        });
        (0..instance_count(self.array)).map(move |i| {
            let mut copy = *self;
            copy.array = None;
            if i != 0 {
                copy.primitive.center += step * i as f32;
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
                        primitive.center += a.step(primitive.shape.rotation()) * i as f32;
                    }
                }
                Self::Group { group, array, .. } => {
                    *array = None;
                    if i != 0 {
                        group.center += a.step(group.rotation()) * i as f32;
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

    pub(crate) fn arrays_valid(&self) -> bool {
        match self {
            Self::Shape {
                primitive, array, ..
            } => array.is_none_or(|a| a.valid(primitive.operation)),
            Self::Group {
                group,
                members,
                array,
                ..
            } => {
                array.is_none_or(|a| a.valid(group.operation))
                    && members
                        .iter()
                        .all(|m| m.array.is_none_or(|a| a.valid(m.primitive.operation)))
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
        used + MAX_SHAPES
            .saturating_sub(self.shape_count())
            .checked_div(cost)
            .unwrap_or(0)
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

    /// For an explicitly requested export of editable copies. The native
    /// project, including disabled modifier settings, remains untouched.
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
