//! Offline only. Compare three closed pairs without importing them as desktop tapes.
use super::{
    check_status, decode, exists, local_parent, manifest, parse, read, require, run_id, sha,
    Analysis, Anchor, Fault, MARKER_LIMIT, MAX_RECORD,
};
use crate::{
    analysis::{statistics, Statistics, MAX_ROWS},
    recording::CAP,
};
use astral_sentinel::v1::{Batch, Capability, Catalog, Envelope, Quality, Value, Verification};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    version: u8,
    synthetic: bool,
    pairs: [Pair; 3],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Pair {
    session: String,
    complete: bool,
    cleanup_verified: bool,
    busy_qpc: Vec<[u64; 2]>,
    arms: [Link; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    run: String,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Arm {
    phase: u8,
    session: String,
    run: String,
    manifest_sha256: String,
    package_sha256: String,
    setup_sha256: String,
    pid: u32,
    creation_ticks: String,
    chain: String,
    window_qpc: [u64; 5],
    scene_qpc: Vec<u64>,
    admitted: bool,
    isolated: bool,
    cleanup_verified: bool,
    foreground: bool,
    presenting_owner_verified: bool,
}

fn digest_id(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

struct Measured {
    display: Statistics,
    application: Option<Statistics>,
    rows: usize,
    missing: usize,
    over_period: usize,
    scene_frames: usize,
    pre: u64,
    hz: u64,
}

#[derive(Default)]
struct StudyState {
    context: Option<Json>,
    roles: [Option<Json>; 2],
    tasks: Vec<(u32, String)>,
    last_cleanup: u64,
    spans: Vec<[u64; 2]>,
}

fn text<'a>(b: &'a Batch, key: &str) -> Result<&'a str, Fault> {
    match b
        .samples
        .iter()
        .find(|s| s.id == key && s.quality == Quality::Good)
        .and_then(|s| s.value.as_ref())
    {
        Some(Value::Enumeration(v)) if !v.is_empty() => Ok(v),
        _ => Err(Fault::Invalid),
    }
}

fn interval(b: &Batch, key: &str) -> Result<Option<f64>, Fault> {
    let s = b
        .samples
        .iter()
        .find(|s| s.id == key)
        .ok_or(Fault::Invalid)?;
    match (&s.quality, &s.value) {
        (Quality::Good, Some(Value::Gauge(n))) if *n > 0. => Ok(Some(*n)),
        (Quality::Missing, None) => Ok(None),
        _ => Err(Fault::Invalid),
    }
}

fn matches_or_set(slot: &mut Option<Json>, value: Json) -> Result<(), Fault> {
    if slot.as_ref().is_some_and(|old| old != &value) {
        return Err(Fault::Conflict);
    }
    if slot.is_none() {
        *slot = Some(value);
    }
    Ok(())
}

fn receipt(dir: &Path, link: &Link) -> Result<Arm, Fault> {
    check_status(dir)?;
    let raw = read(&dir.join("arm.json"), 1 << 20)?;
    require(sha(&raw) == link.sha256)?;
    let a: Arm = parse(&raw)?;
    let proof: BTreeMap<String, String> = parse(&read(&dir.join("sequence.json"), MARKER_LIMIT)?)?;
    require(
        a.run == link.run
            && proof.len() == 1
            && proof.get(&a.run) == Some(&a.manifest_sha256)
            && sha(&read(&dir.join("complete.json"), MAX_RECORD)?) == a.manifest_sha256,
    )?;
    Ok(a)
}

impl StudyState {
    fn measure(
        &mut self,
        root: &Path,
        link: &Link,
        session: &str,
        phase: u8,
        synthetic: bool,
    ) -> Result<Measured, Fault> {
        require(run_id(&link.run))?;
        let dir = root.join(&link.run);
        let a = receipt(&dir, link)?;
        let m = manifest(&dir, &a.manifest_sha256)?;
        require(
            a.phase == phase
                && a.session == session
                && a.admitted
                && a.isolated
                && a.cleanup_verified
                && a.foreground
                && a.presenting_owner_verified
                && digest_id(&a.package_sha256)
                && digest_id(&a.setup_sha256)
                && m.conditions.seconds == 22
                && m.sequence_runs.len() == 1
                && m.sequence_runs[0] == a.run
                && m.conditions.v2
                && m.surface_sha256.is_none()
                && m.production.is_none()
                && !exists(&dir.join("surface.json"))?
                && m.pid == a.pid
                && m.creation_ticks == a.creation_ticks,
        )?;
        let task = (a.pid, a.creation_ticks.clone());
        require(!self.tasks.contains(&task))?;
        self.tasks.push(task);
        let [pre, ready, start, end, clean] = a.window_qpc;
        let hz = m.qpc_hz;
        require(
            hz > 0
                && pre > 0
                && pre >= self.last_cleanup
                && a.window_qpc.windows(2).all(|w| w[0] < w[1])
                && (start - ready) / hz >= 10
                && (end - start) == hz.checked_mul(20).ok_or(Fault::Invalid)?
                && (2..=MAX_ROWS).contains(&a.scene_qpc.len())
                && a.scene_qpc.windows(2).all(|w| w[0] < w[1])
                && a.scene_qpc[0] >= ready
                && a.scene_qpc[0] <= start
                && a.scene_qpc.last().is_some_and(|t| *t >= end && *t <= clean),
        )?;
        let scene_frames = a
            .scene_qpc
            .iter()
            .filter(|t| (start..end).contains(*t))
            .count();
        require(
            scene_frames >= 2
                && a.scene_qpc.iter().any(|t| (start..start + hz).contains(t))
                && a.scene_qpc.iter().any(|t| (end - hz..end).contains(t)),
        )?;
        self.last_cleanup = clean;
        let refresh = m.conditions.refresh_hz.ok_or(Fault::Invalid)?;
        let mut stats = Analysis::new(Some(refresh), hz)?;
        let raw = read(&dir.join("complete.json"), MAX_RECORD)?;
        require(sha(&raw) == a.manifest_sha256)?;
        let meta: Json = parse(&raw)?;
        // Neither the admission flag nor the AF-only conflict check proves these.
        require(meta["environment"]["ac"].as_bool() == Some(true))?;
        require(meta["sessionObservation"]["otherPresentMon"].as_bool() == Some(false))?;
        let config = &meta["conditions"];
        require(
            meta["readerSha256"].as_str().is_some_and(digest_id)
                && config["display"].as_u64().is_some()
                && config["uiIntervalMs"].as_u64().is_some_and(|v| v > 0)
                && config["workload"].as_str().is_some_and(|v| !v.is_empty())
                && meta["environment"]
                    .as_object()
                    .is_some_and(|v| !v.is_empty()),
        )?;
        matches_or_set(
            &mut self.roles[phase as usize],
            json!([a.package_sha256, meta["application"]]),
        )?;
        let bytes = read(&dir.join("events.jsonl"), CAP)?;
        require(sha(&bytes) == m.sha256)?;
        let pos = bytes
            .iter()
            .take(MAX_RECORD)
            .position(|b| *b == b'\n')
            .ok_or(Fault::Invalid)?;
        let cat = parse::<Envelope<Catalog>>(&bytes[..pos])?.open()?;
        let evidence = if synthetic {
            Verification::Synthetic
        } else {
            Verification::Observed
        };
        require(
            cat.metrics
                .iter()
                .filter(|d| d.state == Capability::Available)
                .all(|d| d.verification == evidence),
        )?;
        let anchor = Anchor::Task {
            boot: m.boot.clone(),
            id: m.pid,
            creation_ticks: m.creation_ticks,
        };
        let mut displayed = vec![];
        let mut application = vec![];
        let mut prior = 0;
        let mut runtime: Option<String> = None;
        let mut before = false;
        let mut edges = [false; 2];
        let mut mode: Option<String> = None;
        let pid = m.pid.to_string();
        decode(bytes.as_slice(), &mut stats, None, Some(&anchor), |b| {
            require(
                b.stamp.run == a.run
                    && text(b, "ProcessID")? == pid
                    && text(b, "SwapChainAddress")? == a.chain,
            )?;
            let qpc = text(b, "CPUStartQPC")?
                .parse::<u64>()
                .map_err(|_| Fault::Invalid)?;
            require(qpc > prior && qpc >= pre && qpc <= clean)?;
            prior = qpc;
            before |= qpc < start;
            if !(start..end).contains(&qpc) {
                return Ok(());
            }
            // A present with no display interval cannot demonstrate edge coverage.
            let residence = interval(b, "DisplayedTime")?;
            edges[0] |= residence.is_some() && qpc < start + hz;
            edges[1] |= residence.is_some() && qpc >= end - hz;
            let api = text(b, "PresentRuntime")?;
            if runtime.as_deref().is_some_and(|v| v != api) {
                return Err(Fault::Conflict);
            }
            runtime = Some(api.to_owned());
            let path = text(b, "PresentMode")?;
            require(!path.eq_ignore_ascii_case("unknown"))?;
            if mode.as_deref().is_some_and(|v| v != path) {
                return Err(Fault::Conflict);
            }
            mode = Some(path.to_owned());
            displayed.push(residence);
            application.push(if text(b, "FrameType") == Ok("Application") {
                interval(b, "FrameTime")?
            } else {
                None
            });
            Ok(())
        })?;
        stats.finish()?;
        require(before && edges == [true, true] && prior >= end && displayed.len() >= 2)?;
        matches_or_set(
            &mut self.context,
            json!([
                m.boot,
                hz,
                refresh,
                mode,
                runtime,
                a.setup_sha256,
                meta["environment"],
                meta["readerSha256"],
                config
            ]),
        )?;
        let display = statistics(&displayed)?.ok_or(Fault::Unavailable)?;
        require(display.n >= 2)?;
        Ok(Measured {
            rows: displayed.len(),
            missing: displayed.len() - display.n,
            over_period: displayed
                .iter()
                .flatten()
                .filter(|d| **d > 1000. / refresh + 0.1)
                .count(),
            display,
            application: statistics(&application)?,
            scene_frames,
            pre,
            hz,
        })
    }
}

impl Measured {
    fn report(&self) -> Json {
        json!({"rows":self.rows,"missingDisplayedTime":self.missing,"overNominalPeriod":self.over_period,
            "sceneSubmissions":self.scene_frames,"displayed":self.display,"application":self.application})
    }
}

fn aggregate(deltas: [f64; 3]) -> Json {
    let mean = deltas.iter().sum::<f64>() / 3.;
    let sd = (deltas.iter().map(|n| (n - mean).powi(2)).sum::<f64>() / 2.).sqrt();
    json!({"pairs":deltas,"mean":mean,"sampleSd":sd})
}

/// Read a controller's private, final pacing.json. No trace or admission path.
/// Return no comparison if even the last arm is incomplete or incomparable.
pub fn compare(marker: &Path) -> Result<Json, Fault> {
    let root = local_parent(marker, "pacing.json")?;
    check_status(root)?;
    let raw = read(marker, MAX_RECORD)?;
    let study: Study = parse(&raw)?;
    require(study.version == 1)?;
    let mut state = StudyState::default();
    let mut reports = vec![];
    let mut p95 = [0.; 3];
    let mut p99 = [0.; 3];
    let mut cv = [0.; 3];
    let mut episodes = [0.; 3];
    let mut fps = [0.; 3];
    let mut runs = std::collections::BTreeSet::new();
    for (i, pair) in study.pairs.iter().enumerate() {
        require(
            pair.complete
                && pair.cleanup_verified
                && run_id(&pair.session)
                && study.pairs[..i]
                    .iter()
                    .all(|other| other.session != pair.session),
        )?;
        let first = u8::from(i == 1);
        let mut results = vec![];
        for (j, link) in pair.arms.iter().enumerate() {
            require(runs.insert(&link.run))?;
            let phase = first ^ j as u8;
            results.push(state.measure(root, link, &pair.session, phase, study.synthetic)?);
        }
        // The stock desktop watchdog has a tighter bound than T0's lease.
        require(
            u128::from(state.last_cleanup - results[0].pre) <= 170 * u128::from(results[0].hz),
        )?;
        state.spans.push([results[0].pre, state.last_cleanup]);
        let a = &results[first as usize];
        let b = &results[1 - first as usize];
        reports.push(
            json!({"order":if first==0{"AB"}else{"BA"},"phase0":a.report(),"phase1":b.report()}),
        );
        p95[i] = b.display.p95_ms - a.display.p95_ms;
        p99[i] = b.display.p99_ms - a.display.p99_ms;
        fps[i] = b.display.mean_fps - a.display.mean_fps;
        cv[i] = b.display.pacing_cv - a.display.pacing_cv;
        episodes[i] = b.display.episodes_per_min - a.display.episodes_per_min;
    }
    require(
        state.roles[0].as_ref().ok_or(Fault::Invalid)?[0]
            != state.roles[1].as_ref().ok_or(Fault::Invalid)?[0],
    )?;
    for pair in &study.pairs {
        for [lo, hi] in &pair.busy_qpc {
            require(
                lo < hi
                    && state
                        .spans
                        .iter()
                        .all(|[pre, clean]| hi <= pre || lo >= clean),
            )?;
        }
        for link in &pair.arms {
            receipt(&root.join(&link.run), link)?;
        }
    }
    check_status(root)?;
    require(read(marker, MAX_RECORD)? == raw)?;
    Ok(
        json!({"scope":"offline-v2","synthetic":study.synthetic,"studySha256":sha(&raw),
        "pairs":reports,"phase1MinusPhase0":{"displayP95Ms":aggregate(p95),"displayP99Ms":aggregate(p99),
        "meanDisplayFps":aggregate(fps),"displayPacingCv":aggregate(cv),"displayEpisodesPerMinute":aggregate(episodes)}}),
    )
}

#[test]
fn sample_dispersion_uses_three_matched_differences() {
    let result = aggregate([-3., 1., 5.]);
    assert_eq!(result["mean"], 1.);
    assert_eq!(result["sampleSd"], 4.);
}
