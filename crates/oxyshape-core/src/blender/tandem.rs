//! The Blender source and the OxyShape result travel separately. A reply
//! belongs to one source revision, never to a filename or object name alone.
use std::{fs, io::Read, path::Path};

use serde::{Deserialize, Serialize};

use super::{LIMIT, decode, encode, read_slot, validate, write_slot};
use crate::{MeshBase, Project, Row};

const REQUEST: &str = "tandem-source.oxybridge";
const RESULT: &str = "tandem-result.oxybridge";
const INPUT: &[u8; 8] = b"BL2OXY\x02\0";
const OUTPUT: &[u8; 8] = b"OXY2BL\x02\0";
const MAX_JSON: usize = 512 * 1024;
const HEADER: usize = 12;

#[derive(Debug, PartialEq, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    link: String,
    revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    ticket: Ticket,
    edits: Option<Edits>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edits {
    original: Vec<Row>,
    updated: Vec<Row>,
}

#[derive(Serialize)]
struct Reply<'a> {
    ticket: &'a Ticket,
    rows: &'a [Row],
}

#[derive(Clone)]
pub struct Link {
    ticket: Ticket,
    source: Option<MeshBase>,
}

/// A worker can prepare a result, but only the still-active editor may publish it.
pub struct Prepared {
    ticket: Ticket,
    bytes: Vec<u8>,
    count: usize,
}

impl Link {
    pub fn id(&self) -> &str {
        &self.ticket.link[..8]
    }

    pub fn uses_mesh(&self) -> bool {
        self.source.is_some()
    }

    pub fn publish(&self, project: &Project, folder: &Path) -> Result<usize, String> {
        let packet = self.prepare(project)?;
        self.commit(packet, folder)
    }

    pub fn prepare(&self, project: &Project) -> Result<Prepared, String> {
        if self.source.is_some() && self.source != project.source {
            return Err("The linked base has changed. Pull the Blender source again.".into());
        }
        let json = serde_json::to_vec(&Reply {
            ticket: &self.ticket,
            rows: &project.rows,
        })
        .map_err(|e| e.to_string())?;
        if json.len() > MAX_JSON {
            return Err("The tandem stack exceeds the transfer limit.".into());
        }
        let (mesh, count) = encode(project)?;
        let mut bytes = Vec::with_capacity(HEADER + json.len() + mesh.len());
        bytes.extend(OUTPUT);
        bytes.extend((json.len() as u32).to_le_bytes());
        bytes.extend(json);
        bytes.extend(mesh);
        Ok(Prepared {
            ticket: self.ticket.clone(),
            bytes,
            count,
        })
    }

    /// Check the small request envelope without converting a mesh on every poll.
    pub fn changed(&self, folder: &Path) -> Result<bool, String> {
        #[derive(Deserialize)]
        struct Envelope {
            ticket: Ticket,
        }
        let path = folder.join(REQUEST);
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > (HEADER + MAX_JSON + LIMIT) as u64 {
            return Err("Invalid tandem source file.".into());
        }
        let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut header = [0; HEADER];
        file.read_exact(&mut header).map_err(|e| e.to_string())?;
        let len = json_len(&header)?;
        let mut json = vec![0; len];
        file.read_exact(&mut json).map_err(|e| e.to_string())?;
        let envelope: Envelope = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        Ok(envelope.ticket != self.ticket)
    }

    pub fn commit(&self, packet: Prepared, folder: &Path) -> Result<usize, String> {
        if packet.ticket != self.ticket || self.changed(folder)? {
            return Err("Blender sent another revision. Pull the latest changes first.".into());
        }
        write_slot(&folder.join(RESULT), &packet.bytes).map_err(|e| e.to_string())?;
        Ok(packet.count)
    }
}

fn json_len(bytes: &[u8]) -> Result<usize, String> {
    if bytes.len() < HEADER || !bytes.starts_with(INPUT) {
        return Err("Unsupported Blender tandem request.".into());
    }
    let len = u32::from_le_bytes(bytes[8..HEADER].try_into().unwrap()) as usize;
    if len > MAX_JSON {
        return Err("Invalid tandem request length.".into());
    }
    Ok(len)
}

fn read_request(folder: &Path) -> Result<(Request, Option<MeshBase>), String> {
    let path = folder.join(REQUEST);
    if !path.is_file() {
        return Err("Start a tandem link in Blender in this folder first.".into());
    }
    let bytes = read_slot(&path, HEADER + MAX_JSON + LIMIT)?;
    let len = json_len(&bytes)?;
    if HEADER + len > bytes.len() {
        return Err("Invalid tandem request length.".into());
    }
    let (json, mesh) = bytes[HEADER..].split_at(len);
    let request: Request =
        serde_json::from_slice(json).map_err(|e| format!("Invalid tandem request: {e}"))?;
    for token in [&request.ticket.link, &request.ticket.revision] {
        if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid Blender tandem ID.".into());
        }
    }
    let source = if mesh.is_empty() {
        None
    } else {
        decode(mesh)?.source
    };
    Ok((request, source))
}

/// Make a candidate before touching history. Blender can edit the stack
/// only against its exact starting rows. Other document fields stay local.
pub fn pull(
    project: &Project,
    folder: &Path,
    current: Option<&Link>,
) -> Result<(Project, Link), String> {
    let (request, source) = read_request(folder)?;
    let ticket = request.ticket;
    if let Some(link) = current
        && (ticket.link != link.ticket.link || link.uses_mesh() != source.is_some())
    {
        return Err("This folder contains a different Blender link. Disconnect first.".into());
    }
    let mut next = project.clone();
    if source.is_some() && source != next.source {
        next.source = source.clone();
    }
    if let Some(edits) = request.edits
        && current.is_none_or(|link| link.ticket != ticket)
        && next.rows != edits.updated
    {
        if next.rows != edits.original {
            return Err("Both stacks changed. In Blender, choose Discard stack edits to keep the OxyShape rows.".into());
        }
        next.rows = edits.updated;
    }
    validate(&next)?;
    Ok((next, Link { ticket, source }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn request(folder: &Path, id: &str, revision: &str, edits: serde_json::Value) {
        let body = serde_json::to_vec(&json!({
            "ticket": {"link":id.repeat(32), "revision":revision.repeat(32)}, "edits":edits
        }))
        .unwrap();
        let mut bytes = INPUT.to_vec();
        bytes.extend((body.len() as u32).to_le_bytes());
        bytes.extend(body);
        fs::write(folder.join(REQUEST), bytes).unwrap();
    }

    #[test]
    fn revisions_are_applied_once_and_late_replies_cannot_replace_a_result() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let project = Project {
            bake_resolution: 32,
            ..Project::default()
        };
        request(folder, "a", "1", json!(null));
        let (unchanged, first) = pull(&project, folder, None).unwrap();
        assert_eq!(project, unchanged);
        first.publish(&project, folder).unwrap();
        let original = fs::read(folder.join(RESULT)).unwrap();
        assert!(original.starts_with(OUTPUT));
        let mut edited = project.clone();
        edited.rows.pop();
        request(
            folder,
            "a",
            "2",
            json!({"original": project.rows, "updated": edited.rows}),
        );
        assert!(first.publish(&project, folder).is_err());
        assert_eq!(fs::read(folder.join(RESULT)).unwrap(), original);
        let (applied, second) = pull(&project, folder, Some(&first)).unwrap();
        assert_eq!(edited, applied);
        let mut local = applied;
        local.rows.clear();
        assert!(pull(&local, folder, Some(&first)).is_err());
        assert_eq!(pull(&local, folder, Some(&second)).unwrap().0, local);
        request(folder, "b", "3", json!(null));
        assert!(pull(&project, folder, Some(&second)).is_err());
    }

    #[test]
    fn late_worker_cannot_publish_into_a_new_revision_or_another_link() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let project = Project {
            bake_resolution: 32,
            ..Project::default()
        };
        request(folder, "a", "1", json!(null));
        let (_, link) = pull(&project, folder, None).unwrap();
        assert!(!link.changed(folder).unwrap());
        let stale = link.prepare(&project).unwrap();
        assert!(!folder.join(RESULT).exists());
        request(folder, "a", "2", json!(null));
        assert!(link.changed(folder).unwrap());
        let (_, next) = pull(&project, folder, Some(&link)).unwrap();
        assert!(next.commit(stale, folder).is_err());
        let newer = next.prepare(&project).unwrap();
        request(folder, "b", "2", json!(null));
        assert!(next.commit(newer, folder).is_err());
        assert!(!folder.join(RESULT).exists());
        fs::write(folder.join(REQUEST), b"partial").unwrap();
        assert!(next.changed(folder).is_err());
    }

    #[test]
    fn malformed_or_invalid_updates_are_rejected_before_installing() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let project = Project::default();
        request(folder, "g", "0", json!(null));
        assert!(pull(&project, folder, None).is_err());
        let mut rows = json!(project.rows);
        rows[0]["primitive"]["center"][1] = json!(10001);
        request(
            folder,
            "a",
            "0",
            json!({"original":project.rows, "updated":rows}),
        );
        assert!(pull(&project, folder, None).is_err());
        let path = folder.join(REQUEST);
        for size in [0, 1, u32::MAX] {
            let mut bytes = INPUT.to_vec();
            bytes.extend(size.to_le_bytes());
            fs::write(&path, bytes).unwrap();
            assert!(pull(&project, folder, None).is_err());
        }
        assert!(!folder.join(RESULT).exists());
    }
}
