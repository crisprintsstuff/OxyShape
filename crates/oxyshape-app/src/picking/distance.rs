//! One local distance query per candidate. Adapted from oxy-vdb's model
//! equations (OxyBrush Contributors, MIT/Apache-2.0, see RFC 0022).
use glam::{Vec2, Vec3, Vec3Swizzles};
use oxyshape_core::sdf::{
    EdgeProfile, PreparedStack, Shape, spline_distance, tapered_spline_distance,
};

fn rounded(q: Vec3, radius: f32) -> f32 {
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - radius
}

// Offsets from the core box. Use the closest of the face, bevel
// and corner planes inside and the distance to the bevel simplex outside.
fn chamfer(q: Vec3, width: f32) -> f32 {
    let planes = |v: Vec3| {
        let sum = v.element_sum();
        Vec3::new(v.max_element(), sum - v.min_element(), sum) - width
    };
    let inside = (planes(q) * Vec3::new(1., std::f32::consts::FRAC_1_SQRT_2, 3_f32.sqrt().recip()))
        .max_element();
    if inside <= 0. {
        return inside;
    }
    let positive = q.max(Vec3::ZERO);
    let excess = (planes(positive) / Vec3::new(1., 2., 3.)).max_element();
    positive.min(Vec3::splat(excess)).length()
}

pub(super) fn distance(stack: &PreparedStack, index: usize, sample: Vec3) -> f32 {
    let (primitive, inverse) = &stack.shapes[index];
    let offset = sample - primitive.center;
    let local = inverse.map_or(offset, |q| q * offset);
    let scale = stack.local_scales[index];
    let bounds = scale
        .scaled_half_size
        .map(|half| rounded(local.abs() - half, 0.));
    if let (Shape::Box { .. }, Some(d)) = (primitive.shape, bounds) {
        return d;
    }
    let p = local * scale.inverse;
    let cylinder = |radius, height, width, profile| {
        let q = Vec2::new(p.xz().length() - radius, p.y.abs() - height * 0.5) + Vec2::splat(width);
        match profile {
            EdgeProfile::Fillet => q.max(Vec2::ZERO).length() + q.max_element().min(0.) - width,
            EdgeProfile::Chamfer => {
                let plane = (q.max_element() - width)
                    .max((q.element_sum() - width) * std::f32::consts::FRAC_1_SQRT_2);
                if plane <= 0. {
                    return plane;
                }
                let outside = q.max(Vec2::ZERO);
                let excess =
                    (outside.max_element() - width).max((outside.element_sum() - width) * 0.5);
                outside.min(Vec2::splat(excess)).length()
            }
        }
    };
    let d = match primitive.shape {
        Shape::Sphere { radius } => p.length() - radius,
        Shape::Box { size, .. } => rounded(p.abs() - size * 0.5, 0.),
        Shape::RoundedBox { size, rounding, .. } => {
            rounded(p.abs() - size * 0.5 + rounding, rounding)
        }
        Shape::ChamferedBox { size, width, .. } => chamfer(p.abs() - size * 0.5 + width, width),
        Shape::Cylinder { radius, height, .. } => cylinder(radius, height, 0., EdgeProfile::Fillet),
        Shape::ProfiledCylinder {
            radius,
            height,
            width,
            profile,
            ..
        } => cylinder(radius, height, width, profile),
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            ..
        } => {
            let pt = Vec2::new(p.xz().length(), p.y + height * 0.5);
            let edge = Vec2::new(top_radius - bottom_radius, height);
            let v = pt - Vec2::X * bottom_radius;
            let nearest = (v.dot(edge) / edge.length_squared()).clamp(0., 1.);
            let cap = |r: f32, y| pt.distance(Vec2::new(r.min(pt.x), y));
            let d = (v - edge * nearest)
                .length()
                .min(cap(bottom_radius, 0.))
                .min(cap(top_radius, height));
            if (0.0..=height).contains(&pt.y) && edge.perp_dot(v) >= 0. {
                -d
            } else {
                d
            }
        }
        Shape::Capsule { radius, length, .. } => {
            p.distance(Vec3::Y * p.y.clamp(-length * 0.5, length * 0.5)) - radius
        }
        Shape::Spline {
            controls, radius, ..
        } => {
            let points = stack.splines[index].as_deref().expect("prepared spline");
            match &stack.spline_radii[index] {
                Some(radii) => tapered_spline_distance(p, points, radii),
                None => spline_distance(p, points, controls.radius_at(0, radius).unwrap_or(radius)),
            }
        }
    } * scale.minimum;
    bounds.map_or(d, |lower| lower.max(d))
}
