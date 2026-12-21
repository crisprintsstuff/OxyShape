//! Immutable geometry beneath the editable rows. History and workers share it.
use std::sync::Arc;

use glam::Vec3;
use oxy_mesh::sdf::MeshSource;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Debug)]
pub struct MeshBase(pub Arc<MeshSource>);

impl PartialEq for MeshBase {
    fn eq(&self, other: &Self) -> bool {
        // Most comparisons are per-frame dirty checks or undo snapshots.
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Serialize for MeshBase {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Geometry<'a> {
            positions: &'a [Vec3],
            triangles: &'a [[u32; 3]],
        }
        Geometry {
            positions: self.0.positions(),
            triangles: self.0.triangles(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for MeshBase {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Geometry {
            positions: Vec<Vec3>,
            triangles: Vec<[u32; 3]>,
        }
        let data = Geometry::deserialize(deserializer)?;
        MeshSource::new(data.positions, data.triangles)
            .map(|source| Self(Arc::new(source)))
            .map_err(serde::de::Error::custom)
    }
}
