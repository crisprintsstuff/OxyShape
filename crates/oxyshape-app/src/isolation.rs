//! Derive a viewport-only stack. Keep every address stable for picking,
//! including the sources of array copies and members of nested groups.
use crate::{editor::Selection, selection::SelectionSet, session::Snapshot};
use oxyshape_core::{Project, Row, sdf::Operation};

impl SelectionSet {
    pub fn can_isolate(&self, project: &Project) -> bool {
        self.active().is_some()
            && project.paths().0.into_iter().any(|id| {
                self.covers(id)
                    && id.has_geometry(project)
                    && std::iter::once(id)
                        .chain(id.ancestors())
                        .all(|p| p.get(project).is_some_and(Row::enabled))
            })
    }

    fn isolate_level(&self, rows: &mut [Row], first: Selection) {
        for (i, row) in rows.iter_mut().enumerate() {
            let id = first.sibling(i);
            let keep = self.iter().any(|target| id.contains(target));
            let (enabled, operation, blend, style) = match row {
                Row::Shape {
                    primitive: p,
                    style,
                    ..
                } => (&mut p.enabled, &mut p.operation, &mut p.blend, style),
                Row::Group {
                    group: g,
                    members,
                    style,
                    ..
                } => {
                    // A selected group keeps its own Boolean stack. A group
                    // on the way to a selected member keeps its transform.
                    if keep && !self.contains(id) {
                        self.isolate_level(members, id.child(0));
                    }
                    (&mut g.enabled, &mut g.operation, &mut g.blend, style)
                }
            };
            if !keep || matches!(operation, Operation::Shell { .. }) {
                *enabled = false;
            } else {
                // Independent cutters and masks need a visible surface even
                // when their material or preceding solid is absent.
                *operation = Operation::Add;
                *blend = 0.;
                style.paint_only = false;
            }
        }
    }
}

impl Snapshot {
    pub fn isolated(&self, active: bool) -> Option<Self> {
        if !active || !self.selected.can_isolate(&self.project) {
            return None;
        }
        let mut scene = self.clone();
        scene.project.source = None;
        scene.project.brush_strokes = Default::default();
        self.selected
            .isolate_level(&mut scene.project.rows, Selection::root(0));
        Some(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{picking::Scene, session::Session};
    use glam::{Vec3, vec3};
    use oxyshape_core::{
        VolumeStrokes,
        sdf::{BrushOperation, BrushStroke},
    };

    #[test]
    fn solo_cutter_is_pickable_without_the_base_or_volume_strokes() {
        let project = Project {
            brush_strokes: VolumeStrokes::new(vec![BrushStroke::new(
                BrushOperation::Add,
                0.5,
                0.,
                vec![Vec3::X * 4.],
            )])
            .unwrap(),
            ..Project::default()
        };
        let mut doc = Session::new(project.clone(), None, "Cut".into(), false);
        let cutter = Selection::root(1);
        doc.current.selected = Some(cutter).into();
        assert!(doc.current.isolated(false).is_none());
        let solo = doc.current.isolated(true).unwrap();
        assert!(!solo.project.requires_sampling());
        assert!(!solo.project.rows[0].enabled());
        assert_eq!(solo.project.rows[1].operation(), Operation::Add);
        let scene = Scene::new(&solo.project);
        assert_eq!(
            scene.trace(vec3(0.24, 0., 3.), -Vec3::Z, 0.001),
            Some(cutter)
        );
        assert_eq!(scene.trace(vec3(-0.6, 0., 3.), -Vec3::Z, 0.001), None);
        assert_eq!(doc.current.project, project);
        assert!(!doc.dirty() && !doc.can_undo());
    }

    #[test]
    fn group_keeps_internal_booleans_but_individual_picks_show_solids() {
        let mut p = Project::default();
        assert!(p.group_with_next(0));
        assert!(p.duplicate(0, None).is_some());
        assert!(p.group_with_next(0));
        let mut s = Session::new(p.clone(), None, "Nested".into(), false).current;
        let left = Selection::root(0).child(0);
        let right = left.sibling(1);
        s.selected = Some(left).into();
        let group = s.isolated(true).unwrap();
        assert_eq!(
            left.get(&group.project).unwrap().members(),
            left.get(&p).unwrap().members()
        );
        assert!(!right.get(&group.project).unwrap().enabled());
        s.selected.pick(Some(left.child(1)), false);
        s.selected.pick(Some(right.child(1)), true);
        let pair = s.isolated(true).unwrap();
        for id in [left, right] {
            assert!(!id.child(0).get(&pair.project).unwrap().enabled());
            assert_eq!(
                id.child(1).get(&pair.project).unwrap().operation(),
                Operation::Add
            );
        }
        assert_eq!(s.project, p);
    }

    #[test]
    fn masks_are_visible_but_disabled_rows_and_shell_alone_cannot_isolate() {
        let mut p = Project::default();
        p.rows[1].style_mut().paint_only = true;
        p.insert_shell_after(1, None, 0.12).unwrap();
        let mut s = Session::new(p, None, "Mask".into(), false).current;
        s.selected = Some(Selection::root(1)).into();
        assert!(
            !s.isolated(true).unwrap().project.rows[1]
                .style_mut()
                .paint_only
        );
        assert!(s.project.rows[1].style_mut().paint_only);
        s.selected.set_enabled(&mut s.project, false);
        assert!(s.isolated(true).is_none());
        s.selected = Some(Selection::root(2)).into();
        assert!(s.isolated(true).is_none());
        s.selected = SelectionSet::default();
        assert!(s.isolated(true).is_none());
    }
}
