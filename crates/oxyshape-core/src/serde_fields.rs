use glam::Vec3;
use oxy_mesh::sdf::{
    BlendProfile, ColorBlendMode, EdgeProfile, Group, OperandStyle, OperandSymmetry, Operation,
    Primitive, ReliefEdge, Shape, SplinePoints,
};
use oxy_mesh::symmetry::Axis;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(remote = "ColorBlendMode", rename_all = "snake_case")]
pub(crate) enum ColorBlendModeDef {
    Legacy,
    Continuous,
}

pub(crate) fn legacy_colors(mode: &ColorBlendMode) -> bool {
    *mode == ColorBlendMode::Legacy
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Shape", rename_all = "snake_case", tag = "kind")]
enum ShapeDef {
    Sphere {
        radius: f32,
    },
    Box {
        size: Vec3,
        degrees: Vec3,
    },
    Cylinder {
        radius: f32,
        height: f32,
        degrees: Vec3,
    },
    ProfiledCylinder {
        radius: f32,
        height: f32,
        #[serde(with = "EdgeProfileDef")]
        profile: EdgeProfile,
        width: f32,
        degrees: Vec3,
    },
    TaperedCylinder {
        bottom_radius: f32,
        top_radius: f32,
        height: f32,
        degrees: Vec3,
    },
    Capsule {
        radius: f32,
        length: f32,
        degrees: Vec3,
    },
    RoundedBox {
        size: Vec3,
        rounding: f32,
        degrees: Vec3,
    },
    ChamferedBox {
        size: Vec3,
        width: f32,
        degrees: Vec3,
    },
    Spline {
        #[serde(with = "spline_points")]
        controls: SplinePoints,
        radius: f32,
        degrees: Vec3,
    },
}

mod spline_points {
    use glam::Vec3;
    use oxy_mesh::sdf::SplinePoints;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        value: &SplinePoints,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        if let Some(radii) = value.radii() {
            use serde::ser::SerializeStruct;
            let mut profile = serializer.serialize_struct("SplineProfile", 2)?;
            profile.serialize_field("points", value.as_slice())?;
            profile.serialize_field("radii", radii)?;
            profile.end()
        } else {
            value.as_slice().serialize(serializer)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<SplinePoints, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Controls {
            Uniform(Vec<Vec3>),
            Profile { points: Vec<Vec3>, radii: Vec<f32> },
        }
        let (points, radii) = match Controls::deserialize(deserializer)? {
            Controls::Uniform(points) => (points, None),
            Controls::Profile { points, radii } => (points, Some(radii)),
        };
        let controls = SplinePoints::new(&points).ok_or_else(|| {
            D::Error::custom("A spline needs two to eight valid local control points.")
        })?;
        match radii {
            Some(radii) => controls.with_radii(&radii).ok_or_else(|| {
                D::Error::custom("A spline needs one valid radius per control point.")
            }),
            None => Ok(controls),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "EdgeProfile", rename_all = "snake_case")]
enum EdgeProfileDef {
    Fillet,
    Chamfer,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "BlendProfile", rename_all = "snake_case")]
enum BlendProfileDef {
    Smooth,
    Chamfer,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Axis", rename_all = "snake_case")]
enum AxisDef {
    X,
    Y,
    Z,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "OperandSymmetry", rename_all = "snake_case", tag = "kind")]
enum SymmetryDef {
    None,
    Mirror {
        #[serde(with = "AxisDef")]
        axis: Axis,
        width: f32,
        #[serde(with = "BlendProfileDef")]
        profile: BlendProfile,
    },
    Radial {
        #[serde(with = "AxisDef")]
        axis: Axis,
        repetitions: u8,
    },
}

fn no_symmetry(value: &OperandSymmetry) -> bool {
    *value == OperandSymmetry::None
}

fn is_smooth(profile: &BlendProfile) -> bool {
    *profile == BlendProfile::Smooth
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Operation", rename_all = "snake_case")]
enum OperationDef {
    Add,
    Subtract,
    Intersect,
    Emboss { height: f32 },
    Engrave { depth: f32 },
    Push { clearance: f32 },
    RetainedPush { gap: f32 },
    Shell { thickness: f32 },
}

fn identity_scale() -> Vec3 {
    Vec3::ONE
}

fn is_identity_scale(scale: &Vec3) -> bool {
    *scale == Vec3::ONE
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Primitive")]
pub(super) struct PrimitiveDef {
    #[serde(with = "ShapeDef")]
    shape: Shape,
    center: Vec3,
    #[serde(default = "identity_scale", skip_serializing_if = "is_identity_scale")]
    local_scale: Vec3,
    #[serde(with = "OperationDef")]
    operation: Operation,
    blend: f32,
    #[serde(default, skip_serializing_if = "is_smooth", with = "BlendProfileDef")]
    blend_profile: BlendProfile,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_edge"
    )]
    relief_edge: Option<ReliefEdge>,
    #[serde(default, skip_serializing_if = "no_symmetry", with = "SymmetryDef")]
    symmetry: OperandSymmetry,
    enabled: bool,
    // The v17 modifier is a sibling of this operand.
    #[serde(skip)]
    array: Option<oxy_mesh::sdf::LinearArray>,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Group")]
pub(super) struct GroupDef {
    #[serde(skip)]
    parent: Option<usize>,
    // These indices are computed from the project rows when compiling a stack.
    #[serde(skip)]
    start: usize,
    #[serde(skip)]
    count: usize,
    pivot: Vec3,
    center: Vec3,
    degrees: Vec3,
    scale: f32,
    #[serde(with = "OperationDef")]
    operation: Operation,
    blend: f32,
    #[serde(default, skip_serializing_if = "is_smooth", with = "BlendProfileDef")]
    blend_profile: BlendProfile,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_edge"
    )]
    relief_edge: Option<ReliefEdge>,
    #[serde(default, skip_serializing_if = "no_symmetry", with = "SymmetryDef")]
    symmetry: OperandSymmetry,
    enabled: bool,
    // The v17 modifier is a sibling of this operand.
    #[serde(skip)]
    array: Option<oxy_mesh::sdf::LinearArray>,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "OperandStyle")]
pub(super) struct StyleDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    paint_only: bool,
}

pub(super) fn style_is_default(value: &OperandStyle) -> bool {
    *value == OperandStyle::default()
}

// Keep the original v17 JSON representation of the shared array types.
pub(super) mod optional_array {
    use crate::{ArraySpace, LinearArray};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(remote = "ArraySpace", rename_all = "snake_case")]
    enum Space {
        World,
        Local,
    }

    #[derive(Serialize, Deserialize)]
    #[serde(remote = "LinearArray", deny_unknown_fields)]
    struct Array {
        enabled: bool,
        count: u8,
        spacing: glam::Vec3,
        #[serde(with = "Space")]
        space: ArraySpace,
    }

    #[derive(Serialize, Deserialize)]
    struct Modifier(#[serde(with = "Array")] LinearArray);

    pub fn serialize<S: Serializer>(
        value: &Option<LinearArray>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.map(Modifier).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<LinearArray>, D::Error> {
        Ok(Option::<Modifier>::deserialize(deserializer)?.map(|m| m.0))
    }
}

mod optional_edge {
    use super::{BlendProfile, BlendProfileDef, ReliefEdge};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(remote = "ReliefEdge", deny_unknown_fields)]
    struct Edge {
        width: f32,
        #[serde(with = "BlendProfileDef")]
        profile: BlendProfile,
    }

    #[derive(Serialize, Deserialize)]
    struct Setting(#[serde(with = "Edge")] ReliefEdge);

    pub fn serialize<S: Serializer>(
        value: &Option<ReliefEdge>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.map(Setting).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<ReliefEdge>, D::Error> {
        Ok(Option::<Setting>::deserialize(deserializer)?.map(|s| s.0))
    }
}
