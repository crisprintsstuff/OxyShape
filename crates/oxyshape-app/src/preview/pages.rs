//! Two independent page sets keep the draft and settled contours resident.
//! The renderer owns the uploaded buffers. Here we only keep their IDs.
use std::collections::{BTreeMap, HashSet};

use oxy_render::{DrawItem, DrawKind};
use oxyshape_core::Mesh;

use super::sampled::Update;

#[derive(Default)]
pub(super) struct Pages {
    tiers: [BTreeMap<[i32; 3], u64>; 2],
    next_id: u64,
    pub items: Vec<DrawItem>,
}

impl Pages {
    pub fn apply(
        &mut self,
        update: Update,
        mut upload: impl FnMut(u64, &mut Mesh),
    ) -> Option<String> {
        let pages = &mut self.tiers[update.tier as usize];
        self.items.clear();
        let delta = match update.pages {
            Ok(delta) => delta,
            Err(message) => {
                pages.clear();
                return Some(message);
            }
        };
        if delta.reset {
            pages.clear();
        }
        for (origin, mesh) in delta.updates {
            if let Some(mut mesh) = mesh {
                // Replacement meshes may have matching version counters
                // despite different indices. Give each upload a fresh ID.
                self.next_id += 1;
                upload(self.next_id, &mut mesh);
                pages.insert(origin, self.next_id);
            } else {
                pages.remove(&origin);
            }
        }
        self.items.extend(pages.values().map(|&id| DrawItem {
            id,
            // All pages belong to one surface. Never dim sibling pages.
            active: true,
            kind: DrawKind::Piece,
            material: 0,
            instances: None,
            wireframe: false,
            color_map: false,
            fur_colors: None,
            glass: None,
        }));
        self.items
            .is_empty()
            .then(|| "No surface at this resolution".into())
    }

    pub fn resident(&self) -> HashSet<u64> {
        self.tiers
            .iter()
            .flat_map(|tier| tier.values().copied())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::sampled::Tier::{Draft, Settled};
    use oxyshape_core::PreviewPages;

    #[test]
    fn only_changed_pages_upload_and_each_tier_owns_its_buffers() {
        let mut pages = Pages::default();
        let mut uploads = vec![];
        let mut upload = |id, _: &mut Mesh| uploads.push(id);
        let update = |tier, reset, changes: &[(i32, bool)]| Update {
            tier,
            pages: Ok(PreviewPages {
                reset,
                updates: changes
                    .iter()
                    .map(|&(x, present)| ([x, 0, 0], present.then(|| Mesh::new(vec![], vec![]))))
                    .collect(),
            }),
        };
        let ids = |p: &Pages| p.items.iter().map(|item| item.id).collect::<Vec<_>>();
        pages.apply(
            update(Settled, true, &[(0, true), (32, true), (64, true)]),
            &mut upload,
        );
        assert!(pages.items.iter().all(|item| item.active));
        assert_eq!(ids(&pages), [1, 2, 3]);
        pages.apply(update(Draft, true, &[(0, true)]), &mut upload);
        assert_eq!(ids(&pages), [4]);
        pages.apply(
            update(Settled, false, &[(32, false), (64, true)]),
            &mut upload,
        );
        assert_eq!(ids(&pages), [1, 5]);
        assert_eq!(pages.resident(), HashSet::from([1, 4, 5]));
        pages.apply(update(Draft, false, &[]), &mut upload);
        assert_eq!(ids(&pages), [4]);
        pages.apply(update(Settled, true, &[(32, true)]), &mut upload);
        assert_eq!(pages.resident(), HashSet::from([4, 6]));
        assert!(
            pages
                .apply(update(Settled, false, &[(32, false)]), &mut upload)
                .is_some()
        );
        assert!(pages.items.is_empty());
        assert_eq!(pages.resident(), HashSet::from([4]));
        let error = Update {
            tier: Draft,
            pages: Err("failed".into()),
        };
        assert_eq!(pages.apply(error, &mut upload).as_deref(), Some("failed"));
        assert!(pages.resident().is_empty());
        assert_eq!(uploads, [1, 2, 3, 4, 5, 6]);
    }
}
