//! The editable OxyShape document and its interchange with OxyBrush.

mod files;
mod serde_fields;

use glam::Vec3;
use oxy_mesh::symmetry::Axis;
pub use oxy_mesh::{Aabb, sdf};
use sdf::{BlendProfile, Group, MAX_SHAPES, OperandMirrors, Operation, Primitive, Shape, Stack};
use serde::{Deserialize, Serialize};
use serde_fields::{GroupDef, PrimitiveDef};

pub use files::{BrushRecipe, bake_glb, open_brush_recipes, open_project, save_project};

pub const PROJECT_EXTENSION: &str = "oxyshape";
pub const BAKE_RESOLUTIONS: [u32; 6] = [32, 64, 128, 256, 384, 512];

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Member {
    #[serde(flatten, with = "PrimitiveDef")]
    pub primitive: Primitive,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<MirrorPlane>,
}

impl From<Primitive> for Member {
    fn from(primitive: Primitive) -> Self {
        Self {
            primitive,
            mirror: None,
        }
    }
}

/// Planes perpendicular to a world axis and passing through the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorPlane {
    X,
    Y,
    Z,
}

impl MirrorPlane {
    fn axis(self) -> Axis {
        match self {
            Self::X => Axis::X,
            Self::Y => Axis::Y,
            Self::Z => Axis::Z,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Row {
    Shape {
        #[serde(with = "PrimitiveDef")]
        primitive: Primitive,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mirror: Option<MirrorPlane>,
    },
    Group {
        #[serde(with = "GroupDef")]
        group: Group,
        members: Vec<Member>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mirror: Option<MirrorPlane>,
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
                    mirror: None,
                },
                Row::Shape {
                    primitive: Primitive::new(
                        cutter,
                        Vec3::new(0.24, 0.0, 0.06),
                        Operation::Subtract,
                    ),
                    mirror: None,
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
    pub mirrors: OperandMirrors,
}

impl Recipe {
    fn push(&mut self, primitive: Primitive, mirror: Option<MirrorPlane>) {
        if let Some(slot) = self.mirrors.shapes.get_mut(self.primitives.len()) {
            *slot = mirror.map(MirrorPlane::axis);
        }
        self.primitives.push(primitive);
    }

    pub fn bounds(&self) -> Aabb {
        if self.mirrors.is_empty() {
            return self.stack().bounds(Aabb::EMPTY);
        }
        self.stack()
            .prepare_with_mirrors(Vec3::ZERO, self.mirrors)
            .bounds(Aabb::EMPTY)
    }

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
                Row::Shape { primitive, mirror } => {
                    recipe.push(*primitive, *mirror);
                }
                Row::Group {
                    group,
                    members,
                    mirror,
                } => {
                    if let Some(slot) = recipe.mirrors.groups.get_mut(recipe.groups.len()) {
                        *slot = mirror.map(MirrorPlane::axis);
                    }
                    recipe.groups.push(Group {
                        start: recipe.primitives.len(),
                        count: members.len(),
                        ..*group
                    });
                    for member in members {
                        recipe.push(member.primitive, member.mirror);
                    }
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
            members.push(primitive.into());
            return Some((index, Some(members.len() - 1)));
        }

        self.rows.push(Row::Shape {
            primitive,
            mirror: None,
        });
        Some((self.rows.len() - 1, None))
    }

    /// The first shape supplies the operation of the group and seeds its field.
    pub fn group_with_next(&mut self, index: usize) -> bool {
        let [
            Row::Shape {
                primitive: first,
                mirror: first_mirror,
            },
            Row::Shape {
                primitive: second,
                mirror: second_mirror,
            },
            ..,
        ] = self.rows.get(index..).unwrap_or_default()
        else {
            return false;
        };
        let mut seed = *first;
        seed.operation = Operation::Add;
        seed.blend = 0.0;
        seed.blend_profile = BlendProfile::Smooth;
        let group = Group {
            operation: first.operation,
            blend: first.blend,
            blend_profile: first.blend_profile,
            ..Group::new(0, 0, first.center)
        };
        let members = vec![
            Member {
                primitive: seed,
                mirror: *first_mirror,
            },
            Member {
                primitive: *second,
                mirror: *second_mirror,
            },
        ];
        self.rows.splice(
            index..index + 2,
            [Row::Group {
                group,
                members,
                mirror: None,
            }],
        );
        true
    }
}
