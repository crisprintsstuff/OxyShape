use glam::Vec3;
use oxy_mesh::sdf::{BlendProfile, EdgeProfile, Group, Operation, Primitive, Shape};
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
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Primitive")]
pub(super) struct PrimitiveDef {
    #[serde(with = "ShapeDef")]
    shape: Shape,
    center: Vec3,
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
