//! Read a user-selected T4 sequence as a unit. No trace, child process or writes.
//! Digests detect damage. They do not authenticate whoever supplied the files.
use crate::{
    analysis::Analysis,
    recording::{decode, io_fault, MAX_RECORD},
};
use astral_sentinel::v1::{Anchor, Fault};
use serde::{de::DeserializeOwned, Deserialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path},
};

mod production;
const CONSOLE: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
const TAPE_LIMIT: usize = 8 << 20;
const MARKER_LIMIT: usize = 1024;

/// A regenerated Sentinel v1 Tape and the lowercase SHA-256 of its exact bytes.
#[derive(Debug)]
pub struct VerifiedTape {
    pub run: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    run: String,
    sequence_runs: Vec<String>,
    boot: String,
    pid: u32,
    creation_ticks: String,
    complete: bool,
    console_sha256: String,
    console_exit_code: i32,
    trace_released: bool,
    session_observation: Session,
    sha256: String,
    qpc_hz: u64,
    conditions: Conditions,
    surface_sha256: Option<String>,
    production: Option<production::Report>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    own_observed: bool,
    conflict: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conditions {
    refresh_hz: Option<f64>,
    seconds: u32,
    v2: bool,
}

fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn parse<T: DeserializeOwned>(data: &[u8]) -> Result<T, Fault> {
    serde_json::from_slice(data).map_err(|_| Fault::Invalid)
}
fn require(ok: bool) -> Result<(), Fault> {
    if ok {
        Ok(())
    } else {
        Err(Fault::Invalid)
    }
}
fn run_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn plain(path: &Path, directory: bool) -> Result<(), Fault> {
    let m = fs::symlink_metadata(path).map_err(io_fault)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(Fault::Denied);
        } // reparse point
    }
    require(if directory { m.is_dir() } else { m.is_file() })
}
fn read(path: &Path, cap: usize) -> Result<Vec<u8>, Fault> {
    plain(path, false)?;
    let file = File::open(path).map_err(io_fault)?;
    let size = file.metadata().map_err(io_fault)?.len();
    if size > cap as u64 {
        return Err(Fault::Exhausted);
    }
    let mut data = Vec::with_capacity(size as usize);
    file.take(cap as u64 + 1)
        .read_to_end(&mut data)
        .map_err(io_fault)?;
    require(!data.is_empty() && data.len() as u64 == size)?;
    Ok(data)
}
fn exists(path: &Path) -> Result<bool, Fault> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io_fault(e)),
    }
}
fn check_status(dir: &Path) -> Result<(), Fault> {
    plain(dir, true)?;
    if exists(&dir.join("excluded.json"))? || exists(&dir.join("incomplete.json"))? {
        return Err(Fault::Conflict);
    }
    Ok(())
}

fn manifest(dir: &Path, expected: &str) -> Result<Manifest, Fault> {
    check_status(dir)?;
    let raw = read(&dir.join("complete.json"), MAX_RECORD)?;
    require(sha(&raw) == expected)?;
    let m: Manifest = parse(&raw)?;
    require(
        m.complete
            && m.trace_released
            && m.console_exit_code == 0
            && m.console_sha256 == CONSOLE
            && m.session_observation.own_observed
            && !m.session_observation.conflict
            && (1..=60).contains(&m.conditions.seconds)
            && m.pid > 0
            && dir.file_name().and_then(|v| v.to_str()) == Some(&m.run),
    )?;
    // Only original start fields may be compared. The capture appends outcome fields later.
    let start: serde_json::Value = parse(&read(&dir.join("start.json"), MAX_RECORD)?)?;
    let end: serde_json::Value = parse(&raw)?;
    require(
        start["complete"] == false
            && [
                "run",
                "boot",
                "pid",
                "creationTicks",
                "conditions",
                "qpcHz",
                "consoleSha256",
                "readerSha256",
                "startedUtcUs",
                "application",
                "environment",
            ]
            .iter()
            .all(|key| {
                start
                    .get(key)
                    .is_some_and(|v| !v.is_null() && v == &end[key])
            }),
    )?;
    Ok(m)
}

fn export(dir: &Path, m: Manifest) -> Result<VerifiedTape, Fault> {
    let mut stats = Analysis::new(m.conditions.refresh_hz, m.qpc_hz)?;
    let task = Anchor::Task {
        boot: m.boot.clone(),
        id: m.pid,
        creation_ticks: m.creation_ticks.clone(),
    };
    let mut evidence = match (&m.surface_sha256, &m.production) {
        (Some(hash), Some(_)) => {
            let surface = read(&dir.join("surface.json"), 16384)?;
            require(sha(&surface) == *hash)?;
            Some(production::Evidence::new(&surface, &m)?)
        }
        (None, None) if m.sequence_runs.len() == 1 && !exists(&dir.join("surface.json"))? => None,
        _ => return Err(Fault::Invalid),
    };
    // Tape is limited to 8 MiB. Allow room for the individual JSONL envelopes.
    let source = read(&dir.join("events.jsonl"), 2 * TAPE_LIMIT)?;
    require(sha(&source) == m.sha256)?;
    let bytes = decode(
        source.as_slice(),
        &mut stats,
        Some(&m.run),
        Some(&task),
        |batch| {
            if let Some(proof) = &mut evidence {
                proof.push(batch, &m)?;
            }
            Ok(())
        },
    )?
    .ok_or(Fault::Invalid)?;
    stats.finish()?;
    if let Some(proof) = evidence {
        proof.finish(&m)?;
    }
    let sha256 = sha(&bytes);
    let saved = dir.join("explorer.json");
    if exists(&saved)? {
        require(sha(&read(&saved, TAPE_LIMIT)?) == sha256)?;
    }
    Ok(VerifiedTape {
        run: m.run,
        bytes,
        sha256,
    })
}

pub mod pacing;

fn local_parent<'a>(marker: &'a Path, name: &str) -> Result<&'a Path, Fault> {
    require(
        marker.is_absolute()
            && marker.file_name() == Some(name.as_ref())
            && !marker
                .components()
                .any(|c| matches!(c, Component::ParentDir)),
    )?;
    #[cfg(windows)]
    require(
        matches!(marker.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_))),
    )?;
    let dir = marker.parent().ok_or(Fault::Invalid)?;
    for ancestor in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        plain(ancestor, true)?;
    }
    Ok(dir)
}

/// The host supplies an absolute local sequence.json path from its native picker.
/// Only fixed filenames in the first run and its declared sibling are read.
/// No historical, single-manifest or raw-stream fallback. Call off the UI thread.
pub fn open_sequence(marker: &Path) -> Result<Vec<VerifiedTape>, Fault> {
    let dir = local_parent(marker, "sequence.json")?;
    let root = dir.parent().ok_or(Fault::Invalid)?;
    let first = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(Fault::Invalid)?;
    require(run_id(first))?;
    let receipt = read(marker, MARKER_LIMIT)?;
    let hashes: BTreeMap<String, String> = parse(&receipt)?;
    require((1..=2).contains(&hashes.len()) && hashes.contains_key(first))?;
    let m = manifest(dir, &hashes[first])?;
    let runs = m.sequence_runs.clone();
    require(
        runs.len() == hashes.len()
            && runs[0] == first
            && runs.iter().all(|id| run_id(id) && hashes.contains_key(id))
            && (runs.len() == 1 || runs[0] != runs[1]),
    )?;
    let mut tapes = vec![export(dir, m)?];
    if let Some(second) = runs.get(1) {
        let sibling = root.join(second);
        let m = manifest(&sibling, &hashes[second])?;
        require(m.sequence_runs == runs)?;
        tapes.push(export(&sibling, m)?);
    }
    // A late exclusion or a changed receipt must invalidate even the first tape.
    for run in &runs {
        let base = root.join(run);
        check_status(&base)?;
        require(sha(&read(&base.join("complete.json"), MAX_RECORD)?) == hashes[run])?;
    }
    require(read(marker, MARKER_LIMIT)? == receipt)?;
    Ok(tapes)
}
