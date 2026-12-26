//! One full-resolution bake for comparing the export surface with live modeling.
//! The existing bake queue serializes inspection with exports. A reply can only
//! belong to the pending snapshot, even if the user has since left the view.
use super::{Preview, sampled};
use crate::bake::BakedPreview;
use eframe::egui;
use oxy_render::MAX_WIREFRAME_TRIANGLES;
use oxyshape_core::{Mesh, MeshHealth, Project};

// Sampled pages allocate IDs starting at one.
pub(super) const MESH_ID: u64 = 0;

pub(super) struct Inspection {
    source: Project,
    pub result: Option<Box<BakedPreview>>,
    pub visible: bool,
    pub wireframe: bool,
    pub upload: bool,
}

impl Inspection {
    fn pending(source: Project) -> Self {
        Self {
            source,
            result: None,
            visible: true,
            wireframe: false,
            upload: false,
        }
    }

    fn matches(&self, project: &Project) -> bool {
        self.source.bake_resolution == project.bake_resolution
            && sampled::same_recipe(&self.source, project)
    }
}

impl Preview {
    pub fn inspecting(&self) -> bool {
        self.inspection.as_ref().is_some_and(|view| view.visible)
    }

    pub fn inspection_pending(&self) -> bool {
        self.inspection
            .as_ref()
            .is_some_and(|view| view.result.is_none())
    }

    pub fn wireframe(&self) -> bool {
        self.inspection
            .as_ref()
            .is_some_and(|view| view.visible && view.wireframe)
    }

    pub fn can_wireframe(&self) -> bool {
        self.inspected_mesh()
            .is_some_and(|mesh| mesh.triangle_count() <= MAX_WIREFRAME_TRIANGLES)
    }

    pub fn toggle_wireframe(&mut self) {
        if self.can_wireframe()
            && let Some(view) = &mut self.inspection
        {
            view.wireframe = !view.wireframe;
            view.upload = true;
            self.redraw();
        }
    }

    fn visible_result(&self) -> Option<&BakedPreview> {
        self.inspection
            .as_ref()
            .filter(|view| view.visible)?
            .result
            .as_deref()
    }

    pub(super) fn inspected_mesh(&self) -> Option<&Mesh> {
        self.visible_result().map(|result| &result.mesh)
    }

    /// Returns true only when the caller needs to start a new background bake.
    pub fn toggle_inspection(&mut self, project: &Project) -> bool {
        self.change();
        if let Some(view) = &mut self.inspection {
            if view.result.is_none() {
                // The worker can finish, but its reply will be discarded.
                self.inspection = None;
            } else {
                view.visible = !view.visible;
                if view.visible {
                    self.renderer.set_sdf_preview(&self.state.device, None);
                }
            }
            return false;
        }
        self.inspection = Some(Inspection::pending(project.clone()));
        true
    }

    pub fn receive_mesh(&mut self, result: Box<BakedPreview>) {
        if let Some(view) = &mut self.inspection {
            self.renderer.set_sdf_preview(&self.state.device, None);
            view.result = Some(result);
            view.upload = true;
            self.change();
        }
    }

    pub fn discard_inspection(&mut self) {
        if self.inspection.take().is_some() {
            self.renderer.retain(|id| id != MESH_ID);
            self.change();
        }
    }

    pub fn inspection_stale(&self, project: &Project) -> bool {
        self.inspection
            .as_ref()
            .is_some_and(|view| !view.matches(project))
    }

    pub fn mesh_statistics(&self, ui: &mut egui::Ui) {
        if let Some(result) = self.visible_result() {
            let mesh = &result.mesh;
            let size = mesh.bounds().extent();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} vertices", count(mesh.vertex_count())));
                ui.separator();
                ui.label(format!("{} triangles", count(mesh.triangle_count())));
            });
            ui.label(format!(
                "Size   {:.3} × {:.3} × {:.3}",
                size.x, size.y, size.z
            ))
            .on_hover_text("Baked bounds along world X, Y and Z in model units.");
            mesh_health(ui, &result.health);
            if !self.can_wireframe() {
                ui.weak("Wireframe is unavailable above 10 million triangles.");
            }
        } else if self.inspecting() {
            ui.label("Baking preview…");
        }
    }

    pub fn inspection_hint(&self) -> String {
        match self.inspected_mesh() {
            Some(mesh) => format!(
                "Baked mesh · {} triangles · Esc to return",
                count(mesh.triangle_count())
            ),
            None => "Baking mesh · Esc to return".into(),
        }
    }
}

fn findings(report: &MeshHealth) -> [(&'static str, usize, &'static str); 5] {
    [
        (
            "Open edges",
            report.topology.boundary_edge_count,
            "Only one face touches this edge. Check thin walls and gaps.",
        ),
        (
            "Non-manifold edges",
            report.topology.non_manifold_edge_count,
            "More than two faces share an edge. Separate touching surfaces or increase their overlap.",
        ),
        (
            "Degenerate triangles",
            report.topology.degenerate_triangle_count + report.zero_area_triangles,
            "Repeated vertices or zero area. Check very small features and try another resolution.",
        ),
        (
            "Duplicate triangles",
            report.duplicate_triangles,
            "Extra faces share the same three vertices. Check for coincident surfaces.",
        ),
        (
            "Winding conflicts",
            report.inconsistent_winding_edges,
            "Adjacent faces run in the same direction along an edge. Check the source mesh and face orientation.",
        ),
    ]
}

fn mesh_health(ui: &mut egui::Ui, report: &MeshHealth) {
    let warning = report.has_findings();
    let title = if warning {
        egui::RichText::new("Mesh health · Warning").color(ui.visuals().warn_fg_color)
    } else {
        egui::RichText::new("Mesh health · Passed").color(egui::Color32::LIGHT_GREEN)
    };
    egui::CollapsingHeader::new(title)
        .default_open(warning)
        .show(ui, |ui| {
            let checks = findings(report);
            egui::Grid::new("mesh health counts").show(ui, |ui| {
                for (label, amount, tip) in checks {
                    let mut value = egui::RichText::new(count(amount)).monospace();
                    if amount > 0 {
                        value = value.color(ui.visuals().warn_fg_color);
                    }
                    ui.label(label).on_hover_text(tip);
                    ui.label(value);
                    ui.end_row();
                }
            });
            for (_, amount, tip) in checks {
                if amount > 0 {
                    ui.small(tip);
                }
            }
            ui.weak("These checks exclude self-intersections and wall thickness.");
        });
}

fn count(n: usize) -> String {
    let mut value = n.to_string();
    for i in (1..value.len()).rev().skip(2).step_by(3) {
        value.insert(i, ',');
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_tracks_full_resolution_detail_geometry_and_colors() {
        let mut project = Project {
            bake_resolution: 256,
            ..Project::default()
        };
        let view = Inspection::pending(project.clone());
        assert!(view.matches(&project));
        project.bake_resolution = 512;
        assert!(!view.matches(&project));
        project.bake_resolution = 256;
        project.adaptive_detail = !project.adaptive_detail;
        assert!(!view.matches(&project));
        project.adaptive_detail = !project.adaptive_detail;
        project.smooth_passes = 2;
        assert!(!view.matches(&project));
        project.smooth_passes = 0;
        project.color_blend_mode = oxyshape_core::sdf::ColorBlendMode::Continuous;
        assert!(!view.matches(&project));
        project.color_blend_mode = oxyshape_core::sdf::ColorBlendMode::Legacy;
        assert!(view.matches(&project));
        project.rows[1].primitive_mut().unwrap().center.y += 1.;
        assert!(!view.matches(&project));
        project.rows = view.source.rows.clone();
        project.rows[0].style_mut().color = Some([22, 144, 203]);
        assert!(!view.matches(&project));
    }

    #[test]
    fn health_counts_open_pinched_flat_and_duplicated_faces() {
        use glam::Vec3;
        let check = |triangles, expected| {
            let mesh = Mesh::new(
                vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, -Vec3::Y, -Vec3::X],
                triangles,
            );
            let report = oxyshape_core::inspect_mesh(&mesh);
            assert_eq!(findings(&report).map(|(_, n, _)| n), expected);
            assert_eq!(report.has_findings(), expected != [0; 5]);
        };
        check(vec![[0, 1, 2], [1, 0, 3], [2, 1, 3], [0, 2, 3]], [0; 5]);
        check(vec![[0, 1, 2]], [3, 0, 0, 0, 0]);
        check(vec![[0, 1, 2], [1, 0, 3], [0, 1, 4]], [6, 1, 0, 0, 0]);
        check(vec![[0, 1, 5]], [3, 0, 1, 0, 0]);
        check(vec![[0, 1, 2], [1, 0, 2]], [0, 0, 0, 1, 0]);
        check(vec![[0, 1, 2], [0, 1, 3]], [4, 0, 0, 0, 1]);
    }

    #[test]
    fn readable_counts_include_all_digits() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1000), "1,000");
        assert_eq!(count(10_000_000), "10,000,000");
    }
}
