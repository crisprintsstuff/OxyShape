use super::{Case, cases};
use glam::{Vec2, Vec3};
use oxy_render::{
    BackgroundStyle, Camera, DrawItem, DrawKind, RenderTarget, SdfPreview, ViewSettings,
    ViewportRenderer,
};
use oxyshape_core::{Project, bake_glb};
use std::time::Instant;

// RGBA rows must be aligned to 256 bytes for the readback.
const SIDE: u32 = 384;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn median_ms(mut run: impl FnMut()) -> f64 {
    run(); // Warm the pipeline or filesystem before sampling.
    let mut times = [0.0; 5];
    for time in &mut times {
        let start = Instant::now();
        run();
        *time = start.elapsed().as_secs_f64() * 1000.0;
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

struct Viewport {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Viewport {
    fn new() -> Self {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("wgpu adapter");
        let info = adapter.get_info();
        println!(
            "{} {:?} {:?}, {SIDE}x{SIDE}",
            info.name, info.backend, info.device_type
        );
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            required_features: adapter.features() & oxy_render::optional_features(),
            ..Default::default()
        }))
        .unwrap();
        let (texture, view) = Self::target(&device, SIDE);
        let renderer = ViewportRenderer::new(&device, &queue, FORMAT);
        Self {
            device,
            queue,
            renderer,
            texture,
            view,
        }
    }

    fn target(device: &wgpu::Device, side: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Modeling comparison"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        (texture, view)
    }

    fn resize(&mut self, side: u32) {
        if self.texture.width() != side {
            (self.texture, self.view) = Self::target(&self.device, side);
        }
    }

    fn draw(&mut self, project: &Project, camera: &Camera, interactive: bool, items: &[DrawItem]) {
        let recipe = project.recipe();
        let preview = items.is_empty().then_some(SdfPreview {
            stack: recipe.stack(),
            material: 0,
            matcap_color: [1.0; 4],
            tinted: false,
            interactive,
        });
        self.renderer.set_sdf_preview_with_appearance(
            &self.device,
            preview,
            recipe.mirrors,
            recipe.appearance(),
        );
        let side = self.texture.width();
        let target = RenderTarget {
            view: &self.view,
            size: (side, side),
            viewport: [0.0, 0.0, side as f32, side as f32],
            clear: true,
        };
        let settings = ViewSettings {
            background_style: BackgroundStyle::Flat,
            background: [1.0, 0.0, 1.0],
            ..Default::default()
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.renderer.render(
            &self.device,
            &self.queue,
            &mut encoder,
            &target,
            camera,
            &settings,
            items,
        );
        self.queue.submit([encoder.finish()]);
        // Include completion, not just the CPU cost of queue submission.
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn silhouette(&self) -> Vec<bool> {
        // Ignore near-magenta pixels along antialiased edges.
        self.read_pixels(|p| p[0] < 220 || p[1] > 35 || p[2] < 220)
    }

    fn read_pixels<T>(&self, sample: impl Fn(&[u8; 4]) -> T) -> Vec<T> {
        let side = self.texture.width();
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(side * side * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        rx.recv().unwrap().unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        bytes.as_chunks::<4>().0.iter().map(sample).collect()
    }
}

fn compare(case: &Case, camera: &Camera, label: &str, preview: &[bool], mesh: &[bool]) {
    let mut intersection = 0;
    let mut union = 0;
    for (&a, &b) in preview.iter().zip(mesh) {
        intersection += usize::from(a && b);
        union += usize::from(a || b);
    }
    let iou = intersection as f64 / union as f64;
    println!("{} {label} silhouette IoU {iou:.4}", case.name);
    assert!(iou >= 0.95, "{} {label} silhouette mismatch", case.name);
    if camera.orthographic {
        // A narrow cut can disappear without significantly changing total area.
        for &(x, y, z) in &case.probes {
            let pixel = camera
                .project(Vec3::new(x, y, 0.0), Vec2::splat(SIDE as f32))
                .unwrap();
            let i = pixel.y as usize * SIDE as usize + pixel.x as usize;
            assert_eq!(
                (preview[i], mesh[i]),
                (z.is_some(), z.is_some()),
                "{} {label} at ({x}, {y})",
                case.name
            );
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter, run separately in release mode"]
fn preview_and_bake() {
    let mut viewport = Viewport::new();
    let dir = tempfile::tempdir().unwrap();
    let glb = dir.path().join("model.glb");
    for (index, case) in cases().into_iter().enumerate() {
        viewport.renderer.retain(|_| false);
        let project = case.reopen(dir.path());
        let mut triangles = 0;
        let bake = median_ms(|| {
            triangles = bake_glb(&project, &glb, case.name).unwrap();
        });
        let mut mesh = case.check_glb(&glb);
        let mut camera = Camera {
            pitch: 0.45,
            yaw: 0.58,
            ..Camera::default()
        };
        camera.frame(project.recipe().bounds());
        let mut moving = camera;
        viewport.resize(SIDE / 2);
        let half = median_ms(|| {
            moving.yaw += 0.01;
            viewport.draw(&project, &moving, false, &[]);
        });
        viewport.resize(SIDE);
        let interactive = median_ms(|| {
            camera.yaw += 0.01;
            viewport.draw(&project, &camera, true, &[]);
        });
        let settled = median_ms(|| viewport.draw(&project, &camera, false, &[]));
        println!(
            "{} median ms: interactive {interactive:.2}, half {half:.2}, settled {settled:.2}, bake GLB {bake:.2} ({triangles} triangles baked, {} reimported)",
            case.name,
            mesh.triangle_count()
        );

        let item = upload(&mut viewport, index as u64 + 1, &mut mesh);
        let mut front = Camera {
            orthographic: true,
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        };
        front.frame(project.recipe().bounds());
        for (view, camera) in [("oblique", camera), ("front", front)] {
            viewport.draw(&project, &camera, false, &[item]);
            let baked = viewport.silhouette();
            for (mode, interactive) in [("interactive", true), ("settled", false)] {
                viewport.draw(&project, &camera, interactive, &[]);
                compare(
                    &case,
                    &camera,
                    &format!("{view} {mode}"),
                    &viewport.silhouette(),
                    &baked,
                );
            }
            viewport.resize(SIDE / 2);
            viewport.draw(&project, &camera, false, &[]);
            let half = viewport.silhouette();
            // Compare each half-size sample with its 2x2 block in the full-size GLB.
            let side = SIDE as usize;
            let expanded: Vec<_> = (0..side * side)
                .map(|i| half[(i / side / 2) * (side / 2) + (i % side) / 2])
                .collect();
            compare(&case, &camera, &format!("{view} half"), &expanded, &baked);
            viewport.resize(SIDE);
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn editable_color_preview_matches_the_embedded_mesh() {
    use oxyshape_core::{MirrorPlane, Row, export_brush_project, open_brush_recipes};
    let mut project = Project {
        bake_resolution: 64,
        ..Project::default()
    };
    let [
        Row::Shape { style: base, .. },
        Row::Shape {
            primitive,
            mirror,
            style,
            ..
        },
    ] = project.rows.as_mut_slice()
    else {
        unreachable!()
    };
    base.color = Some([230, 36, 30]);
    style.color = Some([32, 58, 242]);
    style.paint_only = true;
    primitive.center = Vec3::new(0.5, 0., 0.825);
    *mirror = Some(MirrorPlane::X);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stripes.oxb");
    export_brush_project(&project, &path, "Stripes").unwrap();
    let returned = open_brush_recipes(&path).unwrap().pop().unwrap();
    let scene = oxy_doc::Scene::from_data(oxy_doc::format::load(&path).unwrap()).unwrap();
    let mesh = &scene.active().mesh;
    let mut camera = Camera {
        orthographic: true,
        yaw: 0.,
        pitch: 0.,
        ..Camera::default()
    };
    camera.frame(returned.project.recipe().bounds());
    let mut viewport = Viewport::new();
    for moving in [false, true] {
        viewport.draw(&returned.project, &camera, moving, &[]);
        let pixels = viewport.read_pixels(|p| *p);
        for (x, channel) in [(-0.5, 2), (0., 0), (0.5, 2)] {
            let probe = Vec3::new(x, 0., 0.825);
            let (i, &point) = mesh
                .positions
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.distance_squared(probe)
                        .total_cmp(&b.distance_squared(probe))
                })
                .unwrap();
            let xy = camera.project(point, Vec2::splat(SIDE as f32)).unwrap();
            let pixel = pixels[xy.y as usize * SIDE as usize + xy.x as usize];
            // Matcap lighting changes brightness. Both the embedded sRGB
            // color and the preview must retain the expected dominant hue.
            let rgb = Vec3::new(pixel[0] as f32, pixel[1] as f32, pixel[2] as f32);
            for color in [mesh.color[i], rgb] {
                assert!(
                    color[channel] > (color.element_sum() - color[channel]) * 1.5,
                    "color at {point:?}, moving {moving}: {color:?}"
                );
            }
        }
    }
}

fn upload(viewport: &mut Viewport, id: u64, mesh: &mut oxy_mesh::Mesh) -> DrawItem {
    let item = DrawItem {
        id,
        active: false,
        kind: DrawKind::Piece,
        material: 0,
        instances: None,
        wireframe: false,
        color_map: false,
        fur_colors: None,
        glass: None,
    };
    viewport.renderer.sync(
        &viewport.device,
        &viewport.queue,
        item.id,
        mesh,
        oxy_render::DEFAULT_SPLIT_ANGLE_DEG,
        false,
    );
    item
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn linear_array_preview_matches_glb() {
    compare_stack(super::array::drills());
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn large_stack_preview_matches_glb() {
    compare_stack(super::large_stack());
}

fn compare_stack(case: Case) {
    let dir = tempfile::tempdir().unwrap();
    let glb = dir.path().join("stack.glb");
    let project = case.reopen(dir.path());
    bake_glb(&project, &glb, case.name).unwrap();
    let mut mesh = case.check_glb(&glb);
    let mut viewport = Viewport::new();
    let item = upload(&mut viewport, 1, &mut mesh);
    for (view, yaw, pitch) in [("front", 0., 0.), ("oblique", 0.4, 0.25)] {
        let mut camera = Camera {
            orthographic: yaw == 0.,
            yaw,
            pitch,
            ..Camera::default()
        };
        camera.frame(project.recipe().bounds());
        viewport.draw(&project, &camera, false, &[item]);
        let baked = viewport.silhouette();
        for interactive in [true, false] {
            viewport.draw(&project, &camera, interactive, &[]);
            compare(
                &case,
                &camera,
                &format!("{view} interactive={interactive}"),
                &viewport.silhouette(),
                &baked,
            );
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn converted_mesh_preview_matches_glb() {
    use oxyshape_core::{MeshBase, Row, sdf::MeshSource};
    let cube = oxy_mesh::primitives::cube(2, 2.);
    let base = MeshSource::new(cube.positions.clone(), cube.triangles.clone()).unwrap();
    let mut project = Project {
        source: Some(MeshBase(base.into())),
        bake_resolution: 64,
        ..Project::default()
    };
    project.rows.remove(0);
    let Row::Shape { primitive, .. } = &mut project.rows[0] else {
        unreachable!()
    };
    primitive.center = Vec3::ZERO;
    primitive.shape = oxyshape_core::sdf::Shape::Cylinder {
        radius: 0.34,
        height: 3.,
        degrees: Vec3::X * 90.,
    };
    let case = Case {
        name: "converted block",
        project,
        probes: vec![(0., 0., None), (0.68, 0., Some(1.))],
    };
    compare_sampled(case);
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn volume_stroke_preview_matches_glb() {
    use oxyshape_core::{
        VolumeStrokes,
        sdf::{BrushOperation, BrushStroke},
    };
    let mut project = Project {
        bake_resolution: 64,
        ..Project::default()
    };
    project.rows.truncate(1);
    let points = (-3..=3)
        .map(|i| Vec3::new(-0.25, 0., i as f32 * 0.36))
        .collect();
    project.brush_strokes = VolumeStrokes::new(vec![
        BrushStroke::new(BrushOperation::Subtract, 0.23, 0.05, points),
        BrushStroke::new(
            BrushOperation::Add,
            0.27,
            0.,
            vec![Vec3::new(0.4, 0.75, 0.)],
        ),
    ])
    .unwrap();
    compare_sampled(Case {
        name: "carved volume",
        project,
        probes: vec![
            (-0.25, 0., None),
            (0.45, 0., Some(0.825)),
            (0.4, 0.75, Some(0.27)),
        ],
    });
}

fn compare_sampled(case: Case) {
    let dir = tempfile::tempdir().unwrap();
    let project = case.reopen(dir.path());
    let glb = dir.path().join("source.glb");
    bake_glb(&project, &glb, case.name).unwrap();
    let mut cache = oxyshape_core::SampledPreviewCache::default();
    let initial = cache.pages(&project).unwrap();
    assert!(initial.reset && initial.updates.len() > 1);
    let mut baked = case.check_glb(&glb);
    let mut viewport = Viewport::new();
    let b = upload(&mut viewport, 1, &mut baked);
    let mut pages = Vec::new();
    for (_, mesh) in initial.updates {
        let mut page = mesh.unwrap();
        let mut item = upload(&mut viewport, pages.len() as u64 + 2, &mut page);
        item.active = true;
        pages.push(item);
    }
    let unchanged = cache.pages(&project).unwrap();
    assert!(!unchanged.reset && unchanged.updates.is_empty());
    for (view, yaw, pitch) in [("front", 0., 0.), ("oblique", 0.58, 0.45)] {
        let mut camera = Camera {
            yaw,
            pitch,
            orthographic: yaw == 0.,
            ..Camera::default()
        };
        camera.frame(project.recipe().bounds());
        viewport.draw(&project, &camera, false, &pages);
        let sampled = viewport.silhouette();
        viewport.draw(&project, &camera, false, &[b]);
        compare(&case, &camera, view, &sampled, &viewport.silhouette());
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn duplicate_preview_matches_glb() {
    let case = super::duplicate::cutters();
    let dir = tempfile::tempdir().unwrap();
    let glb = dir.path().join("copies.glb");
    let project = case.reopen(dir.path());
    bake_glb(&project, &glb, case.name).unwrap();
    let mut mesh = case.check_glb(&glb);
    let mut viewport = Viewport::new();
    let item = upload(&mut viewport, 1, &mut mesh);
    for (view, yaw, pitch) in [("front", 0., 0.), ("oblique", 0.4, 0.25)] {
        let mut camera = Camera {
            orthographic: yaw == 0.,
            yaw,
            pitch,
            ..Camera::default()
        };
        camera.frame(project.recipe().bounds());
        viewport.draw(&project, &camera, false, &[item]);
        let baked = viewport.silhouette();
        viewport.draw(&project, &camera, false, &[]);
        compare(&case, &camera, view, &viewport.silhouette(), &baked);
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn nested_groups_preview_matches_glb() {
    compare_stack(super::array::nested_drills());
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn edited_group_pivots_preview_matches_glb() {
    compare_stack(super::array::pivoted_drills());
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn relief_edge_preview_matches_glb() {
    use oxyshape_core::{
        Row, RowPath,
        sdf::{Operation, Primitive, Shape},
    };
    // Intersect a slice through both stamps and turn it towards the camera.
    // The floor and top now affect the silhouette, even on a solid plate.
    let mut case = super::relief::edges();
    let p = &mut case.project;
    let slice = Shape::Box {
        size: Vec3::new(3., 0.2, 1.2),
        degrees: Vec3::ZERO,
    };
    p.add(
        Primitive::new(slice, Vec3::ZERO, Operation::Intersect),
        None,
    )
    .unwrap();
    assert!(RowPath::root(0).group_range(p, 4));
    let Row::Group { group, .. } = &mut p.rows[0] else {
        unreachable!()
    };
    group.pivot = Vec3::ZERO;
    group.center = Vec3::ZERO;
    group.degrees.x = -90.;
    case.probes = vec![
        (-0.5, 0.36, Some(0.1)),
        (-0.31, 0.375, None),
        (0.5, 0.04, None),
        (0.735, 0.025, Some(0.1)),
    ];
    compare_stack(case);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn baked_wireframe_toggles_without_replacing_the_surface() {
    let project = Project {
        bake_resolution: 64,
        ..Project::default()
    };
    let mut mesh = oxyshape_core::bake_mesh(&project).unwrap();
    let mut viewport = Viewport::new();
    let mut camera = Camera::default();
    camera.frame(mesh.bounds());
    let mut item = upload(&mut viewport, 0, &mut mesh);
    item.active = true;
    viewport.draw(&project, &camera, false, &[item]);
    let solid = viewport.read_pixels(|p| *p);
    for wireframe in [true, false] {
        item.wireframe = wireframe;
        viewport.renderer.sync(
            &viewport.device,
            &viewport.queue,
            item.id,
            &mut mesh,
            oxy_render::DEFAULT_SPLIT_ANGLE_DEG,
            wireframe,
        );
        viewport.draw(&project, &camera, false, &[item]);
        let pixels = viewport.read_pixels(|p| *p);
        let changed = pixels.iter().zip(&solid).filter(|(a, b)| a != b).count();
        if wireframe {
            assert!(changed > 1000, "only {changed} pixels changed");
        } else {
            assert_eq!(changed, 0);
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn smoothing_preserves_the_bore_and_colored_plate_silhouette() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/smoothing-v31.oxb");
    let mut project = oxyshape_core::open_brush_recipes(&fixture)
        .unwrap()
        .remove(0)
        .project;
    project.smooth_passes = 4;
    compare_stack(Case {
        name: "smoothed plate",
        project,
        probes: vec![(0.45, 0., None), (0., 0., Some(0.3))],
    });
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn boolean_color_changes_match_the_reimported_glb() {
    use oxyshape_core::sdf::ColorBlendMode::{Continuous, Legacy};

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/boolean-colors-continuous-v32.oxb");
    let mut project = oxyshape_core::open_brush_recipes(&path)
        .unwrap()
        .remove(0)
        .project;
    let mut camera = Camera {
        orthographic: true,
        yaw: 0.,
        pitch: 0.,
        ..Camera::default()
    };
    camera.frame(project.recipe().bounds());
    let mut view = Viewport::new();
    let dir = tempfile::tempdir().unwrap();
    let glb = dir.path().join("joins.glb");
    let mut render = |mode, id| {
        project.color_blend_mode = mode;
        bake_glb(&project, &glb, "Joins").unwrap();
        let (_, mut mesh) = oxy_io::import_pieces(&glb).unwrap().pop().unwrap();
        let item = upload(&mut view, id, &mut mesh);
        let rgb = |p: &[u8; 4]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        view.draw(&project, &camera, false, &[item]);
        let baked = view.read_pixels(rgb);
        let live = [true, false].map(|interactive| {
            view.draw(&project, &camera, interactive, &[]);
            view.read_pixels(rgb)
        });
        (baked, live)
    };
    let (old, previous) = render(Legacy, 1);
    let (new, current) = render(Continuous, 2);
    // Compare the direction of visible RGB changes, since lighting and
    // triangle interpolation can differ between the two renderers.
    for (before, after) in previous.iter().zip(&current) {
        let mut changed = 0;
        let mut matched = 0;
        for i in 0..old.len() {
            let delta = new[i] - old[i];
            if delta.length() > 20. {
                changed += 1;
                if delta.dot(after[i] - before[i]) > 0. {
                    matched += 1;
                }
            }
        }
        println!("Boolean color changes aligned at {matched}/{changed} pixels");
        assert!(changed > 500 && matched * 10 > changed * 9);
    }
}
