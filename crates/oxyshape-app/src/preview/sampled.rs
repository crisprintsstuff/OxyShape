//! A single worker owns the sampled field. While it is busy only the latest
//! edit matters. Camera changes reuse the uploaded contour.
use std::sync::{
    Arc,
    mpsc::{self, Receiver, Sender, TryRecvError},
};
use std::time::Duration;

use eframe::egui;
use oxyshape_core::{PreviewPages, Project, SampledPreviewCache, sdf::MIN_RESOLUTION};

type ResultPages = Result<PreviewPages, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tier {
    Settled,
    Draft,
}

pub(super) struct Update {
    pub tier: Tier,
    pub pages: ResultPages,
}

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
    tier: Tier,
    reset: bool,
    reply: Sender<ResultPages>,
}

fn worker(ctx: egui::Context) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        // A short color drag should not evict the settled field. Keep at most
        // one checkpoint for each quality tier, both owned by this document.
        let mut caches = [
            SampledPreviewCache::default(),
            SampledPreviewCache::default(),
        ];
        for job in rx {
            let cache = &mut caches[job.tier as usize];
            if job.reset {
                *cache = SampledPreviewCache::default();
            }
            let result = cache.pages(&job.input);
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
    result: Receiver<ResultPages>,
    tier: Tier,
    during_drag: bool,
}

#[derive(Default)]
pub(super) struct Sampler {
    worker: Option<Sender<Job>>,
    pending: Option<Pending>,
    displayed: Option<Arc<Project>>,
    reset: [bool; 2],
}

// The worker's private snapshot stores the effective resolution. Changes
// between bake settings above the preview ceiling need no new contour.
pub(super) fn same_recipe(input: &Project, project: &Project) -> bool {
    input.adaptive_detail == project.adaptive_detail
        && input.smooth_passes == project.smooth_passes
        && input.color_blend_mode == project.color_blend_mode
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
    ) -> Option<Update> {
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
            // Only a result carrying surface geometry can replace the
            // visible contour during a drag. Exact replies may clear it.
            let progress = (refining || pending.during_drag)
                && matches!(&result, Ok(p) if p.updates.iter().any(|(_, mesh)| mesh.is_some()));
            let accept = active_document && !already_displayed && (exact || progress);
            let tier = pending.tier;
            // Deltas are relative to the last worker reply, even if that
            // reply never reached the GPU. Recover just the affected tier.
            self.reset[tier as usize] = !accept || result.is_err();
            if accept {
                self.displayed = Some(input);
                upload = Some(Update {
                    tier,
                    pages: result,
                });
                if exact {
                    return upload;
                }
            }
        }

        if !project.requires_sampling() || already_displayed {
            return None;
        }
        let mut snapshot = project.clone();
        snapshot.bake_resolution = resolution;
        let input = Arc::new(snapshot);
        let (reply, result) = mpsc::channel();
        let tier = if resolution < project.sample_resolution() {
            Tier::Draft
        } else {
            Tier::Settled
        };
        let sender = self.worker.get_or_insert_with(|| worker(ctx.clone()));
        if sender
            .send(Job {
                input: input.clone(),
                tier,
                reset: self.reset[tier as usize],
                reply,
            })
            .is_err()
        {
            self.worker = None;
            self.displayed = Some(input);
            return Some(Update {
                tier,
                pages: Err("Mesh preview stopped unexpectedly.".into()),
            });
        }
        self.pending = Some(Pending {
            input,
            result,
            tier,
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

    fn surface() -> PreviewPages {
        PreviewPages {
            reset: true,
            updates: vec![([0; 3], Some(oxyshape_core::Mesh::new(vec![], vec![])))],
        }
    }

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
        draft.reply.send(Ok(surface())).unwrap();
        assert!(sampler.update(&ctx, &p, 64, true).is_none());
        assert!(!sampler.busy());
        assert!(rx.try_recv().is_err());
        sampler.update(&ctx, &edit, 128, false);
        let full = rx.try_recv().unwrap();
        assert!(!full.reset);
        full.reply.send(Ok(surface())).unwrap();
        sampler.update(&ctx, &edit, 128, false);
        sampler.update(&ctx, &edit, 64, true);
        let recovery = rx.try_recv().unwrap();
        assert!(recovery.reset && recovery.tier == Tier::Draft);
        recovery.reply.send(Ok(surface())).unwrap();
        sampler.update(&ctx, &edit, 64, true);
        sampler.update(&ctx, &p, 64, true);
        assert!(!rx.try_recv().unwrap().reset);
    }

    #[test]
    fn slow_drafts_show_progress_only_within_the_same_drag() {
        let (mut sampler, rx, mut p) = setup();
        let ctx = egui::Context::default();
        sampler.update(&ctx, &p, 64, true);
        let first = rx.try_recv().unwrap();
        p.rows.pop();
        first.reply.send(Ok(surface())).unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 64, true),
            Some(Update { pages: Ok(_), .. })
        ));
        let second = rx.try_recv().unwrap();
        // Release and begin another gesture before that result arrives.
        sampler.update(&ctx, &p, 64, false);
        p.rows.clear();
        second.reply.send(Ok(surface())).unwrap();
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
        assert!(draft.reset && draft.tier == Tier::Draft && same_recipe(&draft.input, &p));
        assert_eq!(draft.input.bake_resolution, 64);
        assert_eq!(p.bake_resolution, 128);
        draft.reply.send(Ok(surface())).unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 128, false),
            Some(Update { pages: Ok(_), .. })
        ));
        let final_job = rx.try_recv().unwrap();
        assert!(final_job.tier == Tier::Settled);
        assert_eq!(final_job.input.as_ref(), &p);
        final_job
            .reply
            .send(Ok(PreviewPages {
                reset: true,
                updates: vec![],
            }))
            .unwrap();
        assert!(matches!(
            sampler.update(&ctx, &p, 128, false),
            Some(Update { pages: Ok(_), .. })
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
