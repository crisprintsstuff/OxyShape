use super::*;
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2};
use oxyshape_core::sdf::{EdgeProfile, Group, Operation, Primitive, SplinePoints};

#[test]
fn proportional_resize_matches_the_shared_group_transform() {
    let degrees = Vec3::new(17.0, 0.0, -41.0);
    let size = Vec3::new(1.0, 2.0, 3.0);
    let controls = SplinePoints::new(&[Vec3::X, Vec3::Y, Vec3::NEG_Z]).unwrap();
    let mut group = Group::new(0, 1, Vec3::ZERO);
    group.scale = 1.5;
    for mut shape in [
        Shape::Sphere { radius: 0.5 },
        Shape::Box { size, degrees },
        Shape::RoundedBox {
            size,
            degrees,
            rounding: 0.25,
        },
        Shape::ChamferedBox {
            size,
            degrees,
            width: 0.125,
        },
        Shape::Cylinder {
            radius: 0.5,
            height: 2.0,
            degrees,
        },
        Shape::ProfiledCylinder {
            radius: 0.5,
            height: 2.0,
            profile: EdgeProfile::Fillet,
            width: 0.2,
            degrees,
        },
        Shape::TaperedCylinder {
            bottom_radius: 0.5,
            top_radius: 0.0,
            height: 1.0,
            degrees,
        },
        Shape::Capsule {
            radius: 0.25,
            length: 0.0,
            degrees,
        },
        Shape::Spline {
            controls,
            radius: 0.1,
            degrees,
        },
    ] {
        let primitive = Primitive::new(shape, Vec3::ZERO, Operation::Add);
        resize(&mut shape, None, group.scale);
        assert_eq!(shape, group.transform_shape(primitive).0.shape);
    }
}

#[test]
fn uniform_limits_preserve_ratios_and_axis_edits_keep_profiles_valid() {
    let mut shape = Shape::RoundedBox {
        size: Vec3::new(50.0, 100.0, 200.0),
        rounding: 10.0,
        degrees: Vec3::ZERO,
    };
    resize(&mut shape, None, 100.0);
    assert_eq!(shape.half_size() * 2.0, Vec3::new(250.0, 500.0, MAX_SIZE));
    resize(&mut shape, Some(2), 0.001);
    assert!(matches!(shape, Shape::RoundedBox { rounding: 0.5, .. }));
    let mut cone = Shape::TaperedCylinder {
        bottom_radius: 0.0,
        top_radius: 0.5,
        height: 2.0,
        degrees: Vec3::ZERO,
    };
    resize(&mut cone, None, 0.001);
    assert_eq!(
        cone.half_size(),
        Vec3::new(MIN_SIZE, 2.0 * MIN_SIZE, MIN_SIZE)
    );
    resize(&mut cone, Some(0), 2.0);
    assert!(matches!(
        cone,
        Shape::TaperedCylinder {
            bottom_radius: 0.0,
            top_radius: 0.02,
            height: 0.04,
            ..
        }
    ));
    let mut cylinder = Shape::ProfiledCylinder {
        radius: 0.5,
        height: 1.0,
        profile: EdgeProfile::Chamfer,
        width: 0.25,
        degrees: Vec3::ZERO,
    };
    resize(&mut cylinder, Some(1), 0.125);
    assert!(matches!(
        cylinder,
        Shape::ProfiledCylinder {
            radius: 0.5,
            width: 0.0625,
            ..
        }
    ));
}

fn frame(ctx: &Context, shape: &mut Shape, events: Vec<Event>) {
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        factor(ui, shape, Some(0), "X ", 92.0, "Scale X")
    });
    output.textures_delta.clear();
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn typed_multiplier_applies_once_and_cancels_without_partial_edits() {
    let ctx = Context::default();
    let mut shape = Shape::Box {
        size: Vec3::ONE,
        degrees: Vec3::ZERO,
    };
    let p = egui::pos2(30.0, 10.0);
    for (text, end, expected) in [
        ("1.25", Key::Escape, 1.0),
        ("NaN", Key::Enter, 1.0),
        ("-2", Key::Enter, 1.0),
        ("1.25", Key::Enter, 1.25),
        ("2", Key::Enter, 2.5),
    ] {
        let original = shape;
        frame(&ctx, &mut shape, vec![]);
        frame(
            &ctx,
            &mut shape,
            vec![Event::PointerMoved(p), button(p, true)],
        );
        frame(&ctx, &mut shape, vec![button(p, false)]);
        frame(&ctx, &mut shape, vec![]);
        frame(&ctx, &mut shape, vec![Event::Text(text.into())]);
        assert_eq!(shape, original);
        frame(&ctx, &mut shape, vec![key(end)]);
        frame(&ctx, &mut shape, vec![]);
        assert_eq!(shape.half_size() * 2.0, Vec3::new(expected, 1.0, 1.0));
    }
}

#[test]
fn reversing_a_drag_uses_the_initial_dimensions_and_escape_restores_them() {
    let ctx = Context::default();
    let original = Shape::Box {
        size: Vec3::new(800.0, 2.0, 1.0),
        degrees: Vec3::ZERO,
    };
    let mut shape = original;
    let p = egui::pos2(30.0, 10.0);
    frame(&ctx, &mut shape, vec![]);
    frame(
        &ctx,
        &mut shape,
        vec![Event::PointerMoved(p), button(p, true)],
    );
    frame(
        &ctx,
        &mut shape,
        vec![Event::PointerMoved(p + egui::vec2(50.0, 0.0))],
    );
    assert_eq!(shape.half_size().x * 2.0, MAX_SIZE);
    let end = p + egui::vec2(10.0, 0.0);
    frame(&ctx, &mut shape, vec![Event::PointerMoved(end)]);
    assert_eq!(shape.half_size().x * 2.0, 880.0);
    frame(&ctx, &mut shape, vec![key(Key::Escape), button(end, false)]);
    assert_eq!(shape, original);
}
