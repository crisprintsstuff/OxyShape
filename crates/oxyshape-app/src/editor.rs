use eframe::egui;
use glam::Vec3;
use oxyshape_core::sdf::{
    BlendProfile, EdgeProfile, Group, MAX_POSITION, MAX_SIZE, MAX_SPLINE_CONTROLS, MIN_SIZE,
    OperandStyle, Operation, Primitive, Shape, SplinePoints,
};
use oxyshape_core::{BAKE_RESOLUTIONS, MirrorPlane, Project, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection(pub usize, pub Option<usize>);

impl Selection {
    /// Shell only modifies the preceding field. Its carrier has no viewport handles.
    pub fn has_geometry(self, project: &Project) -> bool {
        let is_shell = |op| matches!(op, Operation::Shell { .. });
        match project.rows.get(self.0) {
            Some(Row::Shape { primitive, .. }) => !is_shell(primitive.operation),
            Some(Row::Group { group, members, .. }) => {
                !is_shell(group.operation)
                    && self.1.is_none_or(|index| {
                        members
                            .get(index)
                            .is_some_and(|m| !is_shell(m.primitive.operation))
                    })
            }
            None => false,
        }
    }
}

pub enum Item<'a> {
    Shape(
        &'a mut Primitive,
        &'a mut Option<MirrorPlane>,
        &'a mut OperandStyle,
    ),
    Group(
        &'a mut Group,
        &'a mut Option<MirrorPlane>,
        &'a mut OperandStyle,
    ),
}

pub fn item(project: &mut Project, selection: Selection) -> Option<Item<'_>> {
    match (project.rows.get_mut(selection.0)?, selection.1) {
        (
            Row::Shape {
                primitive,
                mirror,
                style,
            },
            None,
        ) => Some(Item::Shape(primitive, mirror, style)),
        (
            Row::Group {
                group,
                mirror,
                style,
                ..
            },
            None,
        ) => Some(Item::Group(group, mirror, style)),
        (Row::Group { members, .. }, Some(index)) => {
            let member = members.get_mut(index)?;
            Some(Item::Shape(
                &mut member.primitive,
                &mut member.mirror,
                &mut member.style,
            ))
        }
        _ => None,
    }
}

fn primitive_name(primitive: &Primitive) -> &'static str {
    if matches!(primitive.operation, Operation::Shell { .. }) {
        "Shell"
    } else {
        shape_name(primitive.shape)
    }
}

fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Sphere { .. } => "Sphere",
        Shape::Spline { .. } => "Spline",
        Shape::Box { .. } => "Box",
        Shape::Cylinder { .. } | Shape::ProfiledCylinder { .. } => "Cylinder",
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
        Shape::ChamferedBox { .. } => "Chamfered box",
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
        Shape::Spline {
            controls: SplinePoints::new(&[
                Vec3::new(-0.81, -0.30, 0.0),
                Vec3::new(-0.34, 0.33, 0.10),
                Vec3::new(0.31, 0.25, 0.28),
                Vec3::new(0.79, -0.32, 0.06),
            ])
            .expect("starter spline controls are valid"),
            radius: 0.18,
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
                    primitive_name(primitive),
                    &mut primitive.enabled,
                );
            }
            Row::Group { group, members, .. } => {
                let label = if matches!(group.operation, Operation::Shell { .. }) {
                    "Shell (group)"
                } else {
                    "Group"
                };
                row_ui(ui, selected, parent, label, &mut group.enabled);
                ui.indent(("members", index), |ui| {
                    for (child, member) in members.iter_mut().enumerate() {
                        row_ui(
                            ui,
                            selected,
                            Selection(index, Some(child)),
                            primitive_name(&member.primitive),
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

pub fn inspector(ui: &mut egui::Ui, mut target: Item<'_>, selected_point: &mut usize) {
    let operation = match &mut target {
        Item::Shape(p, ..) => &mut p.operation,
        Item::Group(g, ..) => &mut g.operation,
    };
    if let Operation::Shell { thickness } = operation {
        ui.heading("Shell");
        scalar(ui, "Wall thickness", thickness, 0.0..=MAX_SIZE);
        ui.label("Hollow the result above this step. Zero keeps it solid. Place a cut below Shell to open the wall.");
        return;
    }
    match target {
        Item::Shape(p, mirror, style) => {
            ui.heading(shape_name(p.shape));
            operation_controls(
                ui,
                &mut p.operation,
                &mut p.blend,
                &mut p.blend_profile,
                style,
            );
            mirror_controls(ui, mirror);
            position(ui, &mut p.center);
            if let Some(degrees) = p.shape.degrees_mut() {
                vector(ui, "Rotation", degrees, -180.0..=180.0, 0.45);
            }
            dimensions(ui, &mut p.shape, selected_point);
        }
        Item::Group(g, mirror, style) => {
            ui.heading("Group");
            operation_controls(
                ui,
                &mut g.operation,
                &mut g.blend,
                &mut g.blend_profile,
                style,
            );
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

fn operation_controls(
    ui: &mut egui::Ui,
    operation: &mut Operation,
    blend: &mut f32,
    profile: &mut BlendProfile,
    style: &mut OperandStyle,
) {
    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            (Operation::Add, "Add"),
            (Operation::Subtract, "Subtract"),
            (Operation::Intersect, "Intersect"),
        ] {
            if ui
                .selectable_label(!style.paint_only && *operation == value, label)
                .clicked()
            {
                *operation = value;
                style.paint_only = false;
            }
        }
        let push = matches!(operation, Operation::Push { .. });
        if ui
            .selectable_label(!style.paint_only && push, "Push")
            .on_hover_text("Subtract this shape or group with extra clearance on all sides.")
            .clicked()
        {
            if !push {
                *operation = Operation::Push { clearance: 0.1 };
            }
            style.paint_only = false;
        }
    });
    ui.horizontal_wrapped(|ui| {
        // Preserve the cap (including zero) when switching between relief modes.
        let amount = if operation.is_relief() {
            operation.relief_amount()
        } else {
            0.1
        };
        for (value, label, hint) in [
            (
                Operation::Emboss { height: amount },
                "Emboss",
                "Raise the preceding surface where this operand overlaps it.",
            ),
            (
                Operation::Engrave { depth: amount },
                "Engrave",
                "Cut into the preceding surface where this operand overlaps it.",
            ),
        ] {
            if ui
                .selectable_label(!style.paint_only && *operation == value, label)
                .on_hover_text(hint)
                .clicked()
            {
                *operation = value;
                style.paint_only = false;
            }
        }
        if ui
            .selectable_label(style.paint_only, "Color only")
            .on_hover_text("Paint the existing surface inside this operand.")
            .clicked()
        {
            style.paint_only = true;
            style.color.get_or_insert([71, 153, 229]);
        }
    });
    if style.paint_only {
        scalar(ui, "Color falloff", blend, 0.0..=MAX_SIZE);
    } else {
        match operation {
            Operation::Emboss { height } => scalar(ui, "Emboss height", height, 0.0..=MAX_SIZE),
            Operation::Engrave { depth } => scalar(ui, "Engrave depth", depth, 0.0..=MAX_SIZE),
            Operation::Push { clearance } => scalar(ui, "Clearance", clearance, 0.0..=f32::MAX),
            _ => {}
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Blend");
            ui.selectable_value(profile, BlendProfile::Smooth, "Smooth");
            ui.selectable_value(profile, BlendProfile::Chamfer, "Chamfer");
            ui.add(
                egui::DragValue::new(blend)
                    .range(0.0..=MAX_SIZE)
                    .speed(0.015)
                    .max_decimals(3),
            )
            .on_hover_text("Blend width in model units. Zero gives a sharp join.");
        });
    }
    ui.horizontal(|ui| {
        let mut custom = style.color.is_some();
        if ui.checkbox(&mut custom, "Color").changed() {
            style.color = custom.then_some([255; 3]);
        }
        if let Some(color) = &mut style.color {
            ui.color_edit_button_srgb(color);
        }
    });
}

fn position(ui: &mut egui::Ui, value: &mut Vec3) {
    vector(ui, "Position", value, -MAX_POSITION..=MAX_POSITION, 0.015);
}

fn dimensions(ui: &mut egui::Ui, shape: &mut Shape, selected_point: &mut usize) {
    let range = MIN_SIZE..=MAX_SIZE;
    match shape {
        Shape::Sphere { radius } => scalar(ui, "Radius", radius, range),
        Shape::Spline {
            controls, radius, ..
        } => {
            scalar(ui, "Sweep radius", radius, range);
            spline_controls(ui, controls, selected_point);
        }
        Shape::Box { size, degrees } => {
            *shape = box_dimensions(ui, *size, *degrees, None);
        }
        Shape::RoundedBox {
            size,
            rounding,
            degrees,
        } => {
            *shape = box_dimensions(ui, *size, *degrees, Some((EdgeProfile::Fillet, *rounding)));
        }
        Shape::ChamferedBox {
            size,
            width,
            degrees,
        } => {
            *shape = box_dimensions(ui, *size, *degrees, Some((EdgeProfile::Chamfer, *width)));
        }
        Shape::Cylinder {
            radius,
            height,
            degrees,
        } => {
            *shape = cylinder_dimensions(ui, *radius, *radius, *height, *degrees, None);
        }
        Shape::ProfiledCylinder {
            radius,
            height,
            profile,
            width,
            degrees,
        } => {
            *shape = cylinder_dimensions(
                ui,
                *radius,
                *radius,
                *height,
                *degrees,
                Some((*profile, *width)),
            );
        }
        Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            degrees,
        } => {
            *shape = cylinder_dimensions(ui, *bottom_radius, *top_radius, *height, *degrees, None);
        }
        Shape::Capsule { radius, length, .. } => {
            scalar(ui, "Radius", radius, range);
            scalar(ui, "Length", length, 0.0..=MAX_SIZE);
        }
    }
}

fn spline_controls(ui: &mut egui::Ui, controls: &mut SplinePoints, selected: &mut usize) {
    let len = controls.as_slice().len();
    *selected = (*selected).min(len - 1);
    ui.label("Control points");
    ui.horizontal_wrapped(|ui| {
        for index in 0..len {
            ui.selectable_value(selected, index, (index + 1).to_string());
        }
    });
    ui.push_id(("spline control", *selected), |ui| {
        vector(
            ui,
            "Local position",
            &mut controls.as_mut_slice()[*selected],
            -MAX_SIZE..=MAX_SIZE,
            0.01,
        );
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(len < MAX_SPLINE_CONTROLS, egui::Button::new("Insert point"))
            .clicked()
        {
            let points = controls.as_slice();
            let current = points[*selected];
            let point = points.get(*selected + 1).map_or_else(
                || current + (current - points[*selected - 1]) * 0.5,
                |next| current.midpoint(*next),
            );
            let limit = Vec3::splat(MAX_SIZE);
            if controls.insert(*selected + 1, point.clamp(-limit, limit)) {
                *selected += 1;
            }
        }
        if ui
            .add_enabled(len > 2, egui::Button::new("Remove point"))
            .clicked()
            && controls.remove(*selected)
        {
            *selected = (*selected).min(controls.as_slice().len() - 1);
        }
    });
}

fn box_dimensions(
    ui: &mut egui::Ui,
    mut size: Vec3,
    degrees: Vec3,
    edge: Option<(EdgeProfile, f32)>,
) -> Shape {
    vector(ui, "Size", &mut size, MIN_SIZE..=MAX_SIZE, 0.015);
    match edge_dimensions(ui, edge, size.min_element() * 0.5) {
        None => Shape::Box { size, degrees },
        Some((EdgeProfile::Fillet, rounding)) => Shape::RoundedBox {
            size,
            rounding,
            degrees,
        },
        Some((EdgeProfile::Chamfer, width)) => Shape::ChamferedBox {
            size,
            width,
            degrees,
        },
    }
}

fn cylinder_dimensions(
    ui: &mut egui::Ui,
    mut bottom_radius: f32,
    mut top_radius: f32,
    mut height: f32,
    degrees: Vec3,
    edge: Option<(EdgeProfile, f32)>,
) -> Shape {
    if edge.is_some() {
        scalar(ui, "Radius", &mut bottom_radius, MIN_SIZE..=MAX_SIZE);
        top_radius = bottom_radius;
    } else {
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
    }
    scalar(ui, "Height", &mut height, MIN_SIZE..=MAX_SIZE);
    if bottom_radius != top_radius {
        ui.add_enabled_ui(false, |ui| edge_dimensions(ui, None, 0.0))
            .response
            .on_disabled_hover_text("Equalize the top and bottom radii to edit the rims.");
        return Shape::TaperedCylinder {
            bottom_radius,
            top_radius,
            height,
            degrees,
        };
    }

    let radius = bottom_radius;
    match edge_dimensions(ui, edge, radius.min(height * 0.5)) {
        None => Shape::Cylinder {
            radius,
            height,
            degrees,
        },
        Some((profile, width)) => Shape::ProfiledCylinder {
            radius,
            height,
            profile,
            width,
            degrees,
        },
    }
}

fn edge_dimensions(
    ui: &mut egui::Ui,
    edge: Option<(EdgeProfile, f32)>,
    limit: f32,
) -> Option<(EdgeProfile, f32)> {
    let mut mode = edge.map(|(profile, _)| profile);
    ui.horizontal(|ui| {
        ui.label("Edges");
        ui.selectable_value(&mut mode, None, "Sharp");
        ui.selectable_value(&mut mode, Some(EdgeProfile::Fillet), "Fillet");
        ui.selectable_value(&mut mode, Some(EdgeProfile::Chamfer), "Chamfer");
    });
    let profile = mode?;
    let mut width = edge.map_or(limit * 0.24, |(_, width)| width.min(limit));
    let label = match profile {
        EdgeProfile::Fillet => "Fillet radius",
        EdgeProfile::Chamfer => "Chamfer width",
    };
    scalar(ui, label, &mut width, 0.0..=limit);
    Some((profile, width))
}

fn scalar(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                // Commit typed values once so Undo skips partial numbers.
                .update_while_editing(false)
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
