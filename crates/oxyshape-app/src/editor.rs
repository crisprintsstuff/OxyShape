use eframe::egui;
use glam::Vec3;
use oxyshape_core::sdf::{Group, MAX_POSITION, MAX_SIZE, MIN_SIZE, Operation, Primitive, Shape};
use oxyshape_core::{BAKE_RESOLUTIONS, MirrorPlane, Project, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection(pub usize, pub Option<usize>);

pub enum Item<'a> {
    Shape(&'a mut Primitive, &'a mut Option<MirrorPlane>),
    Group(&'a mut Group, &'a mut Option<MirrorPlane>),
}

pub fn item(project: &mut Project, selection: Selection) -> Option<Item<'_>> {
    match (project.rows.get_mut(selection.0)?, selection.1) {
        (Row::Shape { primitive, mirror }, None) => Some(Item::Shape(primitive, mirror)),
        (Row::Group { group, mirror, .. }, None) => Some(Item::Group(group, mirror)),
        (Row::Group { members, .. }, Some(index)) => {
            let member = members.get_mut(index)?;
            Some(Item::Shape(&mut member.primitive, &mut member.mirror))
        }
        _ => None,
    }
}

fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Sphere { .. } => "Sphere",
        Shape::Box { .. } => "Box",
        Shape::Cylinder { .. } => "Cylinder",
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            ..
        } => {
            if bottom_radius == 0.0 || top_radius == 0.0 {
                "Cone"
            } else {
                "Tapered cylinder"
            }
        }
        Shape::Capsule { .. } => "Capsule",
        Shape::RoundedBox { .. } => "Rounded box",
    }
}

pub fn shape_menu(ui: &mut egui::Ui) -> Option<Shape> {
    let degrees = Vec3::ZERO;
    let shapes = [
        Shape::Sphere { radius: 0.50 },
        Shape::Box {
            size: Vec3::ONE,
            degrees,
        },
        Shape::Cylinder {
            radius: 0.45,
            height: 1.20,
            degrees,
        },
        Shape::Capsule {
            radius: 0.30,
            length: 0.75,
            degrees,
        },
        Shape::RoundedBox {
            size: Vec3::ONE,
            rounding: 0.15,
            degrees,
        },
    ];
    shapes
        .into_iter()
        .find(|&shape| ui.button(shape_name(shape)).clicked())
}

pub fn stack_list(ui: &mut egui::Ui, project: &mut Project, selected: &mut Option<Selection>) {
    if project.rows.is_empty() {
        ui.label("Add a shape to begin.");
    }
    for (index, row) in project.rows.iter_mut().enumerate() {
        let parent = Selection(index, None);
        match row {
            Row::Shape { primitive, .. } => {
                row_ui(
                    ui,
                    selected,
                    parent,
                    shape_name(primitive.shape),
                    &mut primitive.enabled,
                );
            }
            Row::Group { group, members, .. } => {
                row_ui(ui, selected, parent, "Group", &mut group.enabled);
                ui.indent(("members", index), |ui| {
                    for (child, member) in members.iter_mut().enumerate() {
                        row_ui(
                            ui,
                            selected,
                            Selection(index, Some(child)),
                            shape_name(member.primitive.shape),
                            &mut member.primitive.enabled,
                        );
                    }
                });
            }
        }
    }
}

fn row_ui(
    ui: &mut egui::Ui,
    selected: &mut Option<Selection>,
    id: Selection,
    name: &str,
    enabled: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.checkbox(enabled, "")
            .on_hover_text(format!("Enable {name}"));
        if ui.selectable_label(*selected == Some(id), name).clicked() {
            *selected = Some(id);
        }
    });
}

pub fn reorder(project: &mut Project, selection: Selection, direction: isize) -> Option<Selection> {
    let Selection(row, child) = selection;
    if let Some(index) = child {
        let Row::Group { members, .. } = project.rows.get_mut(row)? else {
            return None;
        };
        let to = index
            .checked_add_signed(direction)
            .filter(|&to| to < members.len())?;
        members.swap(index, to);
        Some(Selection(row, Some(to)))
    } else {
        let to = row
            .checked_add_signed(direction)
            .filter(|&to| to < project.rows.len())?;
        project.rows.swap(row, to);
        Some(Selection(to, None))
    }
}

pub fn remove(project: &mut Project, selected: Selection) -> Option<Selection> {
    let Selection(row, child) = selected;
    if let Some(index) = child
        && let Row::Group { members, .. } = &mut project.rows[row]
        && members.len() > 1
    {
        members.remove(index);
        return Some(Selection(row, Some(index.min(members.len() - 1))));
    }
    project.rows.remove(row);
    (!project.rows.is_empty()).then(|| Selection(row.min(project.rows.len() - 1), None))
}

pub fn inspector(ui: &mut egui::Ui, target: Item<'_>) {
    match target {
        Item::Shape(p, mirror) => {
            ui.heading(shape_name(p.shape));
            boolean(ui, &mut p.operation, &mut p.blend);
            mirror_controls(ui, mirror);
            position(ui, &mut p.center);
            if let Some(degrees) = p.shape.degrees_mut() {
                vector(ui, "Rotation", degrees, -180.0..=180.0, 0.45);
            }
            dimensions(ui, &mut p.shape);
        }
        Item::Group(g, mirror) => {
            ui.heading("Group");
            boolean(ui, &mut g.operation, &mut g.blend);
            mirror_controls(ui, mirror);
            position(ui, &mut g.center);
            vector(ui, "Rotation", &mut g.degrees, -180.0..=180.0, 0.45);
            scalar(ui, "Scale", &mut g.scale, Group::SCALE_RANGE);
        }
    }
}

fn mirror_controls(ui: &mut egui::Ui, mirror: &mut Option<MirrorPlane>) {
    ui.horizontal(|ui| {
        ui.label("Mirror")
            .on_hover_text("Reflect this operand across a world plane through the origin.");
        for (label, plane) in [
            ("Off", None),
            ("X", Some(MirrorPlane::X)),
            ("Y", Some(MirrorPlane::Y)),
            ("Z", Some(MirrorPlane::Z)),
        ] {
            let label_text = match plane {
                None => "Disable symmetry".to_owned(),
                Some(_) => format!("Mirror across world {label} = 0"),
            };
            ui.selectable_value(mirror, plane, label)
                .on_hover_text(label_text);
        }
    });
}

fn boolean(ui: &mut egui::Ui, operation: &mut Operation, blend: &mut f32) {
    ui.horizontal(|ui| {
        ui.selectable_value(operation, Operation::Add, "Add");
        ui.selectable_value(operation, Operation::Subtract, "Subtract");
        ui.selectable_value(operation, Operation::Intersect, "Intersect");
    });
    scalar(ui, "Blend", blend, 0.0..=MAX_SIZE);
}

fn position(ui: &mut egui::Ui, value: &mut Vec3) {
    vector(ui, "Position", value, -MAX_POSITION..=MAX_POSITION, 0.015);
}

fn dimensions(ui: &mut egui::Ui, shape: &mut Shape) {
    let range = MIN_SIZE..=MAX_SIZE;
    match shape {
        Shape::Sphere { radius } => scalar(ui, "Radius", radius, range),
        Shape::Box { size, .. } => vector(ui, "Size", size, range, 0.015),
        Shape::RoundedBox { size, rounding, .. } => {
            vector(ui, "Size", size, range, 0.015);
            *rounding = rounding.min(size.min_element() * 0.5);
            scalar(ui, "Rounding", rounding, 0.0..=size.min_element() * 0.5);
        }
        Shape::Cylinder {
            radius,
            height,
            degrees,
        } => {
            *shape = cylinder_dimensions(ui, *radius, *radius, *height, *degrees);
        }
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            degrees,
        } => {
            *shape = cylinder_dimensions(ui, *bottom_radius, *top_radius, *height, *degrees);
        }
        Shape::Capsule { radius, length, .. } => {
            scalar(ui, "Radius", radius, range);
            scalar(ui, "Length", length, 0.0..=MAX_SIZE);
        }
    }
}

fn cylinder_dimensions(
    ui: &mut egui::Ui,
    mut bottom_radius: f32,
    mut top_radius: f32,
    mut height: f32,
    degrees: Vec3,
) -> Shape {
    // One end may narrow to a point. Keep enough radius at the other
    // end to enclose a volume.
    let min_for = |other| if other < MIN_SIZE { MIN_SIZE } else { 0.0 };
    let bottom_min = min_for(top_radius);
    scalar(
        ui,
        "Bottom radius",
        &mut bottom_radius,
        bottom_min..=MAX_SIZE,
    );
    let top_min = min_for(bottom_radius);
    scalar(ui, "Top radius", &mut top_radius, top_min..=MAX_SIZE);
    scalar(ui, "Height", &mut height, MIN_SIZE..=MAX_SIZE);
    if bottom_radius == top_radius {
        Shape::Cylinder {
            radius: bottom_radius,
            height,
            degrees,
        }
    } else {
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            degrees,
        }
    }
}

fn scalar(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .range(range)
                .speed(0.015)
                .max_decimals(3),
        );
    });
}

fn vector(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Vec3,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
) {
    ui.label(label);
    ui.horizontal(|ui| {
        let width = (ui.available_width() / 3.0 - ui.spacing().item_spacing.x).max(20.0);
        for (index, axis) in ["X ", "Y ", "Z "].into_iter().enumerate() {
            ui.add_sized(
                [width, 20.0],
                egui::DragValue::new(&mut value[index])
                    .range(range.clone())
                    .prefix(axis)
                    .speed(speed)
                    .max_decimals(3),
            );
        }
    });
}

pub fn bake_settings(ui: &mut egui::Ui, project: &mut Project) {
    ui.horizontal(|ui| {
        ui.label("Resolution");
        egui::ComboBox::from_id_salt("bake resolution")
            .selected_text(project.bake_resolution.to_string())
            .show_ui(ui, |ui| {
                for resolution in BAKE_RESOLUTIONS {
                    ui.selectable_value(
                        &mut project.bake_resolution,
                        resolution,
                        resolution.to_string(),
                    );
                }
            });
    });
    ui.checkbox(&mut project.adaptive_detail, "Adaptive detail");
}
