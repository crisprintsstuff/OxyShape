//! A single worker owns the sampled field. While it is busy only the latest
//! edit matters. Camera changes reuse the uploaded contour.
use std::sync::{
    Arc,
    mpsc::{self, Receiver, Sender, TryRecvError},
};
use std::time::Duration;

use eframe::egui;
use oxyshape_core::{Mesh, Project, SampledPreviewCache, sdf::MIN_RESOLUTION};

type ResultMesh = Result<Option<Mesh>, String>;

pub(super) fn resolution(project: &Project, editing: bool) -> u32 {
    let full = project.sample_resolution();
    if editing {
        (full / 2).max(MIN_RESOLUTION)
    } else {
        full
    }
}

struct Job {
    input: Arc<Project>,
    draft: bool,
    reply: Sender<ResultMesh>,
}

fn worker(ctx: egui::Context) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        // A short color drag should not evict the settled field. Keep at most
        // one checkpoint for each quality tier, both owned by this document.
        let mut settled = SampledPreviewCache::default();
        let mut draft = SampledPreviewCache::default();
        for job in rx {
            let cache = if job.draft { &mut draft } else { &mut settled };
            let result = cache.render(&job.input);
            if result.is_err() {
                *cache = SampledPreviewCache::default();
            }
            if job.reply.send(result).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    tx
}

struct Pending {
    input: Arc<Project>,
    result: Receiver<ResultMesh>,
    during_drag: bool,
}

#[derive(Default)]
pub(super) struct Sampler {
    worker: Option<Sender<Job>>,
    pending: Option<Pending>,
    displayed: Option<Arc<Project>>,
}

// The worker's private snapshot stores the effective resolution. Changes
// between bake settings above the preview ceiling need no new contour.
fn same_recipe(input: &Project, project: &Project) -> bool {
    input.adaptive_detail == project.adaptive_detail
        && input.rows == project.rows
        && input.source == project.source
        && input.brush_strokes == project.brush_strokes
}

impl Sampler {
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        resolution: u32,
        dragging: bool,
    ) -> Option<ResultMesh> {
        if !project.requires_sampling() {
            self.invalidate();
        }
        // A drag or undo can return to the displayed contour while a job
        // is running. Drain that reply without replacing the correct mesh.
        let already_displayed = self
            .displayed
            .as_ref()
            .is_some_and(|old| old.bake_resolution == resolution && same_recipe(old, project));
        let mut upload = None;
        if let Some(mut pending) = self.pending.take() {
            // A slow frame can still show progress during the same continuous
            // gesture. A release, cancel or quality change ends that permission.
            pending.during_drag &= dragging && pending.input.bake_resolution == resolution;
            let active_document = self.worker.is_some();
            let result = match pending.result.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.pending = Some(pending);
                    ctx.request_repaint_after(Duration::from_millis(80));
                    return None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.worker = None;
                    Err("Mesh preview stopped unexpectedly.".into())
                }
            };
            let input = pending.input;
            // A draft may arrive just after settling. If the geometry still
            // matches, show it while scheduling its final contour below.
            let current = same_recipe(&input, project);
            let exact = current && input.bake_resolution == resolution;
            let refining = current && input.bake_resolution < resolution;
            let progress = (refining || pending.during_drag) && matches!(result, Ok(Some(_)));
            if active_document && !already_displayed && (exact || progress) {
                self.displayed = Some(input);
                if exact {
                    return Some(result);
                }
                upload = Some(result);
            }
        }

        if !project.requires_sampling() || already_displayed {
            return None;
        }
        let mut snapshot = project.clone();
        snapshot.bake_resolution = resolution;
        let input = Arc::new(snapshot);
        let (reply, result) = mpsc::channel();
        let sender = self.worker.get_or_insert_with(|| worker(ctx.clone()));
        if sender
            .send(Job {
                input: input.clone(),
                draft: resolution < project.sample_resolution(),
                reply,
            })
            .is_err()
        {
            self.worker = None;
            self.displayed = Some(input);
            return Some(Err("Mesh preview stopped unexpectedly.".into()));
        }
        self.pending = Some(Pending {
            input,
            result,
            during_drag: dragging,
        });
        ctx.request_repaint_after(Duration::from_millis(80));
        upload
    }

    pub fn invalidate(&mut self) {
        // Closing the sender releases the previous document's cache on the
        // worker thread. Drain any outstanding reply before starting another.
        self.worker = None;
        self.displayed = None;
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxyshape_core::{Row, VolumeStrokes, sdf::BrushStroke};

    fn setup() -> (Sampler, Receiver<Job>, Project) {
        let (tx, rx) = mpsc::channel();
        let sampler = Sampler {
            worker: Some(tx),
            ..Default::default()
        };
        let project = Project {
            brush_strokes: VolumeStrokes::new(vec![BrushStroke::clear_mask()]).unwrap(),
            ..Project::default()
        };
        (sampler, rx, project)
    }

    #[test]
    fn switching_documents_discards_in_flight_results() {
        let (mut sampler, rx, p) = setup();
        let ctx = egui::Context::default();
        sampler.update(&ctx, &p, 128, false);
        let old = rx.try_recv().unwrap();
        sampler.invalidate();
        old.reply.send(Err("obsolete".into())).unwrap();
        assert!(
            sampler
                .update(&ctx, &Project::default(), 128, false)
                .is_none()
        );
        assert!(!sampler.busy());
        assert!(sampler.displayed.is_none() && sampler.worker.is_none());
    }

    #[test]
    fn editing_respects_the_floor_and_viewport_ceiling() {
        for (bake, draft, full) in [
            (32, 32, 32),
            (48, 32, 48),
            (64, 32, 64),
            (128, 64, 128),
            (512, 64, 128),
        ] {
            let p = Project {
                bake_resolution: bake,
                ..Project::default()
            };
            assert_eq!(resolution(&p, true), draft);
            assert_eq!(resolution(&p, false), full);
        }
    }

    #[test]
    fn returning_to_the_displayed_contour_skips_a_late_draft_and_rebuild() {
        let (mut sampler, rx, p) = setup();
        let ctx = egui::Context::default();
        let mut displayed = p.clone();
        displayed.bake_resolution = 64;
        sampler.displayed = Some(Arc::new(displayed));
        let mut edit = p.clone();
        edit.rows.pop();
        sampler.update(&ctx, &edit, 64, true);
        let draft = rx.try_recv().unwrap();
        draft
            .reply
            .send(Ok(Some(Mesh::new(vec![], vec![]))))
            .unwrap();
        assert!(sampler.update(&ctx, &p, 64, true).is_none());
        assert!(!sampler.busy());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn slow_drafts_show_progress_only_within_the_same_drag() {
        let (mut sampler, rx, mut p) = setup();
        let ctx = egui::Context::default();
        sampler.update(&ctx, &p, 64, true);
        let first = rx.try_recv().unwrap();
        p.rows.pop();
        first
            .reply
            .send(Ok(Some(Mesh::new(vec![], vec![]))))
            .unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 64, true),
            Some(Ok(Some(_)))
        ));
        let second = rx.try_recv().unwrap();
        // Release and begin another gesture before that result arrives.
        sampler.update(&ctx, &p, 64, false);
        p.rows.clear();
        second
            .reply
            .send(Ok(Some(Mesh::new(vec![], vec![]))))
            .unwrap();
        assert!(sampler.update(&ctx, &p, 64, true).is_none());
        assert!(rx.try_recv().unwrap().input.rows.is_empty());
    }

    #[test]
    fn coalesces_drag_then_refines_only_the_latest_input() {
        let (mut sampler, rx, mut p) = setup();
        let ctx = egui::Context::default();
        sampler.update(&ctx, &p, 64, true);
        let old = rx.try_recv().unwrap();
        for y in [0.1, 0.2, 0.3] {
            let Row::Shape { primitive, .. } = &mut p.rows[0] else {
                unreachable!()
            };
            primitive.center.y = y;
            assert!(sampler.update(&ctx, &p, 64, true).is_none());
            assert!(rx.try_recv().is_err());
        }
        old.reply.send(Err("obsolete".into())).unwrap();
        assert!(sampler.update(&ctx, &p, 64, true).is_none());
        let draft = rx.try_recv().unwrap();
        assert!(draft.draft && same_recipe(&draft.input, &p));
        assert_eq!(draft.input.bake_resolution, 64);
        assert_eq!(p.bake_resolution, 128);
        draft
            .reply
            .send(Ok(Some(Mesh::new(vec![], vec![]))))
            .unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 128, false),
            Some(Ok(Some(_)))
        ));
        let final_job = rx.try_recv().unwrap();
        assert!(!final_job.draft);
        assert_eq!(final_job.input.as_ref(), &p);
        final_job.reply.send(Ok(None)).unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 128, false),
            Some(Ok(None))
        ));
        assert!(!sampler.busy());
        // Camera frames and above-ceiling bake changes need no new contour.
        for bake in [128, 256, 512] {
            p.bake_resolution = bake;
            sampler.update(&ctx, &p, resolution(&p, false), false);
            assert!(rx.try_recv().is_err());
        }
        p.adaptive_detail = true;
        sampler.update(&ctx, &p, 128, false);
        assert!(rx.try_recv().unwrap().input.adaptive_detail);
    }
}
