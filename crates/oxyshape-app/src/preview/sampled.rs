//! Only one contour can be in flight. Intermediate drag edits are coalesced
//! and camera changes reuse the uploaded mesh.
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;
use oxyshape_core::{Mesh, Project, sampled_preview};

type ResultMesh = Result<Option<Mesh>, String>;

#[derive(Default)]
pub(super) struct Sampler {
    snapshot: Option<Project>,
    worker: Option<Receiver<ResultMesh>>,
}

impl Sampler {
    pub fn update(&mut self, ctx: &egui::Context, project: &Project) -> Option<ResultMesh> {
        if let Some(worker) = &self.worker {
            let result = match worker.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(80));
                    return None;
                }
                Err(TryRecvError::Disconnected) => Err("Mesh preview stopped unexpectedly.".into()),
            };
            self.worker = None;
            if self.snapshot.as_ref() == Some(project) {
                return Some(result);
            }
            // An edit or document switch superseded this contour.
        }

        if !project.requires_sampling() {
            self.snapshot = None;
        } else if self.snapshot.as_ref() != Some(project) {
            self.snapshot = Some(project.clone());
            let input = project.clone();
            let (tx, rx) = mpsc::channel();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(sampled_preview(&input));
                repaint.request_repaint();
            });
            self.worker = Some(rx);
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        None
    }

    pub fn invalidate(&mut self) {
        self.snapshot = None;
    }

    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_documents_discards_in_flight_results() {
        let (tx, rx) = mpsc::channel();
        let project = Project::default();
        let mut sampler = Sampler {
            snapshot: Some(project.clone()),
            worker: Some(rx),
        };
        sampler.invalidate();
        tx.send(Err("obsolete".into())).unwrap();
        assert!(
            sampler
                .update(&egui::Context::default(), &project)
                .is_none()
        );
        assert!(!sampler.busy());
        assert!(sampler.snapshot.is_none());
    }
}
