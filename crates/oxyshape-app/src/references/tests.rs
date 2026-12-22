use super::*;
use crate::session::Session;
use glam::Vec3;
use std::path::Path;

fn guide() -> Reference {
    let image = ReferenceImage::open(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/icons/oxyshape.png")
            .as_path(),
    )
    .unwrap();
    Reference {
        image,
        width: 2.,
        center: [0.25, -0.5],
        opacity: 0.5,
        visible: true,
        locked: false,
    }
}

#[test]
fn all_standard_views_follow_the_projected_model_across_pan_zoom_and_resize() {
    let r = guide();
    for &(_, view) in views::VIEWS {
        let mut camera = Camera {
            target: Vec3::new(0.3, 0.7, -0.2),
            distance: 5.,
            orthographic: true,
            ..Camera::default()
        };
        view.apply(&mut camera);
        let up = camera.up();
        let right = camera.forward().cross(up);
        let center = r.center[0] * right + r.center[1] * up;
        for size in [vec2(711., 437.), vec2(326., 370.)] {
            let viewport = Rect::from_min_size(pos2(3., 21.), size);
            let rect = frame(&r, &camera, viewport);
            for (point, world) in [
                (rect.center(), center),
                (rect.right_center(), center + right * r.width / 2.),
            ] {
                let pixel = camera.project(world, glam::vec2(size.x, size.y)).unwrap();
                assert!(point.distance(viewport.min + vec2(pixel.x, pixel.y)) < 0.001);
            }
            camera.pan(glam::vec2(-45., 13.), size.y);
            camera.zoom(2.);
        }
    }
}

#[test]
fn aligning_an_empty_stack_is_undoable_and_locking_returns_pointer_control() {
    let guides = Guides {
        open: true,
        viewport: Rect::from_min_size(pos2(0., 20.), vec2(740., 580.)),
        ..Default::default()
    };
    let mut camera = Camera {
        orthographic: true,
        ..Default::default()
    };
    View::Front.apply(&mut camera);
    let mut p = Project {
        rows: vec![],
        ..Default::default()
    };
    let mut r = guide();
    fit(&mut r, &camera, guides.viewport);
    let rect = frame(&r, &camera, guides.viewport);
    assert!(rect.center().distance(guides.viewport.center()) < 0.001);
    p.references.insert(View::Front, r);
    let mut doc = Session::new(p, None, "empty".into(), false);
    let before = doc.current.clone();
    let drag = guides.hit(&before.project, &camera, rect.center()).unwrap();
    let delta = vec2(21., -39.);
    for fraction in [0.2, 0.6, 1.] {
        drag.apply(&before.project, &mut doc.current.project, delta * fraction);
    }
    let moved = doc.current.clone();
    let current = &moved.project.references[&View::Front];
    let new_rect = frame(current, &camera, guides.viewport);
    assert!(new_rect.center().distance(rect.center() + delta) < 0.001);
    assert!(
        current
            .image
            .same_asset(&before.project.references[&View::Front].image)
    );
    doc.record(before.clone());
    assert!(doc.dirty() && doc.undo() && !doc.can_undo());
    assert_eq!(doc.current.project, before.project);
    assert!(!doc.dirty() && doc.redo());
    assert_eq!(doc.current.project, moved.project);
    let resize = guides
        .hit(&moved.project, &camera, new_rect.right_bottom())
        .unwrap();
    resize.apply(
        &moved.project,
        &mut doc.current.project,
        -new_rect.size() * 0.25,
    );
    let p = &mut doc.current.project;
    let resized = &p.references[&View::Front];
    assert_eq!(resized.center, current.center);
    assert!((resized.width - current.width * 0.5).abs() < 0.001);
    p.references.get_mut(&View::Front).unwrap().locked = true;
    assert!(!guides.can_import(p, &camera));
    assert!(guides.hit(p, &camera, new_rect.center()).is_none());
    assert!(visible(p, &camera).is_some());
    View::Back.apply(&mut camera);
    assert!(visible(p, &camera).is_none());
    View::Front.apply(&mut camera);
    camera.orthographic = false;
    assert!(visible(p, &camera).is_none());
    camera.orthographic = true;
    p.references.get_mut(&View::Front).unwrap().visible = false;
    assert!(visible(p, &camera).is_none());
    p.references.get_mut(&View::Front).unwrap().visible = true;
    camera.orbit(glam::Vec2::ONE);
    assert!(visible(p, &camera).is_none());
}
