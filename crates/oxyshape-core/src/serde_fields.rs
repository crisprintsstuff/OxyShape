use glam::Vec3;
use oxy_mesh::sdf::{
    BlendProfile, EdgeProfile, Group, OperandStyle, Operation, Primitive, Shape, SplinePoints,
};
use serde::{Deserialize, Serialize};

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
        value.as_slice().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<SplinePoints, D::Error> {
        let controls = Vec::<Vec3>::deserialize(deserializer)?;
        SplinePoints::new(&controls).ok_or_else(|| {
            D::Error::custom("A spline needs two to eight valid local control points.")
        })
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
    enabled: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Group")]
pub(super) struct GroupDef {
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
    enabled: bool,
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
