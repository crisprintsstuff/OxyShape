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
                println!(
                    "{name} color={color} full={full:.2} ms, cache at {resolution}={cached:.2} ms"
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
    }
}
