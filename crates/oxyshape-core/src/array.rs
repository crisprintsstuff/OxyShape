//! The editor keeps one v17 modifier beside each source operand. The shared
//! stack evaluates those modifiers. Only explicit conversion to independent
//! rows materializes copies in the document.
use crate::{RowPath, sdf::GroupTransform};

use glam::{Quat, Vec3};

use crate::{ArraySpace, LinearArray, MAX_SHAPES, Project, Row};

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

impl Row {
    pub fn array(&self) -> Option<LinearArray> {
        match self {
            Self::Shape { array, .. } | Self::Group { array, .. } => *array,
        }
    }
    pub fn array_mut(&mut self) -> &mut Option<LinearArray> {
        match self {
            Self::Shape { array, .. } | Self::Group { array, .. } => array,
        }
    }
    pub(crate) fn slots(&self) -> usize {
        let cost = match self {
            Self::Shape { .. } => 1,
            Self::Group { members, .. } => members.iter().map(Self::slots).sum(),
        };
        cost * instance_count(self.array())
    }

    fn group_slots(&self) -> usize {
        match self {
            Self::Shape { .. } => 0,
            Self::Group { members, .. } => {
                instance_count(self.array())
                    * (1 + members.iter().map(Row::group_slots).sum::<usize>())
            }
        }
    }

    fn instances(&self, world: GroupTransform) -> impl Iterator<Item = Self> {
        let rotation = match self {
            Self::Shape { primitive, .. } => primitive.shape.rotation(),
            Self::Group { group, .. } => group.rotation(),
        };
        let offset = self
            .array()
            .map_or(Vec3::ZERO, |a| step(a, world.rotation * rotation));
        (0..instance_count(self.array())).map(move |i| {
            let mut copy = self.clone();
            *copy.array_mut() = None;
            if i > 0 {
                let center = match &mut copy {
                    Row::Shape { primitive, .. } => &mut primitive.center,
                    Row::Group { group, .. } => &mut group.center,
                };
                *center += world.inverse_delta(offset * i as f32);
            }
            copy
        })
    }
}

impl RowPath {
    pub fn array_capacity(self, project: &Project) -> usize {
        let Some(row) = self.get(project) else {
            return 0;
        };
        let used = instance_count(row.array());
        let outer = self
            .ancestors()
            .map(|id| instance_count(id.get(project).unwrap().array()))
            .product::<usize>();
        let capacity = |total: usize, cost: usize| {
            let per_copy = (cost * outer).checked_div(used).unwrap_or(0);
            MAX_SHAPES
                .saturating_sub(total)
                .checked_div(per_copy)
                .unwrap_or(MAX_SHAPES)
        };
        let shapes = capacity(project.shape_count(), row.slots());
        let groups = capacity(
            project.rows.iter().map(Row::group_slots).sum(),
            row.group_slots(),
        );
        (used + shapes.min(groups)).min(usize::from(crate::sdf::MAX_ARRAY_COUNT))
    }
    pub fn make_independent(self, p: &mut Project) -> bool {
        let Some(row) = self.get(p) else { return false };
        if !row.array().is_some_and(|a| a.enabled) || !p.valid() {
            return false;
        }
        let copies: Vec<_> = row.instances(self.transform(p)).collect();
        self.siblings_mut(p)
            .unwrap()
            .splice(self.index()..=self.index(), copies);
        true
    }
}

impl Project {
    pub fn has_arrays(&self) -> bool {
        fn any(row: &Row) -> bool {
            row.array().is_some() || row.members().iter().any(any)
        }
        self.rows.iter().any(any)
    }
    pub fn array_capacity(&self, row: usize, child: Option<usize>) -> usize {
        RowPath::new(row, child).array_capacity(self)
    }
    pub fn array_mut(
        &mut self,
        row: usize,
        child: Option<usize>,
    ) -> Option<&mut Option<LinearArray>> {
        Some(RowPath::new(row, child).get_mut(self)?.array_mut())
    }
    pub fn make_independent(&mut self, row: usize, child: Option<usize>) -> bool {
        RowPath::new(row, child).make_independent(self)
    }
    pub fn independent_copy(&self) -> Option<Self> {
        if !self.valid() {
            return None;
        }
        fn expand(rows: &[Row], world: GroupTransform) -> Vec<Row> {
            rows.iter()
                .flat_map(|r| r.instances(world))
                .map(|mut r| {
                    if let Row::Group { group, members, .. } = &mut r {
                        *members = expand(members, world.child(*group));
                    }
                    r
                })
                .collect()
        }
        let mut output = self.clone();
        output.rows = expand(&self.rows, GroupTransform::IDENTITY);
        Some(output)
    }
}
