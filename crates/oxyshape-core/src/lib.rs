//! The editable OxyShape document and its interchange with OxyBrush.

mod files;
mod serde_fields;

use glam::Vec3;
pub use oxy_mesh::{Aabb, sdf};
use sdf::{Group, MAX_SHAPES, Operation, Primitive, Shape, Stack};
use serde::{Deserialize, Serialize};
use serde_fields::{GroupDef, PrimitiveDef};

pub use files::{BrushRecipe, bake_glb, open_brush_recipes, open_project, save_project};

pub const PROJECT_EXTENSION: &str = "oxyshape";
pub const BAKE_RESOLUTIONS: [u32; 6] = [32, 64, 128, 256, 384, 512];

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Member(#[serde(with = "PrimitiveDef")] pub Primitive);

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Row {
    Shape {
        #[serde(with = "PrimitiveDef")]
        primitive: Primitive,
    },
    Group {
        #[serde(with = "GroupDef")]
        group: Group,
        members: Vec<Member>,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Project {
    pub rows: Vec<Row>,
    pub bake_resolution: u32,
    #[serde(default)]
    pub adaptive_detail: bool,
}

impl Default for Project {
    fn default() -> Self {
        let base = Shape::RoundedBox {
            size: Vec3::new(1.9, 1.35, 1.65),
            rounding: 0.24,
            degrees: Vec3::ZERO,
        };
        let cutter = Shape::Cylinder {
            radius: 0.36,
            height: 2.0,
            degrees: Vec3::ZERO,
        };
        Self {
            rows: vec![
                Row::Shape {
                    primitive: Primitive::new(base, Vec3::ZERO, Operation::Add),
                },
                Row::Shape {
                    primitive: Primitive::new(
                        cutter,
                        Vec3::new(0.24, 0.0, 0.06),
                        Operation::Subtract,
                    ),
                },
            ],
            bake_resolution: 128,
            adaptive_detail: false,
        }
    }
}

#[derive(Clone, Default)]
pub struct Recipe {
    pub primitives: Vec<Primitive>,
    pub groups: Vec<Group>,
}

impl Recipe {
    pub fn stack(&self) -> Stack<'_> {
        Stack {
            primitives: &self.primitives,
            groups: &self.groups,
        }
    }
}

impl Project {
    pub fn shape_count(&self) -> usize {
        self.rows
            .iter()
            .map(|row| match row {
                Row::Shape { .. } => 1,
                Row::Group { members, .. } => members.len(),
            })
            .sum()
    }

    pub fn recipe(&self) -> Recipe {
        let mut recipe = Recipe::default();
        for row in &self.rows {
            match row {
                Row::Shape { primitive } => recipe.primitives.push(*primitive),
                Row::Group { group, members } => {
                    recipe.groups.push(Group {
                        start: recipe.primitives.len(),
                        count: members.len(),
                        ..*group
                    });
                    recipe
                        .primitives
                        .extend(members.iter().map(|member| member.0));
                }
            }
        }
        recipe
    }

    pub fn valid(&self) -> bool {
        self.rows.len() <= MAX_SHAPES
            && self.shape_count() <= MAX_SHAPES
            && (BAKE_RESOLUTIONS[0]..=oxy_vdb::model::MAX_BAKE_RESOLUTION)
                .contains(&self.bake_resolution)
            && self.recipe().stack().valid()
    }

    pub fn add(
        &mut self,
        primitive: Primitive,
        group_row: Option<usize>,
    ) -> Option<(usize, Option<usize>)> {
        if self.shape_count() >= MAX_SHAPES || !primitive.valid() {
            return None;
        }
        if let Some(index) = group_row
            && let Some(Row::Group { members, .. }) = self.rows.get_mut(index)
        {
            members.push(Member(primitive));
            return Some((index, Some(members.len() - 1)));
        }

        self.rows.push(Row::Shape { primitive });
        Some((self.rows.len() - 1, None))
    }

    /// The first shape supplies the operation of the group and seeds its field.
    pub fn group_with_next(&mut self, index: usize) -> bool {
        let [
            Row::Shape { primitive: first },
            Row::Shape { primitive: second },
            ..,
        ] = self.rows.get(index..).unwrap_or_default()
        else {
            return false;
        };
        let mut seed = *first;
        seed.operation = Operation::Add;
        seed.blend = 0.0;
        let group = Group {
            operation: first.operation,
            blend: first.blend,
            ..Group::new(0, 0, first.center)
        };
        let members = vec![Member(seed), Member(*second)];
        self.rows
            .splice(index..index + 2, [Row::Group { group, members }]);
        true
    }
}
