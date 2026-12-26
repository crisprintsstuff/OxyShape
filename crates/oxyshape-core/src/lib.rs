//! The editable OxyShape document and its interchange with OxyBrush.

mod array;
pub mod blender;
mod files;
mod names;
mod reference;
mod serde_fields;
mod source;
mod strokes;
mod tree;
pub use tree::{RowPath, rotation_degrees_mut};

pub use array::instance_count;
pub use names::MAX_NAME_CHARS;
pub use oxy_mesh::sdf::{ArraySpace, LinearArray};
pub use oxy_vdb::model::PreviewPages;
pub use reference::{Reference, ReferenceImage, StandardView};
pub use source::MeshBase;
use std::collections::BTreeMap;
pub use strokes::VolumeStrokes;

use glam::{EulerRot, Vec3};
pub use oxy_mesh::symmetry::Axis;
pub use oxy_mesh::topo::{ImportTopologyReport as MeshHealth, inspect_import as inspect_mesh};
pub use oxy_mesh::{Aabb, Mesh, sdf};
use sdf::{
    BlendProfile, ColorBlendMode, Group, MAX_SHAPES, OperandMirrors, OperandStyle, OperandStyles,
    OperandSymmetry, Operation, Primitive, Shape, Stack,
};
use serde::{Deserialize, Serialize};
use serde_fields::{GroupDef, PrimitiveDef, StyleDef, style_is_default};

pub use files::{
    BrushLink, BrushRecipe, SampledPreviewCache, bake_brush_link, bake_glb, bake_mesh,
    check_brush_export, export_brush_project, open_brush_recipes, open_project, sampled_preview,
    save_project,
};

pub const PROJECT_EXTENSION: &str = "oxyshape";
pub const BAKE_RESOLUTIONS: [u32; 6] = [32, 64, 128, 256, 384, 512];

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct FlatMember {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten, with = "PrimitiveDef")]
    pub primitive: Primitive,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "serde_fields::optional_array"
    )]
    pub array: Option<LinearArray>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<MirrorPlane>,
    #[serde(default, skip_serializing_if = "style_is_default", with = "StyleDef")]
    pub style: OperandStyle,
}

impl From<Primitive> for Row {
    fn from(primitive: Primitive) -> Self {
        Self::shape(primitive, OperandStyle::default())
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
    pub fn axis(self) -> Axis {
        match self {
            Self::X => Axis::X,
            Self::Y => Axis::Y,
            Self::Z => Axis::Z,
        }
    }
}

/// Old projects keep the hard mirror beside the operand. Expose both
/// encodings as one setting to the inspector and viewport.
pub fn operand_symmetry(symmetry: OperandSymmetry, mirror: Option<MirrorPlane>) -> OperandSymmetry {
    with_legacy_mirror(symmetry, mirror.map(MirrorPlane::axis))
}

fn with_legacy_mirror(symmetry: OperandSymmetry, mirror: Option<Axis>) -> OperandSymmetry {
    match (symmetry, mirror) {
        (OperandSymmetry::None, Some(axis)) => OperandSymmetry::Mirror {
            axis,
            width: 0.0,
            profile: BlendProfile::Smooth,
        },
        _ => symmetry,
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Row {
    Shape {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(with = "PrimitiveDef")]
        primitive: Primitive,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "serde_fields::optional_array"
        )]
        array: Option<LinearArray>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mirror: Option<MirrorPlane>,
        #[serde(default, skip_serializing_if = "style_is_default", with = "StyleDef")]
        style: OperandStyle,
    },
    Group {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(with = "GroupDef")]
        group: Group,
        #[serde(with = "tree::children")]
        members: Vec<Row>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "serde_fields::optional_array"
        )]
        array: Option<LinearArray>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mirror: Option<MirrorPlane>,
        #[serde(default, skip_serializing_if = "style_is_default", with = "StyleDef")]
        style: OperandStyle,
    },
}

impl Row {
    fn shape(mut primitive: Primitive, style: OperandStyle) -> Self {
        Self::Shape {
            name: None,
            array: primitive.array.take(),
            primitive,
            mirror: None,
            style,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Project {
    #[serde(
        default,
        deserialize_with = "reference::read_views",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub references: BTreeMap<StandardView, Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<MeshBase>,
    #[serde(default, skip_serializing_if = "VolumeStrokes::is_empty")]
    pub brush_strokes: VolumeStrokes,
    pub rows: Vec<Row>,
    pub bake_resolution: u32,
    #[serde(default)]
    pub adaptive_detail: bool,
    #[serde(default, skip_serializing_if = "no_smoothing")]
    pub smooth_passes: u8,
    #[serde(
        default,
        with = "serde_fields::ColorBlendModeDef",
        skip_serializing_if = "serde_fields::legacy_colors"
    )]
    pub color_blend_mode: ColorBlendMode,
}

fn no_smoothing(passes: &u8) -> bool {
    *passes == 0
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
            references: BTreeMap::new(),
            source: None,
            brush_strokes: VolumeStrokes::default(),
            rows: vec![
                Row::Shape {
                    name: None,
                    primitive: Primitive::new(base, Vec3::ZERO, Operation::Add),
                    array: None,
                    mirror: None,
                    style: OperandStyle::default(),
                },
                Row::Shape {
                    name: None,
                    primitive: Primitive::new(
                        cutter,
                        Vec3::new(0.24, 0.0, 0.06),
                        Operation::Subtract,
                    ),
                    array: None,
                    mirror: None,
                    style: OperandStyle::default(),
                },
            ],
            bake_resolution: 128,
            adaptive_detail: false,
            smooth_passes: 0,
            color_blend_mode: ColorBlendMode::Legacy,
        }
    }
}

#[derive(Clone, Default)]
pub struct Recipe {
    pub brush_strokes: VolumeStrokes,
    pub source: Option<MeshBase>,
    pub primitives: Vec<Primitive>,
    pub groups: Vec<Group>,
    pub mirrors: OperandMirrors,
    pub styles: OperandStyles,
    pub color_blend_mode: ColorBlendMode,
}

impl Recipe {
    pub fn appearance(&self) -> sdf::Appearance<'_> {
        self.styles.appearance(self.color_blend_mode)
    }

    fn compile(&mut self, rows: &[Row], parent: Option<usize>) {
        for row in rows {
            match row {
                Row::Shape {
                    primitive,
                    mirror,
                    style,
                    array,
                    ..
                } => self.push(*primitive, *array, *mirror, *style),
                Row::Group {
                    group,
                    members,
                    mirror,
                    style,
                    array,
                    ..
                } => {
                    let index = self.groups.len();
                    if index < MAX_SHAPES {
                        self.mirrors.groups[index] = mirror.map(MirrorPlane::axis);
                        self.styles.groups[index] = *style;
                    }
                    let start = self.primitives.len();
                    self.groups.push(Group {
                        parent,
                        start,
                        array: *array,
                        ..*group
                    });
                    self.compile(members, Some(index));
                    self.groups[index].count = self.primitives.len() - start;
                }
            }
        }
    }

    fn push(
        &mut self,
        mut primitive: Primitive,
        array: Option<LinearArray>,
        mirror: Option<MirrorPlane>,
        style: OperandStyle,
    ) {
        primitive.array = array;
        if let Some(slot) = self.mirrors.shapes.get_mut(self.primitives.len()) {
            *slot = mirror.map(MirrorPlane::axis);
        }
        if let Some(slot) = self.styles.shapes.get_mut(self.primitives.len()) {
            *slot = style;
        }
        self.primitives.push(primitive);
    }

    pub fn bounds(&self) -> Aabb {
        let base = self
            .source
            .as_ref()
            .map_or(Aabb::EMPTY, |mesh| mesh.0.bounds());
        let bounds = if self.mirrors.is_empty() && self.styles.is_empty() {
            self.stack().bounds(base)
        } else {
            self.stack()
                .prepare_with_styles(Vec3::ZERO, self.mirrors, &self.styles)
                .bounds(base)
        };
        // Cuts and masks cannot extend the object. A grab can pull it outward.
        self.brush_strokes
            .as_slice()
            .iter()
            .filter(|stroke| {
                stroke.operation.is_additive() || stroke.operation == sdf::BrushOperation::Grab
            })
            .fold(bounds, |bounds, stroke| bounds.union(&stroke.bounds()))
    }

    pub fn stack(&self) -> Stack<'_> {
        Stack {
            primitives: &self.primitives,
            groups: &self.groups,
        }
    }
}

impl Project {
    /// Match new OxyBrush drafts. Missing fields and compatibility callers
    /// using Project::default() keep their original Boolean color weights.
    pub fn new_document() -> Self {
        Self {
            color_blend_mode: ColorBlendMode::Continuous,
            ..Self::default()
        }
    }

    pub fn bake_options(&self) -> sdf::BakeOptions {
        sdf::BakeOptions {
            smooth_passes: self.smooth_passes,
        }
    }

    pub fn sample_resolution(&self) -> u32 {
        self.bake_resolution.min(sdf::MAX_RESOLUTION)
    }

    pub fn requires_sampling(&self) -> bool {
        self.source.is_some() || !self.brush_strokes.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        !self.requires_sampling() && self.rows.is_empty()
    }

    pub fn shape_count(&self) -> usize {
        self.rows.iter().map(Row::slots).sum()
    }

    pub fn recipe(&self) -> Recipe {
        let mut recipe = Recipe {
            source: self.source.clone(),
            color_blend_mode: self.color_blend_mode,
            brush_strokes: self.brush_strokes.clone(),
            ..Recipe::default()
        };
        recipe.compile(&self.rows, None);
        recipe
    }

    pub(crate) fn reference_bytes(&self) -> usize {
        self.references.values().map(|r| r.image.bytes()).sum()
    }

    pub fn valid(&self) -> bool {
        if !self.bake_options().valid()
            || self.reference_bytes() > reference::PNG_BUDGET
            || !self.references.values().all(Reference::valid)
            || self.rows.len() > MAX_SHAPES
            || !self.rows.iter().all(Row::valid_names)
            || !self.rows.iter().all(|row| row.valid_tree(0))
            || self.shape_count() > MAX_SHAPES
        {
            return false;
        }
        let recipe = self.recipe();
        (BAKE_RESOLUTIONS[0]..=oxy_vdb::model::MAX_BAKE_RESOLUTION).contains(&self.bake_resolution)
            && if recipe.mirrors.is_empty() {
                recipe.stack().expanded_len().is_ok()
            } else {
                recipe.stack().valid_with_mirrors(&recipe.mirrors)
            }
            && recipe
                .primitives
                .iter()
                .zip(recipe.mirrors.shapes)
                .all(|(p, m)| m.is_none() || p.symmetry == OperandSymmetry::None)
            && recipe
                .groups
                .iter()
                .zip(recipe.mirrors.groups)
                .all(|(g, m)| m.is_none() || g.symmetry == OperandSymmetry::None)
    }

    // A builder can supply an array. Validate generated positions, parent
    // repetition and symmetry together before committing the insertion.
    fn insert_shape(
        &mut self,
        primitive: Primitive,
        row: usize,
        child: Option<usize>,
    ) -> Option<(usize, Option<usize>)> {
        RowPath::new(row, child).insert(self, primitive.into())?;
        Some((row, child))
    }

    pub fn add(
        &mut self,
        primitive: Primitive,
        group_row: Option<usize>,
    ) -> Option<(usize, Option<usize>)> {
        if let Some(index) = group_row
            && let Some(Row::Group { members, .. }) = self.rows.get(index)
        {
            return self.insert_shape(primitive, index, Some(members.len()));
        }
        self.insert_shape(primitive, self.rows.len(), None)
    }

    /// Copy one complete operand. The returned stack address is the new
    /// editor ID. Group ranges are derived from the rows when building a recipe.
    pub fn duplicate(
        &mut self,
        row: usize,
        child: Option<usize>,
    ) -> Option<(usize, Option<usize>)> {
        let next = RowPath::new(row, child).duplicate(self)?;
        Some((next.top(), child.map(|_| next.index())))
    }

    /// Insert a wall after a stack row, or after a member within its group.
    pub fn insert_shell_after(
        &mut self,
        row: usize,
        child: Option<usize>,
        thickness: f32,
    ) -> Option<(usize, Option<usize>)> {
        // Shell occupies a primitive slot. The engine ignores its carrier geometry.
        let shell = Primitive::new(
            Shape::Sphere { radius: 0.5 },
            Vec3::ZERO,
            Operation::Shell { thickness },
        );
        self.insert_after(shell, row, child)
    }

    /// Insert in the same stack as the selected row, including within a group.
    pub fn insert_after(
        &mut self,
        primitive: Primitive,
        row: usize,
        child: Option<usize>,
    ) -> Option<(usize, Option<usize>)> {
        let target = self.rows.get(row)?;
        if let Some(index) = child {
            let Row::Group { members, .. } = target else {
                return None;
            };
            members.get(index)?;
            return self.insert_shape(primitive, row, Some(index + 1));
        }
        self.insert_shape(primitive, row + 1, None)
    }

    /// Promote a member immediately after its group. A standalone primitive must
    /// be able to represent the transformed geometry without clamping it.
    pub fn move_out(&mut self, row: usize, child: usize) -> Option<usize> {
        Some(RowPath::new(row, Some(child)).promote(self)?.top())
    }

    pub fn group_with_next(&mut self, index: usize) -> bool {
        RowPath::root(index).group(self)
    }
}
