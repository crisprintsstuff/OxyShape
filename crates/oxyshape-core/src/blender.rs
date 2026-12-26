//! Explicit local mesh exchange. The two apps own separate, replaceable slots.
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
    sync::Arc,
};

use glam::Vec3;

pub mod tandem;

use crate::{
    MeshBase, Project,
    files::{bake_mesh, validate},
    sdf::{MAX_POSITION, MAX_SOURCE_ELEMENTS, MeshSource},
};

pub const FROM_BLENDER: &str = "from-blender.oxybridge";
const FROM_OXYSHAPE: &str = "from-oxyshape.oxybridge";
const INPUT: &[u8; 8] = b"BL2OXY\x01\0";
const OUTPUT: &[u8; 8] = b"OXY2BL\x01\0";
const HEADER: usize = 20;
const LIMIT: usize = HEADER + MAX_SOURCE_ELEMENTS * 24;

pub fn send(project: &Project, folder: &Path) -> Result<usize, String> {
    let (bytes, count) = encode(project)?;
    write_slot(&folder.join(FROM_OXYSHAPE), &bytes)
        .map_err(|e| format!("Could not send to Blender: {e}"))?;
    Ok(count)
}

fn encode(project: &Project) -> Result<(Vec<u8>, usize), String> {
    validate(project)?;
    // Avoid recontouring an unedited Blender mesh on a simple return trip.
    if let Some(base) = &project.source
        && project.rows.is_empty()
        && project.brush_strokes.is_empty()
        && project.smooth_passes == 0
    {
        return encode_mesh(base.0.positions(), base.0.triangles(), &[]);
    }
    let mesh = bake_mesh(project)?;
    encode_mesh(&mesh.positions, &mesh.triangles, &mesh.color)
}

fn encode_mesh(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    colors: &[Vec3],
) -> Result<(Vec<u8>, usize), String> {
    let n = positions.len();
    let m = triangles.len();
    if !counts_valid(n, m) {
        return Err("Blender bridge supports 4–250,000 vertices and triangles each. Try a lower bake resolution.".into());
    }
    if positions
        .iter()
        .any(|p| !p.is_finite() || p.abs().max_element() > MAX_POSITION)
        || triangles.iter().flatten().any(|&i| i as usize >= n)
        || !(colors.is_empty() || colors.len() == n)
        || colors.iter().any(|c| !c.is_finite())
    {
        return Err("Invalid Blender bridge geometry or vertex colors.".into());
    }
    let mut bytes = Vec::with_capacity(HEADER + 12 * (n + m + colors.len()));
    bytes.extend(OUTPUT);
    for count in [n, m, colors.len()] {
        bytes.extend((count as u32).to_le_bytes());
    }
    for p in positions {
        bytes.extend(p.to_array().map(f32::to_le_bytes).as_flattened());
    }
    for face in triangles {
        bytes.extend(face.map(u32::to_le_bytes).as_flattened());
    }
    for c in colors {
        bytes.extend(c.to_array().map(f32::to_le_bytes).as_flattened());
    }
    Ok((bytes, m))
}

fn write_slot(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap();
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            let mut magic = [0; 8];
            if !meta.is_file()
                || File::open(path)?.read_exact(&mut magic).is_err()
                || !bytes.starts_with(&magic)
            {
                return Err(io::Error::other(
                    "Choose a dedicated folder. The output is not an OxyShape bridge file.",
                ));
            }
            file.persist(path)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            file.persist_noclobber(path)?;
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

pub fn receive(folder: &Path) -> Result<Project, String> {
    decode(&read_slot(&folder.join(FROM_BLENDER), LIMIT)?)
}

fn read_slot(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            "In Blender, send an active mesh to this folder first.".to_string()
        } else {
            e.to_string()
        }
    })?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err("Expected a regular Blender bridge file up to 6 MB plus header.".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn counts_valid(n: usize, m: usize) -> bool {
    (4..=MAX_SOURCE_ELEMENTS).contains(&n) && (4..=MAX_SOURCE_ELEMENTS).contains(&m)
}

fn decode(bytes: &[u8]) -> Result<Project, String> {
    if bytes.len() < HEADER || !bytes.starts_with(INPUT) {
        return Err("Not a supported Blender → OxyShape bridge file.".into());
    }
    let word = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let n = word(8) as usize;
    let m = word(12) as usize;
    if !counts_valid(n, m) || word(16) != 0 || bytes.len() != HEADER + 12 * (n + m) {
        return Err("Invalid Blender bridge counts or file size.".into());
    }
    let mut triples = (HEADER..bytes.len())
        .step_by(12)
        .map(|i| [word(i), word(i + 4), word(i + 8)]);
    let positions = triples
        .by_ref()
        .take(n)
        .map(|v| Vec3::from_array(v.map(f32::from_bits)))
        .collect();
    let source = MeshSource::new(positions, triples.collect())?;
    check_surface(&source)?;
    Ok(Project {
        rows: Vec::new(),
        source: Some(MeshBase(Arc::new(source))),
        ..Project::new_document()
    })
}

// Sampling needs a closed volume. Every directed edge must have exactly
// one partner in the opposite direction, including across triangulated faces.
fn check_surface(mesh: &MeshSource) -> Result<(), String> {
    let mut edges = HashMap::new();
    let error = "Send a closed mesh with consistent normals and no degenerate faces.";
    for &[a, b, c] in mesh.triangles() {
        let [p, q, r] = [a, b, c].map(|i| mesh.positions()[i as usize].as_dvec3());
        if (q - p).cross(r - p).length_squared() == 0.0 {
            return Err(error.into());
        }
        for (i, j) in [(a, b), (b, c), (c, a)] {
            let flags = edges.entry((i.min(j), i.max(j))).or_insert(0_u8);
            let bit = if i < j { 1 } else { 2 };
            if *flags & bit != 0 {
                return Err(error.into());
            }
            *flags |= bit;
        }
    }
    if edges.values().any(|&flags| flags != 3) {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tetrahedron() -> Vec<u8> {
        let mut bytes = INPUT.to_vec();
        for v in [4_u32, 4, 0] {
            bytes.extend(v.to_le_bytes());
        }
        for p in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
            for x in p.to_array() {
                bytes.extend(x.to_le_bytes());
            }
        }
        for i in [0_u32, 2, 1, 0, 1, 3, 1, 2, 3, 0, 3, 2] {
            bytes.extend(i.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn untouched_base_returns_exact_geometry_and_does_not_overwrite_foreign_files() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let incoming = folder.join(FROM_BLENDER);
        let outgoing = folder.join(FROM_OXYSHAPE);
        assert!(receive(folder).is_err());
        let input = tetrahedron();
        fs::write(&incoming, &input).unwrap();
        let project = receive(folder).unwrap();
        assert!(project.rows.is_empty() && !project.is_empty());
        assert_eq!(send(&project, folder).unwrap(), 4);
        assert_eq!(send(&project, folder).unwrap(), 4);
        let output = fs::read(&outgoing).unwrap();
        assert!(output.starts_with(OUTPUT));
        assert_eq!(output[8..], input[8..]);
        fs::write(&outgoing, b"unrelated file").unwrap();
        assert!(send(&project, folder).is_err());
        assert_eq!(fs::read(outgoing).unwrap(), b"unrelated file");
        assert_eq!(fs::read(incoming).unwrap(), input);
    }

    #[test]
    fn smoothing_a_bare_blender_source_uses_the_baked_result() {
        let mut project = decode(&tetrahedron()).unwrap();
        project.bake_resolution = 32;
        project.smooth_passes = 2;
        let mesh = bake_mesh(&project).unwrap();
        assert!(mesh.triangle_count() > 4);
        assert_eq!(
            encode(&project).unwrap(),
            encode_mesh(&mesh.positions, &mesh.triangles, &mesh.color).unwrap()
        );
    }

    #[test]
    fn rejects_bad_header_counts_lengths_coordinates_indices_and_open_surfaces() {
        let input = tetrahedron();
        for i in 0..input.len() {
            assert!(decode(&input[..i]).is_err());
        }
        let mut extra = input.clone();
        extra.push(0);
        assert!(decode(&extra).is_err());
        for (offset, value) in [
            (0, 0),
            (6, 2),
            (8, u32::MAX),
            (12, 250_001),
            (16, 1),
            (20, f32::NAN.to_bits()),
            (24, 20_000_f32.to_bits()),
            (68, 4),
            (68, 2),
            (68, 3),
        ] {
            let mut broken = input.clone();
            broken[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&broken).is_err(), "{offset} {value}");
        }
        assert!(counts_valid(250_000, 250_000));
        assert!(!counts_valid(250_001, 4));
        assert!(!counts_valid(4, 250_001));
    }

    #[test]
    fn starter_bake_fits_and_can_come_back_as_a_base() {
        let dir = tempfile::tempdir().unwrap();
        let project = Project {
            bake_resolution: 32,
            ..Project::default()
        };
        send(&project, dir.path()).unwrap();
        let mut bytes = fs::read(dir.path().join(FROM_OXYSHAPE)).unwrap();
        // Blender returns geometry only, stripping any baked point colors.
        bytes[..8].copy_from_slice(INPUT);
        let colors = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        bytes[16..20].fill(0);
        bytes.truncate(bytes.len() - 12 * colors as usize);
        let returned = decode(&bytes).unwrap();
        assert!(returned.source.is_some() && returned.rows.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn neither_slot_follows_a_symbolic_link() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("other");
        fs::write(&file, tetrahedron()).unwrap();
        for name in [FROM_BLENDER, FROM_OXYSHAPE] {
            symlink(&file, dir.path().join(name)).unwrap();
        }
        assert!(receive(dir.path()).is_err());
        assert!(write_slot(&dir.path().join(FROM_OXYSHAPE), &tetrahedron()).is_err());
        assert_eq!(fs::read(file).unwrap(), tetrahedron());
    }
}
