//! Saved OxyBrush edits replay in world space after the entire shape stack.
use std::sync::Arc;

use glam::Vec3;
use oxy_mesh::sdf::{
    BrushOperation, BrushStroke, ChiselProfile, MAX_BRUSH_POINTS, MAX_BRUSH_STROKES,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Immutable so undo snapshots and the preview worker share the paths.
#[derive(Clone, Debug, Default)]
pub struct VolumeStrokes(Arc<[BrushStroke]>);

impl VolumeStrokes {
    pub fn new(strokes: Vec<BrushStroke>) -> Result<Self, &'static str> {
        if strokes.len() > MAX_BRUSH_STROKES
            || strokes.iter().any(|stroke| !stroke.valid())
            || strokes
                .iter()
                .map(|stroke| stroke.points.len())
                .sum::<usize>()
                > MAX_BRUSH_POINTS
        {
            return Err("Invalid volume stroke or stroke history exceeds the OxyBrush limits.");
        }
        Ok(Self(strokes.into()))
    }

    pub fn as_slice(&self) -> &[BrushStroke] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl PartialEq for VolumeStrokes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ChiselProfile", rename_all = "snake_case")]
enum ProfileDef {
    Flat,
    VGroove,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "BrushOperation", rename_all = "snake_case")]
enum OperationDef {
    Add,
    Subtract,
    Smooth,
    DepthCarve,
    PaintMask,
    EraseMask,
    ClearMask,
    Chisel(#[serde(with = "ProfileDef")] ChiselProfile),
    HeightAdd,
    Grab,
    AddClay,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "BrushStroke", deny_unknown_fields)]
struct StrokeDef {
    #[serde(with = "OperationDef")]
    operation: BrushOperation,
    radius: f32,
    amount: f32,
    points: Vec<Vec3>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    normals: Vec<Vec3>,
}

impl Serialize for VolumeStrokes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Entry<'a>(#[serde(with = "StrokeDef")] &'a BrushStroke);
        serializer.collect_seq(self.0.iter().map(Entry))
    }
}

impl<'de> Deserialize<'de> for VolumeStrokes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Entry(#[serde(with = "StrokeDef")] BrushStroke);
        let entries = Vec::<Entry>::deserialize(deserializer)?;
        Self::new(entries.into_iter().map(|entry| entry.0).collect())
            .map_err(serde::de::Error::custom)
    }
}
