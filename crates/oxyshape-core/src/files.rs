use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use oxy_mesh::sdf::{BlendProfile, Shape, Stack};
use serde::{Deserialize, Serialize};

use crate::{Member, Project, Row};

const BASE_VERSION: u32 = 1;
const MIRROR_VERSION: u32 = 2;
const TAPER_VERSION: u32 = 3;
const EDGE_PROFILE_VERSION: u32 = 4;
const CHAMFER_BLEND_VERSION: u32 = 5;
const SPLINE_VERSION: u32 = 6;
const COLOR_VERSION: u32 = 7;
const MAX_PROJECT_BYTES: u64 = 128 * 1024;

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    version: u32,
    project: Project,
}

pub fn open_project(path: &Path) -> Result<Project, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_PROJECT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err("The OxyShape file exceeds the project size limit.".into());
    }
    let header: VersionHeader =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if !(BASE_VERSION..=COLOR_VERSION).contains(&header.version) {
        return Err(format!(
            "OxyShape project version {} is unsupported.",
            header.version
        ));
    }
    let file: ProjectFile = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    validate(&file.project)?;
    let required = project_version(&file.project);
    if file.version < required {
        return Err(format!(
            "This recipe requires OxyShape project version {required}."
        ));
    }
    Ok(file.project)
}

fn project_version(project: &Project) -> u32 {
    let recipe = project.recipe();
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
    serde_json::to_writer_pretty(&mut temp, &file).map_err(|error| error.to_string())?;
    temp.write_all(b"\n")
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| error.to_string())?;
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
        if model.source.is_some()
            || !model.brush_strokes.is_empty()
            || !stack.valid()
            || stack.primitives.is_empty()
        {
            continue;
        }
        let mut rows = Vec::new();
        let mut after = 0;
        for group in stack.groups {
            rows.extend(
                stack.primitives[after..group.start]
                    .iter()
                    .map(|&primitive| Row::Shape {
                        primitive,
                        mirror: None,
                        style: Default::default(),
                    }),
            );
            let members = stack.primitives[group.range()]
                .iter()
                .copied()
                .map(Member::from)
                .collect();
            rows.push(Row::Group {
                group: oxy_mesh::sdf::Group {
                    start: 0,
                    count: 0,
                    ..*group
                },
                members,
                mirror: None,
                style: Default::default(),
            });
            after = group.range().end;
        }
        rows.extend(
            stack.primitives[after..]
                .iter()
                .map(|&primitive| Row::Shape {
                    primitive,
                    mirror: None,
                    style: Default::default(),
                }),
        );
        let project = Project {
            rows,
            bake_resolution: model.resolution,
            adaptive_detail: model.adaptive_detail,
        };
        validate(&project)?;
        let piece = data.into_piece();
        let diverged = piece
            .sdf_model
            .as_ref()
            .is_some_and(|model| !model.matches(&piece.mesh));
        recipes.push(BrushRecipe {
            name: piece.name,
            project,
            diverged,
        });
    }
    if recipes.is_empty() {
        return Err("This .oxb contains no editable primitive stacks. Converted meshes and volume brush strokes need a sampled preview.".into());
    }
    Ok(recipes)
}

pub fn bake_glb(project: &Project, path: &Path, name: &str) -> Result<usize, String> {
    validate(project)?;
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
    {
        return Err("Choose a .glb file for the baked mesh.".into());
    }
    let recipe = project.recipe();
    let mesh = oxy_vdb::model::bake_colored_stack(
        recipe.stack(),
        recipe.mirrors,
        &recipe.styles,
        project.bake_resolution,
        project.adaptive_detail,
    )?
    .ok_or("The stack has no surface to bake.")?;
    let triangles = mesh.triangle_count();
    oxy_io::export_pieces(&[oxy_io::ExportPiece::new(name, &mesh)], path)
        .map_err(|error| error.to_string())?;
    Ok(triangles)
}

fn validate(project: &Project) -> Result<(), String> {
    project
        .valid()
        .then_some(())
        .ok_or_else(|| "One or more SDF shapes, groups, or bake settings are invalid.".into())
}
