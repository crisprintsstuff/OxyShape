use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use oxy_doc::{Piece, Scene, sdf::SdfModel};
use oxy_io::bridge;
use oxy_mesh::sdf::{BlendProfile, ColorBlendMode, OperandSymmetry, Operation, Shape, Stack};
use serde::{Deserialize, Serialize};

use crate::{MeshBase, Project, Recipe, Row, VolumeStrokes, with_legacy_mirror};

const BASE_VERSION: u32 = 1;
const MIRROR_VERSION: u32 = 2;
const TAPER_VERSION: u32 = 3;
const EDGE_PROFILE_VERSION: u32 = 4;
const CHAMFER_BLEND_VERSION: u32 = 5;
const SPLINE_VERSION: u32 = 6;
const COLOR_VERSION: u32 = 7;
const RELIEF_VERSION: u32 = 8;
const PUSH_VERSION: u32 = 9;
const SHELL_VERSION: u32 = 10;
const LOCAL_SCALE_VERSION: u32 = 11;
const RETAINED_PUSH_VERSION: u32 = 12;
const SPLINE_RADII_VERSION: u32 = 13;
const SYMMETRY_VERSION: u32 = 14;
const MESH_SOURCE_VERSION: u32 = 15;
const VOLUME_STROKE_VERSION: u32 = 16;
const ARRAY_VERSION: u32 = 17;
const LARGE_STACK_VERSION: u32 = 18;
const REFERENCE_VERSION: u32 = 19;
const NAME_VERSION: u32 = 20;
const NESTED_VERSION: u32 = 21;
const RELIEF_EDGE_VERSION: u32 = 22;
const SMOOTHING_VERSION: u32 = 23;
const COLOR_BLEND_VERSION: u32 = 24;
const MAX_FILE_BYTES: u64 = MAX_SOURCE_BYTES + crate::reference::PNG_BUDGET as u64 / 3 * 4 + 4096;
const LEGACY_SLOTS: usize = 16;
// Compact JSON for up to 250k positions and 250k indexed triangles.
const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PROJECT_BYTES: u64 = 128 * 1024;
const MAX_LARGE_PROJECT_BYTES: u64 = 4 * MAX_PROJECT_BYTES;

fn file_limit(project: &Project) -> u64 {
    let base = if project.requires_sampling() {
        MAX_SOURCE_BYTES
    } else if project.shape_count() > LEGACY_SLOTS {
        MAX_LARGE_PROJECT_BYTES
    } else {
        MAX_PROJECT_BYTES
    };
    // Retain the existing model allowance. Only the actual base64 payload
    // and a small amount of per-view metadata increase the limit.
    base + project
        .references
        .values()
        .map(|r| r.image.bytes().div_ceil(3) as u64 * 4 + 512)
        .sum::<u64>()
}

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    version: u32,
    project: Project,
}

pub fn open_project(path: &Path) -> Result<Project, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("The OxyShape file exceeds the project size limit.".into());
    }
    let header: VersionHeader =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if (bytes.len() as u64 > MAX_PROJECT_BYTES && header.version < MESH_SOURCE_VERSION)
        || (bytes.len() as u64 > MAX_SOURCE_BYTES && header.version < REFERENCE_VERSION)
    {
        return Err("The OxyShape file exceeds the project size limit.".into());
    }
    if !(BASE_VERSION..=COLOR_BLEND_VERSION).contains(&header.version) {
        return Err(format!(
            "OxyShape project version {} is unsupported.",
            header.version
        ));
    }
    let file: ProjectFile = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if file.version == MESH_SOURCE_VERSION && file.project.source.is_none() {
        return Err("Missing converted mesh source in version 15 project.".into());
    }
    if file.version == VOLUME_STROKE_VERSION && file.project.brush_strokes.is_empty() {
        return Err("Missing volume strokes in version 16 project.".into());
    }
    if file.version == ARRAY_VERSION && !file.project.has_arrays() {
        return Err("Missing linear array in version 17 project.".into());
    }
    if file.version == LARGE_STACK_VERSION && file.project.shape_count() <= LEGACY_SLOTS {
        return Err("Version 18 requires more than 16 shape slots.".into());
    }
    if file.version == REFERENCE_VERSION && file.project.references.is_empty() {
        return Err("Version 19 requires a reference image.".into());
    }
    if file.version == COLOR_BLEND_VERSION
        && file.project.color_blend_mode != ColorBlendMode::Continuous
    {
        return Err("Version 24 requires continuous Boolean colors.".into());
    }
    if file.version == SMOOTHING_VERSION && file.project.smooth_passes == 0 {
        return Err("Version 23 requires mesh smoothing.".into());
    }
    if file.version == RELIEF_EDGE_VERSION && !file.project.rows.iter().any(has_relief_edge) {
        return Err("Version 22 requires a top or floor edge setting.".into());
    }
    if file.version == NESTED_VERSION && !file.project.nested() {
        return Err("Version 21 requires a nested group.".into());
    }
    if file.version == NAME_VERSION && !file.project.has_names() {
        return Err("Version 20 requires a custom stack name.".into());
    }
    if bytes.len() as u64 > file_limit(&file.project) {
        return Err("The OxyShape file exceeds the project size limit.".into());
    }
    validate(&file.project)?;
    let required = project_version(&file.project);
    if file.version < required {
        return Err(format!(
            "This recipe requires OxyShape project version {required}."
        ));
    }
    Ok(file.project)
}

fn has_relief_edge(row: &Row) -> bool {
    match row {
        Row::Shape { primitive, .. } => primitive.relief_edge.is_some(),
        Row::Group { group, members, .. } => {
            group.relief_edge.is_some() || members.iter().any(has_relief_edge)
        }
    }
}

fn project_version(project: &Project) -> u32 {
    if project.color_blend_mode == ColorBlendMode::Continuous {
        return COLOR_BLEND_VERSION;
    }
    if project.smooth_passes > 0 {
        return SMOOTHING_VERSION;
    }
    if project.rows.iter().any(has_relief_edge) {
        return RELIEF_EDGE_VERSION;
    }
    if project.nested() {
        return NESTED_VERSION;
    }
    if project.has_names() {
        return NAME_VERSION;
    }
    if !project.references.is_empty() {
        return REFERENCE_VERSION;
    }
    if project.shape_count() > LEGACY_SLOTS {
        return LARGE_STACK_VERSION;
    }
    if project.has_arrays() {
        return ARRAY_VERSION;
    }
    if !project.brush_strokes.is_empty() {
        return VOLUME_STROKE_VERSION;
    }
    if project.source.is_some() {
        return MESH_SOURCE_VERSION;
    }
    let recipe = project.recipe();
    if recipe
        .primitives
        .iter()
        .any(|p| p.symmetry != OperandSymmetry::None)
        || recipe
            .groups
            .iter()
            .any(|g| g.symmetry != OperandSymmetry::None)
    {
        return SYMMETRY_VERSION;
    }
    if recipe
        .primitives
        .iter()
        .any(|p| matches!(p.shape, Shape::Spline { controls, .. } if controls.radii().is_some()))
    {
        return SPLINE_RADII_VERSION;
    }
    let scale_version = recipe
        .primitives
        .iter()
        .any(|p| p.local_scale != glam::Vec3::ONE)
        .then_some(LOCAL_SCALE_VERSION);
    let operation_version = recipe
        .primitives
        .iter()
        .map(|p| p.operation)
        .chain(recipe.groups.iter().map(|g| g.operation))
        .filter_map(|operation| match operation {
            Operation::RetainedPush { .. } => Some(RETAINED_PUSH_VERSION),
            Operation::Shell { .. } => Some(SHELL_VERSION),
            Operation::Push { .. } => Some(PUSH_VERSION),
            Operation::Emboss { .. } | Operation::Engrave { .. } => Some(RELIEF_VERSION),
            Operation::Add | Operation::Subtract | Operation::Intersect => None,
        })
        .max();
    if let Some(version) = operation_version.max(scale_version) {
        return version;
    }
    if !recipe.styles.is_empty() {
        return COLOR_VERSION;
    }
    if recipe
        .primitives
        .iter()
        .any(|p| matches!(p.shape, Shape::Spline { .. }))
    {
        return SPLINE_VERSION;
    }
    if recipe
        .primitives
        .iter()
        .any(|p| p.blend_profile == BlendProfile::Chamfer)
        || recipe
            .groups
            .iter()
            .any(|g| g.blend_profile == BlendProfile::Chamfer)
    {
        return CHAMFER_BLEND_VERSION;
    }
    let primitive_version = recipe
        .primitives
        .iter()
        .map(|p| match p.shape {
            Shape::ChamferedBox { .. } | Shape::ProfiledCylinder { .. } => EDGE_PROFILE_VERSION,
            Shape::TaperedCylinder { .. } => TAPER_VERSION,
            _ => BASE_VERSION,
        })
        .max()
        .unwrap_or(BASE_VERSION);
    let mirror_version = if recipe.mirrors.is_empty() {
        BASE_VERSION
    } else {
        MIRROR_VERSION
    };
    primitive_version.max(mirror_version)
}

#[derive(Deserialize)]
struct VersionHeader {
    version: u32,
}

pub fn save_project(project: &Project, path: &Path) -> Result<(), String> {
    validate(project)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    let file = ProjectFile {
        version: project_version(project),
        project: project.clone(),
    };
    {
        let mut out = BufWriter::new(&mut temp);
        if project.requires_sampling() {
            serde_json::to_writer(&mut out, &file)
        } else {
            serde_json::to_writer_pretty(&mut out, &file)
        }
        .map_err(|error| error.to_string())?;
        out.flush().map_err(|error| error.to_string())?;
    }
    temp.write_all(b"\n")
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| error.to_string())?;
    if temp
        .as_file()
        .metadata()
        .map_err(|error| error.to_string())?
        .len()
        > file_limit(project)
    {
        return Err("The OxyShape file exceeds the project size limit.".into());
    }
    temp.persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

pub struct BrushRecipe {
    pub name: String,
    pub project: Project,
    pub diverged: bool,
}

pub fn open_brush_recipes(path: &Path) -> Result<Vec<BrushRecipe>, String> {
    let scene = oxy_doc::format::load(path).map_err(|error| error.to_string())?;
    let mut recipes = Vec::new();
    for data in scene.pieces {
        let Some(model) = data.sdf_model.as_deref() else {
            continue;
        };
        let stack = Stack {
            primitives: &model.primitives,
            groups: &model.groups,
        };
        if !stack.valid()
            || (model.source.is_none()
                && stack.primitives.is_empty()
                && model.brush_strokes.is_empty())
        {
            continue;
        }
        // Style slots follow the original flat stack, including disabled
        // operands. Only group headers have their own index space.
        fn level(
            stack: Stack<'_>,
            styles: &oxy_mesh::sdf::OperandStyles,
            parent: Option<usize>,
            next: &mut usize,
        ) -> Vec<Row> {
            let range = parent.map_or(0..stack.primitives.len(), |i| stack.groups[i].range());
            let shape = |i: usize| Row::shape(stack.primitives[i], styles.shapes[i]);
            let mut after = range.start;
            let mut rows = Vec::new();
            while let Some(group) = stack.groups.get(*next).filter(|g| g.parent == parent) {
                let index = *next;
                *next += 1;
                rows.extend((after..group.start).map(shape));
                rows.push(Row::Group {
                    name: None,
                    group: oxy_mesh::sdf::Group {
                        parent: None,
                        start: 0,
                        count: 0,
                        array: None,
                        ..*group
                    },
                    members: level(stack, styles, Some(index), next),
                    array: group.array,
                    mirror: None,
                    style: styles.groups[index],
                });
                after = group.range().end;
            }
            rows.extend((after..range.end).map(shape));
            rows
        }
        let rows = level(stack, &model.styles, None, &mut 0);
        let project = Project {
            references: Default::default(),
            source: model.source.clone().map(MeshBase),
            brush_strokes: VolumeStrokes::new(model.brush_strokes.clone())?,
            rows,
            bake_resolution: model.resolution,
            adaptive_detail: model.adaptive_detail,
            smooth_passes: model.bake_options.smooth_passes,
            color_blend_mode: model.color_blend_mode,
        };
        validate(&project)?;
        let piece = data.into_piece();
        let diverged = piece.sdf_model.as_ref().is_some_and(|model| {
            !model.matches(&piece.mesh) || !model.matches_baked_colors(&piece.mesh)
        });
        recipes.push(BrushRecipe {
            name: piece.name,
            project,
            diverged,
        });
    }
    if recipes.is_empty() {
        return Err(
            "No supported SDF recipes found. Save an editable SDF model in OxyBrush first.".into(),
        );
    }
    Ok(recipes)
}

/// Check before prompting for a destination. SDFM saves the editable preview
/// resolution, which has a lower ceiling than a standalone mesh bake.
pub fn check_brush_export(project: &Project) -> Result<(), String> {
    validate(project)?;
    if project.bake_resolution > oxy_mesh::sdf::MAX_RESOLUTION {
        return Err(format!(
            "Set Mesh bake resolution to {} or lower for an editable OxyBrush project.",
            oxy_mesh::sdf::MAX_RESOLUTION
        ));
    }
    Ok(())
}

/// Create one new OxyBrush document. An imported piece is only a subset
/// of its source scene, so never replace a file, even after a picker prompt.
pub fn export_brush_project(project: &Project, path: &Path, name: &str) -> Result<(), String> {
    check_brush_export(project)?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("oxb"))
    {
        return Err("Choose a .oxb file for the editable OxyBrush project.".into());
    }
    const EXISTS: &str =
        "Choose a new .oxb filename. Export keeps existing OxyBrush projects intact.";
    if path.try_exists().map_err(|e| e.to_string())? {
        return Err(EXISTS.into());
    }

    let recipe = brush_recipe(project);
    let mesh = sample(&recipe, project, project.bake_resolution)?
        .ok_or_else(|| "The stack has no surface to export.".to_string())?;
    let mut model = SdfModel::new(recipe.primitives, project.bake_resolution, &mesh)
        .with_styles(recipe.styles, &mesh)
        .with_color_blend_mode(project.color_blend_mode);
    model.source = recipe.source.map(|base| base.0);
    model.brush_strokes = recipe.brush_strokes.as_slice().to_vec();
    model.groups = recipe.groups;
    model.adaptive_detail = project.adaptive_detail;
    model.bake_options = project.bake_options();
    let mut piece = Piece::new(name, mesh);
    piece.sdf_model = Some(Box::new(model));
    let bytes = oxy_doc::format::encode(&Scene::new(piece).to_data());

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temp.write_all(&bytes)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            EXISTS.to_string()
        } else {
            e.error.to_string()
        }
    })?;
    Ok(())
}

pub fn bake_glb(project: &Project, path: &Path, name: &str) -> Result<usize, String> {
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
    {
        return Err("Choose a .glb file for the baked mesh.".into());
    }
    let mesh = bake_mesh(project)?;
    let triangles = mesh.triangle_count();
    oxy_io::export_pieces(&[oxy_io::ExportPiece::new(name, &mesh)], path)
        .map_err(|error| error.to_string())?;
    Ok(triangles)
}

fn brush_recipe(project: &Project) -> Recipe {
    // SDFM v25 stores symmetry on each operand. Fold in old hard mirrors
    // before baking so the embedded surface and editable stack agree.
    let mut recipe = project.recipe();
    for (p, mirror) in recipe.primitives.iter_mut().zip(recipe.mirrors.shapes) {
        p.symmetry = with_legacy_mirror(p.symmetry, mirror);
    }
    for (g, mirror) in recipe.groups.iter_mut().zip(recipe.mirrors.groups) {
        g.symmetry = with_legacy_mirror(g.symmetry, mirror);
    }
    recipe.mirrors = Default::default();
    recipe
}

fn sample(
    recipe: &Recipe,
    project: &Project,
    resolution: u32,
) -> Result<Option<oxy_mesh::Mesh>, &'static str> {
    oxy_vdb::model::bake_stack_with_appearance(
        recipe.source.as_ref().map(|base| &base.0),
        recipe.stack(),
        recipe.appearance(),
        recipe.brush_strokes.as_slice(),
        resolution,
        project.adaptive_detail,
        project.bake_options(),
    )
}

/// One cache per viewport sampling tier. The shared engine checks the sampling
/// lattice, source, geometry and stroke prefix before reusing a field.
#[derive(Default)]
pub struct SampledPreviewCache(oxy_vdb::model::StrokePreviewCache);

impl SampledPreviewCache {
    /// Apply successful updates in order. Start a new cache after a skipped
    /// result, an error or a document change to get a complete page set.
    pub fn pages(&mut self, project: &Project) -> Result<crate::PreviewPages, String> {
        validate(project)?;
        let recipe = brush_recipe(project);
        self.0
            .pages_with_appearance(
                recipe.source.as_ref().map(|base| &base.0),
                recipe.stack(),
                recipe.appearance(),
                recipe.brush_strokes.as_slice(),
                None,
                project.sample_resolution(),
                project.adaptive_detail,
                project.bake_options(),
            )
            .map_err(String::from)
    }

    pub fn render(&mut self, project: &Project) -> Result<Option<oxy_mesh::Mesh>, String> {
        validate(project)?;
        let recipe = brush_recipe(project);
        self.0
            .mesh_with_appearance(
                recipe.source.as_ref().map(|base| &base.0),
                recipe.stack(),
                recipe.appearance(),
                recipe.brush_strokes.as_slice(),
                None,
                project.sample_resolution(),
                project.adaptive_detail,
                project.bake_options(),
            )
            .map_err(String::from)
    }
}

/// Sample converted sources and volume strokes with the same field and styles as the final contour.
/// The viewport uses OxyBrush's editable resolution ceiling.
pub fn sampled_preview(project: &Project) -> Result<Option<oxy_mesh::Mesh>, String> {
    validate(project)?;
    sample(&brush_recipe(project), project, project.sample_resolution()).map_err(String::from)
}

/// Build the same full-resolution, colored surface used by GLB export,
/// without writing a file or changing the editable recipe.
pub fn bake_mesh(project: &Project) -> Result<oxy_mesh::Mesh, String> {
    validate(project)?;
    if project.requires_sampling() {
        return sample(&brush_recipe(project), project, project.bake_resolution)?
            .ok_or_else(|| "The stack has no surface to bake.".into());
    }
    let recipe = project.recipe();
    oxy_vdb::model::bake_colored_stack_with_appearance(
        recipe.stack(),
        recipe.mirrors,
        recipe.appearance(),
        project.bake_resolution,
        project.adaptive_detail,
        project.bake_options(),
    )?
    .ok_or_else(|| "The stack has no surface to bake.".into())
}

/// A staged local link. Dropping it removes the files unless the receiver
/// has been launched and the sender calls `keep`.
pub struct BrushLink {
    directory: tempfile::TempDir,
}

impl BrushLink {
    pub fn manifest(&self) -> PathBuf {
        self.directory.path().join("bridge.oxylink.json")
    }

    /// OxyBrush can forward the link to an existing process and exit before
    /// that process reads it. Let the system temporary directory own it.
    pub fn keep(self) {
        let _ = self.directory.keep();
    }
}

pub fn bake_brush_link(project: &Project, name: &str) -> Result<BrushLink, String> {
    let mesh = bake_mesh(project)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix("oxyshape-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let link = BrushLink {
        directory: builder.tempdir().map_err(|e| e.to_string())?,
    };
    // Names are display data only. Positions already use OxyBrush world axes.
    let obj = link.directory.path().join("mesh.obj");
    bridge::write_obj_ordered(&obj, &mesh.positions, &mesh.triangles, name)
        .map_err(|e| e.to_string())?;
    let manifest = serde_json::json!({
        "format": bridge::MANIFEST_FORMAT,
        "version": bridge::MANIFEST_VERSION,
        "app": "OxyShape",
        "objects": [{
            "name": name,
            "obj": "mesh.obj",
            "result": "out/mesh.obj",
        }],
        "new_pieces": "out",
    });
    // Publish the manifest last, after the complete OBJ is in place.
    let mut file =
        tempfile::NamedTempFile::new_in(link.directory.path()).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, &manifest).map_err(|e| e.to_string())?;
    file.persist(link.manifest())
        .map_err(|e| e.error.to_string())?;
    Ok(link)
}

pub(crate) fn validate(project: &Project) -> Result<(), String> {
    if !project.bake_options().valid() {
        return Err(format!(
            "Choose 0 to {} smoothing passes.",
            oxy_mesh::sdf::BakeOptions::MAX_SMOOTH_PASSES
        ));
    }
    project.valid().then_some(()).ok_or_else(|| {
        "One or more SDF shapes, groups, references, or bake settings are invalid.".into()
    })
}
