use eframe::egui;
use glam::Vec3;
use oxyshape_core::sdf::{Group, MAX_SIZE, MIN_SIZE, Primitive, Shape, scale_cylinder_radii};

#[cfg(test)]
mod tests;

pub fn controls(ui: &mut egui::Ui, primitive: &mut Primitive) {
    let scale = &mut primitive.local_scale;
    ui.horizontal(|ui| {
        ui.label("Local scale");
        if ui
            .add_enabled(*scale != Vec3::ONE, egui::Button::new("Reset"))
            .on_hover_text("Restore all local scale factors to 1×. Keep the base dimensions.")
            .clicked()
        {
            *scale = Vec3::ONE;
        }
    });
    ui.horizontal(|ui| {
        let width = ui.available_width() / 3.0 - ui.spacing().item_spacing.x;
        for (axis, label) in ["X ", "Y ", "Z "].into_iter().enumerate() {
            local_axis(ui, &mut scale[axis], label, width);
        }
    });
    ui.collapsing("Resize dimensions", |ui| {
        dimension_controls(ui, &mut primitive.shape);
    });
}

fn local_axis(ui: &mut egui::Ui, scale: &mut f32, label: &str, width: f32) {
    edit(
        ui,
        scale,
        *scale,
        |ui, value| {
            ui.add_sized(
                [width, 20.0],
                scale_value(value)
                    .prefix(label)
                    .suffix("×")
                    .range(Primitive::LOCAL_SCALE_RANGE)
                    .max_decimals(4),
            )
            .on_hover_text(
                "Scale along this local axis before rotation. Base dimensions stay unchanged.",
            )
        },
        |scale, value| *scale = value,
    );
}

fn dimension_controls(ui: &mut egui::Ui, shape: &mut Shape) {
    ui.horizontal(|ui| {
        ui.label("Scale by");
        factor(
            ui,
            shape,
            None,
            "All ",
            92.0,
            "Scale all dimensions together, including edge widths.",
        );
    });
    let axes: &[(&str, &str)] = match shape {
        Shape::Sphere { .. } | Shape::Spline { .. } => return,
        Shape::Box { .. } | Shape::RoundedBox { .. } | Shape::ChamferedBox { .. } => &[
            ("X ", "Scale along local X."),
            ("Y ", "Scale along local Y."),
            ("Z ", "Scale along local Z."),
        ],
        Shape::Capsule { .. } => &[
            ("XZ ", "Scale the cap radius."),
            ("Y ", "Scale the straight section."),
        ],
        Shape::Cylinder { .. } | Shape::TaperedCylinder { .. } | Shape::ProfiledCylinder { .. } => {
            &[
                ("XZ ", "Scale both end radii together."),
                ("Y ", "Scale the height."),
            ]
        }
    };
    ui.horizontal(|ui| {
        let width = ui.available_width() / axes.len() as f32 - ui.spacing().item_spacing.x;
        for (index, &(label, hint)) in axes.iter().enumerate() {
            factor(ui, shape, Some(index), label, width, hint);
        }
    });
}

fn factor(
    ui: &mut egui::Ui,
    shape: &mut Shape,
    axis: Option<usize>,
    label: &str,
    width: f32,
    hint: &str,
) {
    edit(
        ui,
        shape,
        1.0,
        |ui, value| {
            ui.add_sized(
                [width, 20.0],
                scale_value(value)
                    .prefix(label)
                    .suffix("×")
                    .range(MIN_SIZE / MAX_SIZE..=MAX_SIZE / MIN_SIZE)
                    .max_decimals(5),
            )
            .on_hover_text(format!(
                "{hint}\nDrag or type a multiplier. The field resets to 1× after applying it."
            ))
        },
        |shape, value| resize(shape, axis, value),
    );
}

pub fn group_control(ui: &mut egui::Ui, scale: &mut f32) {
    ui.horizontal(|ui| {
        ui.label("Scale");
        edit(
            ui,
            scale,
            *scale,
            |ui, value| {
                ui.add_sized(
                    [92.0, 20.0],
                    scale_value(value)
                        .suffix("×")
                        .range(Group::SCALE_RANGE)
                        .max_decimals(3),
                )
                .on_hover_text("Set the group's uniform scale around its pivot.")
            },
            |scale, value| *scale = value,
        );
    });
}

fn scale_value(value: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .speed(0.01)
        .custom_parser(|text| {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        })
        .update_while_editing(false)
}

fn edit<T: Copy + Send + Sync + 'static>(
    ui: &mut egui::Ui,
    target: &mut T,
    initial: f32,
    draw: impl FnOnce(&mut egui::Ui, &mut f32) -> egui::Response,
    apply: impl FnOnce(&mut T, f32),
) {
    // Preview from the starting dimensions, including when reversing a
    // drag after reaching a size limit.
    let id = ui.next_auto_id();
    let drag = ui.data(|data| data.get_temp::<(T, f32)>(id));
    let (original, mut value) = drag.unwrap_or((*target, initial));
    let response = draw(ui, &mut value);
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    // egui 0.37 reports lost focus for two passes. DragValue may submit
    // the cancelled text on the second pass, after the key event is gone.
    let cancel_text = escape && response.lost_focus();
    let cancelled = ui.data_mut(|data| {
        let cancelled = data.remove_temp::<()>(id).is_some();
        if cancel_text {
            data.insert_temp(id, ());
        }
        cancelled
    });
    if drag.is_some() && (!response.dragged() || escape) {
        ui.data_mut(|data| data.remove::<(T, f32)>(id));
    }
    if escape {
        *target = original;
        return;
    }
    if response.dragged() {
        ui.data_mut(|data| data.insert_temp(id, (original, value)));
    }
    if response.changed() && !cancelled {
        *target = original;
        apply(target, value);
    }
}

/// Resize the base profile independently of its local transform.
fn resize(shape: &mut Shape, axis: Option<usize>, factor: f32) {
    if factor == 1.0 || !factor.is_finite() {
        return;
    }
    let uniform = axis.is_none();
    let radial = axis != Some(1);
    let axial = uniform || axis == Some(1);
    // Limit a uniform resize once for the whole profile so a dimension
    // reaching its limit doesn't stretch the remaining dimensions.
    let limit = |smallest: f32, largest: f32| {
        if uniform {
            factor.clamp(MIN_SIZE / smallest, MAX_SIZE / largest)
        } else {
            factor
        }
    };
    let scaled = |value: f32, by: f32| (value * by).clamp(MIN_SIZE, MAX_SIZE);
    let scale_box = |size: &mut Vec3| {
        if let Some(i) = axis {
            size[i] = scaled(size[i], factor);
            1.0
        } else {
            let by = limit(size.min_element(), size.max_element());
            *size = (*size * by).clamp(Vec3::splat(MIN_SIZE), Vec3::splat(MAX_SIZE));
            by
        }
    };
    let scale_cylinder = |radius: &mut f32, height: &mut f32| {
        let by = limit(radius.min(*height), radius.max(*height));
        if radial {
            *radius = scaled(*radius, by);
        }
        if axial {
            *height = scaled(*height, by);
        }
        if uniform { by } else { 1.0 }
    };
    match shape {
        Shape::Sphere { radius } => *radius = scaled(*radius, factor),
        Shape::Spline {
            controls, radius, ..
        } => controls.resize(radius, factor),
        Shape::Box { size, .. } => {
            scale_box(size);
        }
        Shape::RoundedBox { size, rounding, .. }
        | Shape::ChamferedBox {
            size,
            width: rounding,
            ..
        } => {
            let by = scale_box(size);
            *rounding = (*rounding * by).min(size.min_element() * 0.5);
        }
        Shape::Cylinder { radius, height, .. } => {
            scale_cylinder(radius, height);
        }
        Shape::ProfiledCylinder {
            radius,
            height,
            width,
            ..
        } => {
            let by = scale_cylinder(radius, height);
            *width = (*width * by).min(radius.min(*height * 0.5));
        }
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            ..
        } => {
            let radius = bottom_radius.max(*top_radius);
            let by = limit(radius.min(*height), radius.max(*height));
            if radial {
                scale_cylinder_radii(bottom_radius, top_radius, by);
            }
            if axial {
                *height = scaled(*height, by);
            }
        }
        Shape::Capsule { radius, length, .. } => {
            let by = limit(*radius, radius.max(*length));
            if radial {
                *radius = scaled(*radius, by);
            }
            if axial {
                *length = (*length * by).clamp(0.0, MAX_SIZE);
            }
        }
    }
}
