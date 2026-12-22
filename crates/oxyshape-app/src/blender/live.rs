//! One live bake at a time. Workers never touch the transport, so dropping
//! the session cancels publication even if contouring has already started.
use std::{
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

use eframe::egui;
use oxyshape_core::{
    Project,
    blender::tandem::{Link, Prepared},
};

use crate::OxyShapeApp;

const POLL: Duration = Duration::from_millis(250);
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct Live {
    last_poll: Option<Instant>,
    observed: Option<Project>,
    due: Option<Instant>,
    worker: Option<Receiver<Result<Prepared, String>>>,
}

impl Live {
    fn observe(&mut self, project: &Project, new_request: bool, now: Instant) {
        if new_request || self.observed.as_ref() != Some(project) {
            self.observed = Some(project.clone());
            self.due = Some(now + SETTLE);
        }
    }

    fn advance(
        &mut self,
        link: &Link,
        folder: &Path,
        now: Instant,
    ) -> Result<Option<String>, String> {
        if let Some(worker) = &self.worker {
            let result = match worker.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => Err("Live bake stopped unexpectedly.".into()),
            };
            self.worker = None;
            // Any newer observation supersedes the completed bake, including its errors.
            if self.due.is_none() {
                let packet = result?;
                match link.commit(packet, folder) {
                    Ok(count) => {
                        return Ok(Some(format!("Live sync · Published {count} triangles")));
                    }
                    Err(_) if link.changed(folder)? => return Ok(None),
                    Err(error) => return Err(error),
                }
            }
        }

        if self.due.is_some_and(|due| now >= due) {
            let project = self.observed.clone().expect("scheduled a project");
            if project.is_empty() {
                return Err(
                    "The stack has no surface. The last Blender result is unchanged.".into(),
                );
            }
            self.due = None;
            let link = link.clone();
            let (tx, rx) = mpsc::channel();
            self.worker = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(link.prepare(&project));
            });
            return Ok(Some("Live sync · Baking changes…".into()));
        }
        Ok(None)
    }
}

impl OxyShapeApp {
    pub(crate) fn poll_live(&mut self, ctx: &egui::Context) {
        let Some(mut live) = self.blender.live.take() else {
            return;
        };
        let now = Instant::now();
        let ready = live
            .last_poll
            .is_none_or(|last| now.duration_since(last) >= POLL);
        ctx.request_repaint_after(POLL);
        if !ready
            || self.gesture.is_some()
            || self.viewport_drag.is_some()
            || self.bake.is_some()
            || self.rename.is_some()
            || self.pending.is_some()
            || !self.recipes.is_empty()
            || self.references.busy()
            || ctx.text_edit_focused()
            || ctx.input(|i| i.pointer.any_down())
            || egui::DragAndDrop::has_any_payload(ctx)
        {
            self.blender.live = Some(live);
            return;
        }
        live.last_poll = Some(now);
        match self.sync_once(&mut live, now) {
            Ok(message) => {
                if let Some(message) = message {
                    self.status = Ok(message);
                }
                self.blender.live = Some(live);
            }
            Err(error) => self.status = Err(format!("Live sync paused. {error}")),
        }
        ctx.request_repaint();
    }

    fn sync_once(&mut self, live: &mut Live, now: Instant) -> Result<Option<String>, String> {
        let folder = self
            .blender
            .folder
            .clone()
            .ok_or("Choose a bridge folder.")?;
        let changed = self
            .blender
            .link
            .as_ref()
            .ok_or("Pull changes first.")?
            .changed(&folder)?;
        if changed {
            self.pull_tandem(false)?;
        }
        live.observe(&self.doc.current.project, changed, now);
        live.advance(self.blender.link.as_ref().unwrap(), &folder, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_settled_snapshot_is_due() {
        let mut live = Live::default();
        let mut project = Project::default();
        let now = Instant::now();
        live.observe(&project, false, now);
        live.observe(&project, false, now + POLL);
        assert_eq!(live.due, Some(now + SETTLE));

        project.rows.pop();
        live.observe(&project, false, now + POLL);
        assert_eq!(live.due, Some(now + POLL + SETTLE));
        assert_eq!(live.observed.as_ref(), Some(&project));

        // After scheduling a bake, idle polls must not cause a feedback loop.
        live.due = None;
        live.observe(&project, false, now + SETTLE);
        assert_eq!(live.due, None);
        // A new ticket still needs an acknowledgement for identical geometry.
        live.observe(&project, true, now + SETTLE);
        assert_eq!(live.due, Some(now + SETTLE * 2));
    }
}
