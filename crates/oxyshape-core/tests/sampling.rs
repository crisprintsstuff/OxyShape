use glam::Vec3;
use oxyshape_core::{
    ArraySpace, LinearArray, MeshBase, Project, Row, SampledPreviewCache, VolumeStrokes,
    sampled_preview,
    sdf::{BrushOperation, BrushStroke, MeshSource, Shape},
};
use std::time::Instant;

fn fixtures() -> [(&'static str, Project); 3] {
    let strokes = Project {
        brush_strokes: VolumeStrokes::new(vec![
            BrushStroke::new(
                BrushOperation::Subtract,
                0.19,
                0.05,
                (-4..=4)
                    .map(|i| Vec3::new(-0.4, 0., i as f32 * 0.28))
                    .collect(),
            ),
            BrushStroke::new(
                BrushOperation::Add,
                0.26,
                0.15,
                vec![Vec3::new(0., 0.68, 0.)],
            ),
        ])
        .unwrap(),
        ..Project::default()
    };
    let cube = oxy_mesh::primitives::cube(8, 2.);
    let mut converted = Project {
        source: Some(MeshBase(
            MeshSource::new(cube.positions.clone(), cube.triangles.clone())
                .unwrap()
                .into(),
        )),
        ..Project::default()
    };
    converted.rows.remove(0);
    let Row::Shape { primitive, .. } = &mut converted.rows[0] else {
        unreachable!()
    };
    primitive.center = Vec3::new(-0.6, 0., 0.);
    primitive.shape = Shape::Cylinder {
        radius: 0.12,
        height: 3.,
        degrees: Vec3::X * 90.,
    };
    let mut array = converted.clone();
    *array.array_mut(0, None).unwrap() = Some(LinearArray {
        enabled: true,
        count: 5,
        spacing: Vec3::X * 0.3,
        space: ArraySpace::World,
    });
    [
        ("converted", converted),
        ("strokes", strokes),
        ("array", array),
    ]
}

fn edit(project: &mut Project, i: u8, color: bool) {
    let Row::Shape {
        primitive, style, ..
    } = project.rows.last_mut().unwrap()
    else {
        unreachable!()
    };
    if color {
        style.color = Some([32 + i * 10, 134, 221]);
    } else if project.source.is_none() {
        // The stroke fixture's cutter runs along Y. Move across the hole.
        primitive.center.x = 0.24 + i as f32 * 0.03;
    } else {
        primitive.center.y = i as f32 * 0.03;
    }
}

fn median(mut run: impl FnMut(u8)) -> f64 {
    run(0);
    let mut samples = [0.; 5];
    for (i, time) in samples.iter_mut().enumerate() {
        let start = Instant::now();
        run(i as u8 + 1);
        *time = start.elapsed().as_secs_f64() * 1000.;
    }
    samples.sort_by(f64::total_cmp);
    samples[2]
}

#[test]
#[ignore = "timing check, run separately in release mode"]
fn sampled_edits() {
    for (name, mut project) in fixtures() {
        for color in [false, true] {
            let full = median(|i| {
                edit(&mut project, i, color);
                sampled_preview(&project).unwrap().unwrap();
            });
            for resolution in [128, 64] {
                let mut cache = SampledPreviewCache::default();
                let mut input = project.clone();
                input.bake_resolution = resolution;
                let cached = median(|i| {
                    edit(&mut input, i, color);
                    cache.render(&input).unwrap().unwrap();
                });
                let mut pages = SampledPreviewCache::default();
                let mut changed = 0;
                let mut total = 0;
                let paged = median(|i| {
                    edit(&mut input, i, color);
                    let delta = pages.pages(&input).unwrap();
                    if i == 0 {
                        total = delta.updates.len();
                    }
                    changed += usize::from(i != 0) * delta.updates.len();
                });
                println!(
                    "{name} color={color} full={full:.2} ms, cache at {resolution}={cached:.2} ms, pages={paged:.2} ms, changed={:.1} of {total}",
                    changed as f64 / 5.
                );
            }
        }
    }
}

// The warm contour can visit cells in a different order from a one-shot bake.
fn compare(cache: &mut SampledPreviewCache, project: &Project) {
    let mesh = cache.render(project).unwrap().unwrap();
    let reference = sampled_preview(project).unwrap().unwrap();
    assert_eq!(mesh.triangle_count(), reference.triangle_count());
    assert_eq!(mesh.vertex_count(), reference.vertex_count());
    let vertices = |mesh: &oxyshape_core::Mesh| {
        let mut values: Vec<_> = mesh
            .positions
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    p.to_array().map(f32::to_bits),
                    mesh.color.get(i).map(|c| c.to_array().map(f32::to_bits)),
                )
            })
            .collect();
        values.sort_unstable();
        values
    };
    assert!(
        vertices(&mesh) == vertices(&reference),
        "cached vertex positions or colors changed"
    );
}

#[test]
fn cached_edits_match_one_shot_geometry_and_colors() {
    let mut cache = SampledPreviewCache::default();
    for (_, mut project) in fixtures() {
        project.bake_resolution = 32;
        compare(&mut cache, &project);
        edit(&mut project, 1, true);
        compare(&mut cache, &project);
        edit(&mut project, 2, false);
        compare(&mut cache, &project);
        project.adaptive_detail = true;
        compare(&mut cache, &project);
        project.smooth_passes = 2;
        compare(&mut cache, &project);
    }
}

// Compare oriented faces, including vertex colors, regardless of page order
// or the shared vertices duplicated along the edge of each page.
fn faces<'a>(meshes: impl IntoIterator<Item = &'a oxyshape_core::Mesh>) -> Vec<[[u32; 6]; 3]> {
    let mut out = vec![];
    for mesh in meshes {
        for tri in &mesh.triangles {
            let mut face = tri.map(|v| {
                let p = mesh.positions[v as usize];
                let c = mesh.color[v as usize];
                [p.x, p.y, p.z, c.x, c.y, c.z].map(f32::to_bits)
            });
            let first = (0..3).min_by_key(|&i| face[i]).unwrap();
            face.rotate_left(first);
            out.push(face);
        }
    }
    out.sort_unstable();
    out
}

#[test]
fn page_stream_matches_fresh_styled_surfaces_across_edits_and_resets() {
    use std::collections::BTreeMap;
    let mut cache = SampledPreviewCache::default();
    let mut pages = BTreeMap::new();
    let mut check = |project: &Project, reset: bool| {
        let update = cache.pages(project).unwrap();
        assert_eq!(update.reset, reset);
        if reset {
            pages.clear();
        }
        let changed = update.updates.len();
        for (key, mesh) in update.updates {
            if let Some(mesh) = mesh {
                pages.insert(key, mesh);
            } else {
                assert!(pages.remove(&key).is_some());
            }
        }
        let reference = sampled_preview(project).unwrap();
        assert!(faces(pages.values()) == faces(&reference));
        (changed, pages.len())
    };
    for (name, mut p) in fixtures() {
        p.bake_resolution = 32;
        if name == "array" {
            let Row::Shape { mirror, .. } = &mut p.rows[0] else {
                unreachable!()
            };
            *mirror = Some(oxyshape_core::MirrorPlane::X);
        }
        check(&p, true);
        assert_eq!(check(&p, false).0, 0);
        let before = p.clone();
        edit(&mut p, 1, true);
        let (changed, total) = check(&p, false);
        assert!(changed > 0 && changed <= total);
        edit(&mut p, 2, false);
        check(&p, false);
        check(&before, false);
        p.adaptive_detail = true;
        check(&p, true);
        for passes in [2, 0] {
            p.smooth_passes = passes;
            check(&p, true);
            assert_eq!(check(&p, false).0, 0);
        }
    }
}

#[test]
fn switching_color_modes_recolors_cached_stroke_pages_in_both_directions() {
    use oxyshape_core::sdf::ColorBlendMode::{Continuous, Legacy};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/boolean-colors-legacy-v29.oxb");
    let mut project = oxyshape_core::open_brush_recipes(&path)
        .unwrap()
        .remove(0)
        .project;
    project.brush_strokes = VolumeStrokes::new(vec![BrushStroke::new(
        BrushOperation::Subtract,
        0.16,
        0.05,
        vec![Vec3::new(0.4, 0., 0.6)],
    )])
    .unwrap();
    project.smooth_passes = 2;
    let mut pages = std::collections::BTreeMap::new();
    let mut cache = SampledPreviewCache::default();
    let mut whole = SampledPreviewCache::default();
    for (i, mode) in [Legacy, Continuous, Legacy].into_iter().enumerate() {
        project.color_blend_mode = mode;
        let delta = cache.pages(&project).unwrap();
        assert_eq!(delta.reset, i == 0);
        assert!(!delta.updates.is_empty());
        for (key, mesh) in delta.updates {
            pages.insert(key, mesh.unwrap());
        }
        let fresh = oxyshape_core::bake_mesh(&project).unwrap();
        assert!(faces(pages.values()) == faces([&fresh]));
        compare(&mut whole, &project);
        assert!(cache.pages(&project).unwrap().updates.is_empty());
    }
}
