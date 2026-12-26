use eframe::egui;
use glam::Vec3;
use oxyshape_core::sdf::{
    BlendProfile, EdgeProfile, Group, MAX_POSITION, MAX_SIZE, MAX_SPLINE_CONTROLS, MIN_SIZE,
    OperandStyle, Operation, Primitive, ReliefEdge, Shape, SplinePoints,
};
use oxyshape_core::{BAKE_RESOLUTIONS, MirrorPlane, Project, Row};

pub use oxyshape_core::RowPath as Selection;
use oxyshape_core::sdf::GroupTransform;
pub enum Item<'a> {
    Shape(
        &'a mut Primitive,
        &'a mut Option<MirrorPlane>,
        &'a mut OperandStyle,
        Option<GroupTransform>,
    ),
    Group(
        &'a mut Group,
        &'a mut Option<MirrorPlane>,
        &'a mut OperandStyle,
        Option<GroupTransform>,
    ),
}

pub fn item(project: &mut Project, selection: Selection) -> Option<Item<'_>> {
    let parent = selection.parent().map(|_| selection.transform(project));
    Some(match selection.get_mut(project)? {
        Row::Shape {
            primitive,
            mirror,
            style,
            ..
        } => Item::Shape(primitive, mirror, style, parent),
        Row::Group {
            group,
            mirror,
            style,
            ..
        } => Item::Group(group, mirror, style, parent),
    })
}

pub(super) fn primitive_name(primitive: &Primitive) -> &'static str {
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

pub fn remove(
    project: &mut Project,
    groups: &mut crate::stack::Groups,
    selected: Selection,
) -> Option<Selection> {
    let mut id = selected;
    while let Some(parent) = id.parent() {
        if id.siblings(project)?.len() > 1 {
            break;
        }
        id = parent;
    }
    groups.remove(project, id);
    let rows = id.siblings_mut(project)?;
    rows.remove(id.index());
    (!rows.is_empty()).then(|| id.sibling(id.index().min(rows.len() - 1)))
}

pub fn inspector(
    ui: &mut egui::Ui,
    mut target: Item<'_>,
    selected_point: &mut usize,
    copy_limit: u8,
) {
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
        Item::Shape(p, mirror, style, parent) => {
            ui.heading(shape_name(p.shape));
            operation_controls(
                ui,
                &mut p.operation,
                &mut p.blend,
                &mut p.blend_profile,
                &mut p.relief_edge,
                style,
            );
            crate::symmetry::controls(
                ui,
                mirror,
                &mut p.symmetry,
                &mut p.center,
                parent,
                copy_limit,
            );
            position(ui, &mut p.center);
            if let Some(degrees) = p.shape.degrees_mut() {
                vector(ui, "Rotation", degrees, -180.0..=180.0, 0.45);
            }
            crate::scale::controls(ui, p);
            dimensions(ui, &mut p.shape, selected_point);
        }
        Item::Group(g, mirror, style, parent) => {
            ui.heading("Group");
            operation_controls(
                ui,
                &mut g.operation,
                &mut g.blend,
                &mut g.blend_profile,
                &mut g.relief_edge,
                style,
            );
            crate::symmetry::controls(
                ui,
                mirror,
                &mut g.symmetry,
                &mut g.center,
                parent,
                copy_limit,
            );
            position(ui, &mut g.center);
            vector(ui, "Rotation", &mut g.degrees, -180.0..=180.0, 0.45);
            crate::scale::group_control(ui, &mut g.scale);
        }
    }
}

fn operation_controls(
    ui: &mut egui::Ui,
    operation: &mut Operation,
    blend: &mut f32,
    profile: &mut BlendProfile,
    edge: &mut Option<ReliefEdge>,
    style: &mut OperandStyle,
) {
    let previous = *operation;
    // Switching between an empty socket and an insert keeps the distance,
    // including zero. Unrelated operations start with the usual clearance.
    let gap = match *operation {
        Operation::Push { clearance } => clearance,
        Operation::RetainedPush { gap } => gap,
        _ => 0.1,
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = 4.0;
        ui.spacing_mut().item_spacing.x = 4.0;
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
        let clearance_cut = Operation::Push { clearance: gap };
        if ui
            .selectable_label(!style.paint_only && *operation == clearance_cut, "Clearance cut")
            .on_hover_text(
                "Cut an empty socket with extra space around this shape or group. Called Push in alpha.1 and alpha.2.",
            )
            .clicked()
        {
            *operation = clearance_cut;
            style.paint_only = false;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = 4.0;
        ui.spacing_mut().item_spacing.x = 4.0;
        // Preserve the cap (including zero) when switching between relief modes.
        let amount = if operation.is_relief() {
            operation.relief_amount()
        } else {
            0.1
        };
        for (value, label, hint) in [
            (
                Operation::RetainedPush { gap },
                "Push",
                "Keep this insert and cut a gap around it. Blend shapes the socket rim. Zero gap joins the solids.",
            ),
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
    if *operation != previous && !operation.is_relief() {
        *edge = None;
    }
    if style.paint_only {
        scalar(ui, "Color falloff", blend, 0.0..=MAX_SIZE);
    } else {
        match operation {
            Operation::Emboss { height } => scalar(ui, "Emboss height", height, 0.0..=MAX_SIZE),
            Operation::Engrave { depth } => scalar(ui, "Engrave depth", depth, 0.0..=MAX_SIZE),
            Operation::RetainedPush { gap } => scalar(ui, "Gap", gap, 0.0..=f32::MAX),
            Operation::Push { clearance } => scalar(ui, "Clearance", clearance, 0.0..=f32::MAX),
            _ => {}
        }
        match *operation {
            Operation::RetainedPush { gap: 0.0 } => {
                ui.weak("Zero gap joins the solids without a blend.");
            }
            Operation::Emboss { height } => {
                blend_controls(ui, "Base", blend, profile);
                relief_controls(ui, "Top edge", height, edge);
            }
            Operation::Engrave { depth } => {
                blend_controls(ui, "Rim", blend, profile);
                relief_controls(ui, "Floor edge", depth, edge);
            }
            _ => blend_controls(ui, "Blend", blend, profile),
        }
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

fn blend_controls(ui: &mut egui::Ui, label: &str, width: &mut f32, profile: &mut BlendProfile) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.selectable_value(profile, BlendProfile::Smooth, "Smooth");
        ui.selectable_value(profile, BlendProfile::Chamfer, "Chamfer");
        ui.add(
            egui::DragValue::new(width)
                .range(0.0..=MAX_SIZE)
                .speed(0.015)
                .max_decimals(3),
        )
        .on_hover_text("Width in model units. Zero gives a sharp edge.");
    });
}

fn relief_controls(ui: &mut egui::Ui, label: &str, amount: f32, edge: &mut Option<ReliefEdge>) {
    let mut enabled = edge.is_some();
    if ui
        .checkbox(&mut enabled, label)
        .on_hover_text("Off keeps this edge sharp. The height or depth limits the effective width.")
        .changed()
    {
        *edge = enabled.then_some(ReliefEdge {
            width: amount * 0.25,
            profile: BlendProfile::Smooth,
        });
    }
    if let Some(edge) = edge {
        blend_controls(ui, "Width", &mut edge.width, &mut edge.profile);
        if edge.width > amount {
            ui.weak(format!("Effective width {amount:.3}"));
        }
    }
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
            spline_controls(ui, controls, radius, selected_point);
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

fn spline_controls(
    ui: &mut egui::Ui,
    controls: &mut SplinePoints,
    radius: &mut f32,
    selected: &mut usize,
) {
    let len = controls.as_slice().len();
    *selected = (*selected).min(len - 1);
    if controls.radii().is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Per-point radii");
            if ui
                .button("Make uniform")
                .on_hover_text("Use the selected point’s radius for the entire spline.")
                .clicked()
            {
                crate::spline::make_uniform(controls, radius, *selected);
            }
        });
    } else {
        scalar(ui, "Sweep radius", radius, MIN_SIZE..=MAX_SIZE);
    }
    ui.label(format!("Control point {} of {len}", *selected + 1));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for index in 0..len {
            ui.selectable_value(selected, index, (index + 1).to_string())
                .on_hover_text(format!("Press {} to select this point.", index + 1));
        }
    });
    ui.push_id(("spline control", *selected), |ui| {
        let current = controls.radius_at(*selected, *radius).unwrap();
        let mut value = current;
        scalar(ui, "Point radius", &mut value, MIN_SIZE..=MAX_SIZE);
        if value != current {
            controls.set_radius(*selected, value, *radius);
        }
        vector(
            ui,
            "Local position",
            &mut controls.as_mut_slice()[*selected],
            -MAX_SIZE..=MAX_SIZE,
            0.01,
        );
    });
    ui.horizontal_wrapped(|ui| {
        let extend = *selected + 1 == len;
        let label = if extend {
            "Extend spline"
        } else {
            "Insert point"
        };
        let insertion = crate::spline::Insertion::after(controls, *radius, *selected);
        if ui
            .add_enabled(insertion.is_some(), egui::Button::new(label))
            .on_disabled_hover_text(if len == MAX_SPLINE_CONTROLS {
                "A spline can have up to eight points."
            } else {
                "Move the points apart or away from the size limit first."
            })
            .on_hover_text(if extend {
                "Continue in the direction of the last segment."
            } else {
                "Insert halfway along the curve to the next point."
            })
            .clicked()
            && let Some(insert) = insertion
        {
            insert.apply(controls, *radius, selected);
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

pub fn boolean_colors(ui: &mut egui::Ui, project: &mut Project) {
    use oxyshape_core::sdf::ColorBlendMode::{Continuous, Legacy};
    ui.horizontal_wrapped(|ui| {
        ui.label("Color blending").on_hover_text(
            "Controls how colors meet across smooth and chamfer joins throughout the stack. Geometry and color-only masks stay the same.",
        );
        ui.selectable_value(&mut project.color_blend_mode, Legacy, "Legacy")
            .on_hover_text("Use the original weights, including a 50/50 mix across chamfers.");
        ui.selectable_value(&mut project.color_blend_mode, Continuous, "Continuous")
            .on_hover_text("Ease colors across the full blend. Requires OxyShape v24 and OxyBrush SDFM v32 files.");
    });
}

pub fn smoothing(ui: &mut egui::Ui, project: &mut Project) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Smoothing").on_hover_text(
            "Relax the mesh after baking. Turn on Baked preview to check edges and small details.",
        );
        for passes in 0..=oxyshape_core::sdf::BakeOptions::MAX_SMOOTH_PASSES {
            let label = match passes {
                0 => "Off".into(),
                n => n.to_string(),
            };
            let hint = match passes {
                0 => "Keep the original contour".to_owned(),
                1 => "1 smoothing pass".to_owned(),
                n => format!("{n} smoothing passes"),
            };
            ui.selectable_value(&mut project.smooth_passes, passes, label)
                .on_hover_text(hint);
        }
    });
}

pub(super) fn vector(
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
                    .update_while_editing(false)
                    .range(range.clone())
                    .prefix(axis)
                    .speed(speed)
                    .max_decimals(3),
            );
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BakePreset {
    name: &'static str,
    resolution: u32,
    adaptive: bool,
}

impl BakePreset {
    const ALL: [Self; 4] = [
        Self {
            name: "Draft",
            resolution: 64,
            adaptive: true,
        },
        Self {
            name: "Standard",
            resolution: 128,
            adaptive: false,
        },
        Self {
            name: "High",
            resolution: 256,
            adaptive: false,
        },
        Self {
            name: "Ultra",
            resolution: 512,
            adaptive: false,
        },
    ];

    fn current(project: &Project) -> Option<Self> {
        Self::ALL.into_iter().find(|p| {
            (p.resolution, p.adaptive) == (project.bake_resolution, project.adaptive_detail)
        })
    }

    fn apply(self, project: &mut Project) {
        project.bake_resolution = self.resolution;
        project.adaptive_detail = self.adaptive;
    }
}

pub fn bake_settings(ui: &mut egui::Ui, project: &mut Project) {
    // Derive the label from the recipe, including after undo or editable import.
    let current = BakePreset::current(project);
    egui::Grid::new("bake settings").show(ui, |ui| {
        ui.label("Quality");
        egui::ComboBox::from_id_salt("bake quality")
            .selected_text(current.map_or("Custom", |p| p.name))
            .show_ui(ui, |ui| {
                for preset in BakePreset::ALL {
                    let detail = if preset.adaptive { " · Adaptive" } else { "" };
                    let label = format!("{} · {}{detail}", preset.name, preset.resolution);
                    if ui
                        .selectable_label(current == Some(preset), label)
                        .clicked()
                    {
                        preset.apply(project);
                    }
                }
            })
            .response
            .on_hover_text("Choose a preset or adjust resolution and adaptive detail below.");
        ui.end_row();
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
        ui.end_row();
    });
    ui.checkbox(&mut project.adaptive_detail, "Adaptive detail")
        .on_hover_text(
            "Use larger triangles on smooth areas and keep fine detail near volume strokes.",
        );
    if project.bake_resolution > oxyshape_core::sdf::MAX_RESOLUTION {
        ui.weak(format!(
            "For editable .oxb export, use {} or lower.",
            oxyshape_core::sdf::MAX_RESOLUTION
        ));
    }
}

#[cfg(test)]
mod bake_tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn quality_tracks_the_recipe_and_each_preset_is_one_edit() {
        let original = Project::default();
        assert_eq!(BakePreset::current(&original).unwrap().name, "Standard");
        let mut session = Session::new(original.clone(), None, "Test".into(), false);
        for (preset, expected) in
            BakePreset::ALL
                .into_iter()
                .zip([(64, true), (128, false), (256, false), (512, false)])
        {
            let before = session.current.clone();
            preset.apply(&mut session.current.project);
            let p = &session.current.project;
            assert_eq!((p.bake_resolution, p.adaptive_detail), expected);
            assert_eq!(BakePreset::current(p), Some(preset));
            assert_eq!(original.rows, p.rows);
            assert!(p.valid());
            session.record(before.clone());
            assert!(session.undo());
            assert_eq!(session.current.project, before.project);
            assert!(session.redo());
            assert_eq!(BakePreset::current(&session.current.project), Some(preset));
        }
    }

    #[test]
    fn custom_settings_survive_inspection_and_selecting_the_current_preset_is_a_noop() {
        let mut session = Session::new(Project::default(), None, "Test".into(), false);
        let before = session.current.clone();
        BakePreset::current(&before.project)
            .unwrap()
            .apply(&mut session.current.project);
        session.record(before);
        assert!(!session.dirty() && !session.can_undo());
        for (resolution, adaptive) in [(48, true), (64, false), (128, true), (384, false)] {
            let project = Project {
                bake_resolution: resolution,
                adaptive_detail: adaptive,
                ..Project::default()
            };
            assert_eq!(BakePreset::current(&project), None);
        }
    }
}
