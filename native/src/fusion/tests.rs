use super::*;
use crate::archive::{echo_path, policy, Archive};
use crate::store::{erase, Limits};
use astral_sentinel::admission::RESERVE;

mod profiling;

fn fixture() -> (Fusion, Conditions) {
    let mut f = Fusion::new(
        Directory::default(),
        Selection::default(),
        Permit::default(),
        32 << 20,
        Cancellation::default(),
    )
    .unwrap();
    let c = Conditions {
        approved: [Activity::Storage].into(),
        free: Some([RESERVE + (128 << 20); 2]),
        ..Default::default()
    };
    f.leases(&c).unwrap();
    (f, c)
}
#[test]
fn host_resource_conflict_revocation_and_recovery() {
    let (mut f, mut c) = fixture();
    assert_eq!(
        f.host
            .reserve_host(background(SECOND, 1, &["pdh.windows.disk"]), &c),
        Err(Fault::Conflict)
    );
    let mut b = background(SECOND, 1, &["sensor.low-level"]);
    b.activities.insert(Activity::LowLevel);
    assert_eq!(f.host.reserve_host(b, &c), Err(Fault::Denied));
    let old = f.core.unwrap();
    assert!(f.storage.is_some());
    c.free = Some([RESERVE + (32 << 20), RESERVE + (128 << 20)]);
    f.leases(&c).unwrap();
    assert!(f.storage.is_none() && f.host.host_valid(old, &c));
    assert_eq!(f.permit.load(Ordering::Acquire), 0);
    c.free = Some([RESERVE + (128 << 20); 2]);
    f.stamp.mono_us += TTL;
    f.stamp.utc_us += TTL;
    f.leases(&c).unwrap();
    assert_ne!(f.core.unwrap(), old);
    assert!(f.storage.is_some());
    assert!(!f.host.host_valid(old, &c));
}

#[test]
fn missing_worker_isolated_from_core() {
    let (mut f, c) = fixture();
    f.install = std::env::temp_dir()
        .join("astral-missing-workers")
        .join("absent");
    assert_eq!(f.start(Source::Pnp, &c), Err(Fault::Dependency));
    f.retire(Source::Pnp, Fault::Dependency);
    assert!(f
        .providers()
        .iter()
        .any(|r| r.provider == "graphics.pnp" && r.retry_ms.is_some()));
    assert!(f.host.host_valid(f.core.unwrap(), &c));
}

#[test]
fn host_projection_and_replacement() {
    let (mut f, c) = fixture();
    let mut b = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
    b.put("busy", "Load", "cpu", "%", "PDH", Ok(20.));
    let n = f.snapshot(&b, &c).unwrap();
    f.record(n).unwrap();
    assert_eq!(f.snapshot(&b, &c), Err(Fault::Conflict));
    let rev = f.projection.directory.manifest().unwrap()[0].revision;
    assert!(f
        .projection
        .directory
        .latest(CORE, rev, "busy")
        .unwrap()
        .is_some());
    f.stamp.mono_us += SECOND;
    f.stamp.utc_us += SECOND;
    f.leases(&c).unwrap();
    let mut b = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
    b.put(
        "busy",
        "Load",
        "replacement",
        "%",
        "PDH",
        Err(metrics::Quality::Reset),
    );
    let n = f.snapshot(&b, &c).unwrap();
    let r = f.record(n).unwrap();
    assert!(r.batch.gap && r.batch.samples[0].value.is_none());
    assert_eq!(r.batch.generation, 2);
    assert!(f.projection.directory.latest(CORE, rev, "busy").is_err());
    let u = f.read(Subscription::default()).unwrap().body;
    assert_eq!(u.frames.len(), 2);
    assert_eq!(u.cursor, 2);
    assert_eq!(u.frames[0].catalog.as_ref().unwrap().generation, 1);
    assert_eq!(u.frames[1].catalog.as_ref().unwrap().generation, 2);
    let core = u.providers.iter().find(|p| p.provider == CORE).unwrap();
    assert_eq!(core.policy_us, Some(SECOND));
    assert_eq!(core.spacing_us, None);
    let previous = &u.frames[1].batch;
    let mut next = previous.clone();
    next.sequence += 1;
    next.stamp.mono_us += 1_031_000;
    next.stamp.utc_us += 1_031_000;
    next.gap = false;
    assert_eq!(spacing_us(previous, &next), Some(1_031_000));
    next.gap = true;
    assert_eq!(spacing_us(previous, &next), None);
    next.gap = false;
    next.stamp.run.push('x');
    assert_eq!(spacing_us(previous, &next), None);
}

/// Only an explicit, privately supplied recording is opened. Preserve the
/// recorded verification level. Exercise ingestion, shutdown and reopen.
#[test]
#[ignore = "a private native.jsonl and admitted storage on both volumes are required"]
fn recorded_restart() {
    replay_phase1(Replay::Direct);
}

enum Replay {
    Direct,
    Write,
    Reopen(u32),
}

#[test]
#[ignore = "private Phase 1 recording, isolated TEMP and admitted storage required"]
fn queued_restart() {
    if std::env::var_os("AF_QUEUED_CHILD").is_some() {
        replay_phase1(Replay::Write);
        return;
    }
    // Only the child can submit records. The reader starts after the writer
    // has joined and its entire process has exited successfully.
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "fusion::tests::queued_restart",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("AF_QUEUED_CHILD", "1")
        .spawn()
        .unwrap();
    let pid = child.id();
    assert!(child.wait().unwrap().success());
    replay_phase1(Replay::Reopen(pid));
}

fn replay_phase1(mode: Replay) {
    use crate::runtime::tests::{write_recording, ReplayQueue};
    let path = std::env::var_os("AF_PHASE1_REPLAY").expect("Recording required");
    let file = std::fs::File::open(path).unwrap();
    assert!(file.metadata().unwrap().len() <= 2 << 20);
    let mut data = vec![];
    use std::io::Read;
    file.take(2 << 20).read_to_end(&mut data).unwrap();
    let frames: Vec<metrics::Batch> = data
        .split(|b| *b == 10)
        .filter(|v| !v.is_empty())
        .map(|l| serde_json::from_slice(l).unwrap())
        .collect();
    assert!((1..=32).contains(&frames.len()));
    let dir = std::env::temp_dir();
    let path = match mode {
        Replay::Direct => dir.join(format!(
            "af-t10-{}-{}.sqlite",
            std::process::id(),
            metrics::ticks()
        )),
        Replay::Write => dir.join(format!("af-queue-{}.sqlite", std::process::id())),
        Replay::Reopen(pid) => dir.join(format!("af-queue-{pid}.sqlite")),
    };
    assert!(!path.exists());
    assert_eq!(
        echo_path(&path).try_exists().unwrap(),
        matches!(mode, Replay::Reopen(_))
    );
    let limits = Limits { days: 7, mib: 16 };
    let mut f = Fusion::new(
        Directory::default(),
        Selection::default(),
        Permit::default(),
        policy(limits).reservation(),
        Cancellation::default(),
    )
    .unwrap();
    f.leases(&conditions()).unwrap();
    assert!(f.storage.is_some());
    let mut pending = Vec::new();
    let mut archive = Archive::new(path.clone(), limits, f.permit.clone());
    // Keep real disk admission on the host clock. Replay only recorded
    // batches in a separate historical clock domain, with no live sampler.
    let mut replay = Fusion::new(
        Directory::default(),
        Selection::default(),
        Permit::default(),
        0,
        Cancellation::default(),
    )
    .unwrap();
    let (_, initial) = phase1::decode(
        &serde_json::to_vec(&frames[0]).unwrap(),
        "phase1.recording",
        1,
    )
    .unwrap();
    replay.host = Runtime::new(
        Hub::new(32, 8 << 20).unwrap(),
        Scheduler::new(1).unwrap(),
        initial.stamp,
    )
    .unwrap();
    let c = Conditions::default();
    // Some Phase 1 startup intervals are below one second. The replay
    // reservation never authorizes live polling.
    let id = replay
        .host
        .reserve_host(background(100_000, 8192, &[]), &c)
        .unwrap();
    replay.core = Some(id);
    let mut updates = vec![];
    let mut history = vec![];
    let mut saved = vec![];
    let mut count = 0;
    let mut nulls = 0;
    let mut generation = 1;
    for b in &frames {
        let (mut cat, mut batch) = phase1::decode(
            &serde_json::to_vec(b).unwrap(),
            "phase1.recording",
            generation,
        )
        .unwrap();
        if replay.host.hub().discover(CORE).is_ok_and(|c| c != &cat) {
            generation += 1;
            cat.generation = generation;
            batch.generation = generation;
        }
        replay.stamp = batch.stamp.clone();
        replay.host.advance(replay.stamp.clone(), &c).unwrap();
        let cursor = replay.host.publish(id, &c, cat, batch).unwrap();
        let record = replay.record(cursor).unwrap();
        let measured = &record.batch;
        let mut update = replay
            .read(Subscription {
                run: replay.stamp.run.clone(),
                after: cursor - 1,
                known: updates
                    .last()
                    .map_or_else(BTreeMap::new, |previous: &Envelope<Update>| {
                        BTreeMap::from([(
                            CORE.to_owned(),
                            previous.body.frames[0].batch.generation,
                        )])
                    }),
            })
            .unwrap();
        update.body.mono_us = replay.stamp.mono_us;
        updates.push(update);
        for s in &measured.samples {
            let m = &b.metrics[&s.id];
            assert_eq!(s.value, m.value.map(Value::Gauge));
            assert_eq!(
                replay.host.hub().descriptor(CORE, &s.id).unwrap().unit,
                m.unit
            );
            count += 1;
            nulls += usize::from(m.value.is_none());
        }
        saved.push(measured.clone());
        match mode {
            Replay::Direct => archive.append(&[record]).unwrap(),
            Replay::Write => pending.push(record),
            Replay::Reopen(_) => (),
        }
    }
    drop(archive);
    if matches!(mode, Replay::Write) {
        write_recording(path, limits, f.permit.clone(), pending);
        return;
    }
    let reader = matches!(mode, Replay::Reopen(_))
        .then(|| ReplayQueue::new(path.clone(), limits, f.permit.clone()));
    let mut db = Archive::new(path.clone(), limits, f.permit.clone());
    let mut restored = std::collections::BTreeSet::new();
    for id in frames
        .iter()
        .flat_map(|b| b.metrics.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let start = frames[0].utc * 1000 - 1;
        let end = frames.last().unwrap().utc * 1000;
        let page = match &reader {
            Some(queue) => queue.series(id, start, end),
            None => db.series(CORE, id, start, end).unwrap(),
        };
        assert!(!page.truncated);
        for group in &page.epochs {
            for b in &group.batches {
                let orig = saved
                    .iter()
                    .find(|x| {
                        x.sequence == b.sequence
                            && x.stamp == b.stamp
                            && x.generation == b.generation
                    })
                    .unwrap();
                assert_eq!(
                    orig.samples.iter().find(|s| s.id == *id).unwrap(),
                    &b.samples[0]
                );
                assert_eq!(orig.gap, b.gap);
                assert_eq!(b.samples.len(), 1);
                assert!(restored.insert((id, b.generation, b.sequence, b.stamp.mono_us)));
            }
        }
        history.push(page);
    }
    assert_eq!(count, restored.len());
    drop(db);
    if let Some(queue) = reader {
        let status = queue.close();
        assert_eq!((status.saved, status.dropped, status.faults), (0, 0, 0));
    }
    explorer(&replay, &updates, &history, count, nulls);
    eprintln!(
        "T9 checked live projection and reopened {} batches / {} samples / {} nulls / {} epochs / {} bytes",
        frames.len(),
        count,
        nulls,
        generation,
        echo_path(&path).metadata().unwrap().len()
    );
    erase(&echo_path(&path)).unwrap();
}

#[test]
fn low_level_sources_stay_held_across_profiles() {
    use astral_hardware::Source as Hardware;
    let (mut f, c) = fixture();
    let shared = ["sensor.low-level", "storage.health"];
    assert_eq!(Hardware::Hwinfo.resources(), shared);
    assert_eq!(Hardware::Libre.resources(), shared);
    assert_eq!(Hardware::Storage.resources(), ["storage.health"]);
    assert!(Hardware::Platform.resources().is_empty());
    for profile in [
        Profile::Dormant,
        Profile::Passive,
        Profile::Standard,
        Profile::Graphics,
        Profile::Engineering,
        Profile::Gaming,
        Profile::Benchmark,
        Profile::DeepTrace,
        Profile::Microarchitecture,
        Profile::Forensic,
        Profile::Custom,
    ] {
        for sensors in [false, true] {
            f.policy = Selection {
                profile,
                sensors,
                ..Default::default()
            }
            .policy()
            .unwrap();
            let rows = f.providers();
            for (s, hw) in [
                (Source::Hwinfo, Hardware::Hwinfo),
                (Source::Storage, Hardware::Storage),
            ] {
                assert_eq!(s.id(), hw.id());
                assert!(s.restricted() && !s.manual());
                assert_eq!(f.start(s, &c), Err(Fault::Denied));
                assert!(matches!(f.read_once(s), Err(Fault::Denied)));
                let row = rows.iter().find(|r| r.provider == hw.id()).unwrap();
                if f.policy.sources.contains(&s) {
                    assert!(row.status.starts_with("Held"));
                } else {
                    assert_eq!(row.status, "Disabled by profile");
                }
                assert_eq!(row.metrics, 0);
                assert!(!f.active.contains_key(&s));
            }
        }
    }
}

#[test]
fn one_shot_manifest_and_permissions() {
    let (mut f, c) = fixture();
    let root = std::env::temp_dir()
        .join("af-missing-workers")
        .join("absent");
    f.install = root;
    for (s, active, declared) in [
        (Source::Display, 32, 96),
        (Source::Audio, 32, 192),
        (Source::Events, 16, 32),
    ] {
        let plan = windows_plan(s).unwrap();
        assert_eq!((plan.active_limit, plan.catalog_limit), (active, declared));
        assert!(matches!(f.read_once(s), Err(Fault::Denied)));
        assert_eq!(f.start(s, &c), Err(Fault::Denied));
    }
    f.policy = Selection {
        profile: Profile::Engineering,
        ..Default::default()
    }
    .policy()
    .unwrap();
    for s in [Source::Hwinfo, Source::Storage] {
        assert_eq!(f.start(s, &c), Err(Fault::Denied));
        assert!(matches!(f.read_once(s), Err(Fault::Denied)));
    }
    assert!(matches!(
        f.read_once(Source::Display),
        Err(Fault::Dependency)
    ));
    assert!(matches!(
        f.read_once(Source::Display),
        Err(Fault::Exhausted)
    ));
    assert!(f.host.host_valid(f.core.unwrap(), &c));
}

#[test]
fn trace_holds_presentmon_exclusion_through_cancellation_and_release() {
    use astral_etw::Profile::Scheduling;
    let (mut f, c) = fixture();
    let owner = Arc::new(());
    let stop = Cancellation::default();
    assert_eq!(
        f.admit_trace(Scheduling, Arc::downgrade(&owner), stop.clone()),
        Err(Fault::Denied)
    );
    f.policy = Selection {
        profile: Profile::DeepTrace,
        ..Default::default()
    }
    .policy()
    .unwrap();
    assert_eq!(
        f.admit_trace(Scheduling, std::sync::Weak::new(), stop.clone()),
        Err(Fault::Denied)
    );
    f.reserve_trace(Scheduling, Arc::downgrade(&owner), stop.clone(), c)
        .unwrap();
    let mut approved = Conditions {
        free: Some([RESERVE + (256 << 20); 2]),
        approved: [Activity::Storage].into(),
        ..Default::default()
    };
    astral_etw::diagnostic::authorize(&mut approved);
    let frames = astral_graphics::capture_budget(2, 0).unwrap();
    assert_eq!(
        f.host.reserve_host(frames.clone(), &approved),
        Err(Fault::Conflict)
    );
    f.stamp.mono_us += 8 * SECOND;
    f.stamp.utc_us += 8 * SECOND;
    f.leases(&approved).unwrap();
    assert_eq!(stop.check(), Err(Fault::Cancelled));
    assert_eq!(
        f.host.reserve_host(frames.clone(), &approved),
        Err(Fault::Conflict)
    );
    drop(owner);
    f.leases(&approved).unwrap();
    assert!(f.trace.is_none());
    assert!(f.host.reserve_host(frames, &approved).is_ok());
}

#[test]
fn trace_revokes_on_unknown_reserve_or_lost_host() {
    for pressure in [true, false] {
        let (mut f, c) = fixture();
        let owner = Arc::new(());
        let stop = Cancellation::default();
        f.reserve_trace(
            astral_etw::Profile::File,
            Arc::downgrade(&owner),
            stop.clone(),
            c,
        )
        .unwrap();
        if pressure {
            let mut low = Conditions {
                free: Some([RESERVE, RESERVE + 1]),
                ..Default::default()
            };
            astral_etw::diagnostic::authorize(&mut low);
            f.leases(&low).unwrap();
            assert!(f.trace.is_some());
            assert_eq!(stop.check(), Err(Fault::Cancelled));
        }
        drop(f);
        assert_eq!(stop.check(), Err(Fault::Cancelled));
    }
}

struct Leaf {
    cat: Catalog,
    batch: Batch,
    fail: Option<Fault>,
    rediscover: bool,
}
impl Provider for Leaf {
    fn handle(&mut self, r: Request, _: &Cancellation) -> Response {
        match r {
            Request::Initialize => Ok(Reply::Ready),
            Request::Discover => Ok(Reply::Catalog(self.cat.clone())),
            Request::Sample { stamp, .. } => {
                if let Some(f) = self.fail {
                    if f == Fault::Failed {
                        panic!("test adapter panic");
                    }
                    return Err(f);
                }
                let mut b = self.batch.clone();
                b.stamp = stamp;
                Ok(Reply::Batch(b))
            }
            Request::Health => Ok(Reply::Health(Health {
                state: Capability::Available,
                last_fault: None,
                diagnostics: [("rediscover".into(), u32::from(self.rediscover))].into(),
            })),
            Request::Shutdown => Ok(Reply::Stopped),
            _ => Err(Fault::Unsupported),
        }
    }
}

#[test]
fn bounded_dispatch_separates_live_eviction_from_echo_delivery() {
    use astral_echo::store::{Store, Tier};
    // Two eligible workers, one dispatch. A one-record ring and a byte
    // limit fitting only one record must both lose one *live* cursor.
    for (slots, bytes, jobs, failure, expected, lost, dropped) in [
        (96, 12 << 20, 8, None, 2, 0, 0),
        (1, 12 << 20, 8, None, 2, 1, 0),
        (96, 1, 8, None, 0, 0, 0),
        (96, 12 << 20, 1, None, 1, 0, 1),
        (96, 12 << 20, 8, Some(Fault::Timeout), 1, 0, 0),
        (96, 12 << 20, 8, Some(Fault::Failed), 1, 0, 0),
        (96, 12 << 20, 8, Some(Fault::Denied), 1, 0, 0),
        (96, 4096, 8, None, 2, 1, 0),
    ] {
        let (mut f, c) = fixture();
        f.host = Runtime::new(
            Hub::new(slots, bytes).unwrap(),
            Scheduler::new(jobs).unwrap(),
            f.stamp.clone(),
        )
        .unwrap();
        f.storage = None;
        f.core = None;
        f.leases(&c).unwrap();
        let mut raw = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
        raw.put("charge", "Battery", "battery", "%", "Fixture", Ok(50.));
        for src in [Source::Pnp, Source::Platform] {
            f.policy.sources.insert(src);
            let id = src.id();
            let (mut cat, mut batch) =
                phase1::decode(&serde_json::to_vec(&raw).unwrap(), "fixture", 1).unwrap();
            cat.provider = id.into();
            batch.provider = id.into();
            if bytes == 4096 {
                cat.metrics[0].description = "x".repeat(480);
                cat.metrics[0].name = "y".repeat(480);
                cat.metrics[0].taxonomy = "z".repeat(480);
                cat.metrics[0].semantics = "a".repeat(480);
            }
            // The Hub sets the gap on the first commit. The handoff
            // must carry that normalized batch, never a raw worker reply.
            batch.gap = false;
            let fail = if src == Source::Pnp { failure } else { None };
            f.host
                .connect(
                    id,
                    Leaf {
                        cat,
                        batch,
                        fail,
                        rediscover: false,
                    },
                    background(SECOND, 1, &[]),
                    &c,
                    &f.cancel,
                )
                .unwrap();
            f.host.configure(id, "charge", SECOND).unwrap();
            f.active.insert(
                src,
                Active {
                    expires: f.stamp.mono_us + TTL,
                    cost: Duration::ZERO,
                },
            );
        }
        let mut records = Vec::new();
        f.dispatch(&c, |core, r| {
            assert!(core.is_none());
            records.push(r)
        })
        .unwrap();
        f.dispatch(&c, |_, _| panic!("same stamp delivered twice"))
            .unwrap();
        assert_eq!(records.len(), expected);
        let page = f.read(Subscription::default()).unwrap().body;
        assert_eq!(page.lost, lost);
        assert_eq!(page.cursor, expected as u64);
        assert_eq!(page.frames.len() + lost as usize, expected);
        assert_eq!(page.skipped, 0);
        assert_eq!(page.dropped, dropped);
        assert!(!page.more);
        assert!(f.host.host_valid(f.core.unwrap(), &c));
        assert_eq!(f.projection.directory.manifest().unwrap().len(), expected);
        if lost > 0 {
            assert!(f.host.hub().evidence(1).is_none());
        }
        if let Some(fault) = failure {
            assert_eq!(f.retry[&Source::Pnp].1, fault);
            assert_eq!(records[0].batch.provider, Source::Platform.id());
        }
        if bytes == 1 {
            assert_eq!(f.retry.len(), 2);
            assert!(f.retry.values().all(|v| v.1 == Fault::Exhausted));
        }

        let mut echo = Store::memory(policy(Limits { days: 7, mib: 16 })).unwrap();
        for record in &records {
            assert!(record.batch.gap);
            assert_eq!(record.batch.stamp, f.stamp);
            assert_eq!(record.catalog.provider, record.batch.provider);
            echo.append(
                &record.catalog,
                std::slice::from_ref(&record.batch),
                Tier::Raw,
                &f.cancel,
            )
            .unwrap();
        }
        let streams = echo.streams(0, 4).unwrap();
        assert_eq!(streams.len(), expected);
        for stream in streams {
            let cat = echo.catalog(stream.id).unwrap();
            let r = records.iter().find(|r| *r.catalog == cat).unwrap();
            let page = echo
                .history(
                    stream.id,
                    &Window {
                        run: f.stamp.run.clone(),
                        provider: Some(cat.provider),
                        from_us: 0,
                        through_us: f.stamp.mono_us,
                        after: 0,
                        limit: 4,
                    },
                    &f.cancel,
                )
                .unwrap();
            assert_eq!(page.batches.as_slice(), std::slice::from_ref(&r.batch));
        }
    }
}

#[test]
fn worker_faults_preserve_core_then_recover_in_a_new_epoch() {
    let (mut f, c) = fixture();
    let src = Source::Platform;
    f.policy.sources.insert(src);
    let id = src.id();
    let mut raw = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
    raw.put("charge", "Battery", "battery", "%", "Fixture", Ok(50.));
    let (mut cat, mut batch) =
        phase1::decode(&serde_json::to_vec(&raw).unwrap(), "fixture", 1).unwrap();
    cat.provider = id.into();
    batch.provider = id.into();
    let mut delivered = vec![];
    for (fail, rediscover) in [
        (Some(Fault::Failed), false),
        (Some(Fault::Disconnected), false),
        (Some(Fault::Timeout), false),
        (Some(Fault::Denied), false),
        // A worker can request rediscovery *after* a valid last sample.
        (None, true),
        (None, false),
    ] {
        f.host
            .connect(
                id,
                Leaf {
                    cat: cat.clone(),
                    batch: batch.clone(),
                    fail,
                    rediscover,
                },
                background(SECOND, 1, &[]),
                &c,
                &f.cancel,
            )
            .unwrap();
        f.active.insert(
            src,
            Active {
                expires: f.stamp.mono_us + TTL,
                cost: Duration::ZERO,
            },
        );
        f.host.configure(id, "charge", SECOND).unwrap();
        f.host.defer_initial(id);
        f.retry.remove(&src);
        f.dispatch(&c, |_, _| panic!("double read on discovery"))
            .unwrap();
        assert!(f.active.contains_key(&src));
        let providers = f.providers();
        let state = providers.iter().find(|p| p.provider == id).unwrap();
        assert_eq!(state.scheduled_us, Some([SECOND; 2]));
        assert_eq!(state.setup_us, Some(0));
        assert_eq!(state.spacing_us, None);
        f.stamp.mono_us += SECOND;
        f.stamp.utc_us += SECOND;
        f.dispatch(&c, |_, r| {
            assert!(r.batch.gap);
            delivered.push(r.batch);
        })
        .unwrap();
        assert!(f.host.host_valid(f.core.unwrap(), &c));
        if let Some(fault) = fail.or(rediscover.then_some(Fault::Incompatible)) {
            assert!(!f.active.contains_key(&src));
            assert_eq!(f.retry[&src].1, fault);
            assert!(f.projection.directory.manifest().unwrap().is_empty());
            assert!(f.host.hub().live(id, &f.stamp).is_err());
            let page = f.read(Subscription::default()).unwrap().body;
            let state = page.providers.iter().find(|p| p.provider == id).unwrap();
            assert!(state.health.is_none() && state.retry_ms == Some(30_000));
            assert_eq!(state.scheduled_us, None);
            assert_eq!(state.setup_us, None);
            assert_eq!(state.spacing_us, None);
            assert_eq!(page.frames.len(), usize::from(rediscover));
            if rediscover {
                assert!(page.frames[0].batch == delivered[0]);
            }
            f.stamp.mono_us += 30 * SECOND;
            f.stamp.utc_us += 30 * SECOND;
            f.leases(&c).unwrap();
        }
    }
    assert_eq!(delivered.len(), 2);
    assert_eq!(delivered[0].generation, 5);
    assert_eq!(delivered[1].generation, 6);
    assert_eq!(f.host.hub().live(id, &f.stamp).unwrap().generation, 6);
    let manifest = f.projection.directory.manifest().unwrap();
    assert_eq!(manifest.len(), 1);
    f.invalidate().unwrap();
    assert!(f.host.hub().live(id, &f.stamp).is_err());
    assert!(f
        .projection
        .directory
        .latest(id, manifest[0].revision, "charge")
        .is_err());
    assert!(f.projection.directory.manifest().unwrap().is_empty());
    assert!(f.active.is_empty());
    assert!(f.host.host_valid(f.core.unwrap(), &c));
}

#[test]
fn dormant_has_no_admitted_writer_or_sensor() {
    let mut f = Fusion::new(
        Directory::default(),
        Selection {
            profile: Profile::Dormant,
            ..Default::default()
        },
        Permit::default(),
        32 << 20,
        Cancellation::default(),
    )
    .unwrap();
    f.leases(&Conditions {
        approved: [Activity::Storage].into(),
        free: Some([RESERVE + (96 << 20); 2]),
        ..Default::default()
    })
    .unwrap();
    assert!(f.storage.is_none() && f.core.is_none() && f.sensor.is_none());
    assert_eq!(f.permit.load(Ordering::Acquire), 0);
}

fn explorer(
    replay: &Fusion,
    updates: &[Envelope<Update>],
    history: &[astral_echo::store::SeriesPage],
    count: usize,
    nulls: usize,
) {
    use std::process::{Command, Stdio};
    // Simulate a silent producer on the recording clock. Compare the final
    // live cache with T9 without changing the recorded batches or host clock.
    let hub = replay.host.hub();
    let last = &updates.last().unwrap().body;
    let original = &last.frames.last().unwrap().batch;
    let before = hub.live(&original.provider, &original.stamp).unwrap();
    let mut now = original.stamp.clone();
    let elapsed = hub
        .discover(&original.provider)
        .unwrap()
        .metrics
        .iter()
        .map(|m| m.cadence.stale_us)
        .max()
        .unwrap()
        + 1000;
    now.mono_us += elapsed;
    now.utc_us += elapsed;
    let expired = hub.live(&original.provider, &now).unwrap();
    assert_eq!(expired.sequence, original.sequence);
    assert_eq!(before.samples.len(), expired.samples.len());
    let mut hidden = 0;
    for (initial, stale) in before.samples.iter().zip(&expired.samples) {
        let mut expected = initial.clone();
        expected.age_us += elapsed;
        if expected.value.is_some() {
            expected.expire(Quality::Stale);
            hidden += 1;
        }
        assert!(stale == &expected);
    }
    assert!(hub.evidence(last.cursor).unwrap().1 == original);
    let data = serde_json::to_vec(&serde_json::json!({
        "updates":updates, "history":history, "count":count, "nulls":nulls,
        "expired":expired, "elapsed":elapsed
    }))
    .unwrap();
    assert!(data.len() <= 8 << 20);
    let mut node = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../probe/fusion_replay.mjs"
        ))
        .stdin(Stdio::piped())
        .env_remove("AF_PHASE1_REPLAY")
        .env_remove("AF_TAPE_REPLAY")
        .env_remove("REACTBITS_LICENSE_KEY")
        .spawn()
        .unwrap();
    let written = std::io::Write::write_all(&mut node.stdin.take().unwrap(), &data);
    let status = node.wait().unwrap();
    assert!(
        written.is_ok() && status.success(),
        "T9 rejected the subscription, expiry or restored history"
    );
    eprintln!(
        "Expiry checked {} latest samples, {hidden} values hidden",
        expired.samples.len()
    );
}

fn recorded_tape(data: &[u8], persist: bool) {
    use astral_echo::store::{Epoch, SeriesPage, Store, Tier};
    use astral_sentinel::sdk::Tape;
    let tape = Tape::decode(data).unwrap();
    let mut hub = Hub::new(64, 12 << 20).unwrap();
    let cancel = Cancellation::default();
    let n = tape.replay(&mut hub, &cancel).unwrap();
    assert!((1..=64).contains(&n));
    let stamp = hub.evidence(n as u64).unwrap().1.stamp.clone();
    let mut replay = Fusion::new(
        Directory::default(),
        Selection::default(),
        Permit::default(),
        0,
        cancel.clone(),
    )
    .unwrap();
    replay.stamp = stamp.clone();
    replay.host = Runtime::new(hub, Scheduler::new(1).unwrap(), stamp.clone()).unwrap();
    let mut cursor = 0;
    let mut updates = vec![];
    let mut records = vec![];
    let mut known = BTreeMap::new();
    while cursor < n as u64 {
        let mut update = replay
            .read(Subscription {
                after: cursor,
                run: stamp.run.clone(),
                known: known.clone(),
            })
            .unwrap();
        assert_eq!(update.body.lost, 0);
        assert!(update.body.cursor > cursor);
        assert_eq!(update.body.more, update.body.cursor < n as u64);
        for frame in &update.body.frames {
            if let Some(c) = &frame.catalog {
                known.insert(c.provider.clone(), c.generation);
            }
        }
        update.body.mono_us = stamp.mono_us;
        for i in cursor + 1..=update.body.cursor {
            records.push(replay.record(i).unwrap());
        }
        cursor = update.body.cursor;
        updates.push(update);
    }
    let expected: Vec<_> = records.iter().map(|r| r.batch.clone()).collect();
    let count = expected.iter().map(|b| b.samples.len()).sum();
    let nulls = expected
        .iter()
        .flat_map(|b| &b.samples)
        .filter(|s| s.value.is_none())
        .count();
    let limits = Limits { days: 7, mib: 16 };
    let path = std::env::temp_dir().join(format!(
        "af-tape-{}-{}.sqlite",
        std::process::id(),
        metrics::ticks()
    ));
    let mut owner = Fusion::new(
        Directory::default(),
        Selection::default(),
        Permit::default(),
        policy(limits).reservation(),
        cancel.clone(),
    )
    .unwrap();
    let mut db = if persist {
        assert!(!path.exists() && !echo_path(&path).exists());
        owner.leases(&conditions()).unwrap();
        let mut archive = Archive::new(path.clone(), limits, owner.permit.clone());
        for group in records.chunks(16) {
            archive.append(group).unwrap();
        }
        drop(archive);
        let lease = owner.permit.clone();
        Store::open(&echo_path(&path), policy(limits), move |bytes| {
            if bytes > policy(limits).reservation()
                || metrics::ticks() * 1000 >= lease.load(Ordering::Acquire)
            {
                return Err(Fault::Exhausted);
            }
            Ok(())
        })
        .unwrap()
    } else {
        let mut db = Store::memory(policy(limits)).unwrap();
        db.append(&records[0].catalog, &expected, Tier::Raw, &cancel)
            .unwrap();
        db
    };
    let streams = db.streams(0, 2).unwrap();
    assert_eq!(streams.len(), 1);
    let stream = &streams[0];
    let catalog = db.catalog(stream.id).unwrap();
    assert!(catalog == *records[0].catalog);
    let page = db
        .history(
            stream.id,
            &Window {
                run: stamp.run,
                provider: Some(catalog.provider.clone()),
                from_us: 0,
                through_us: stamp.mono_us,
                after: 0,
                limit: 64,
            },
            &cancel,
        )
        .unwrap();
    assert!(page.batches == expected);
    drop(db);
    let history = SeriesPage {
        epochs: vec![Epoch {
            catalog,
            batches: page.batches,
        }],
        truncated: false,
    };
    explorer(&replay, &updates, &[history], count, nulls);
    if persist {
        erase(&echo_path(&path)).unwrap();
    }
    eprintln!(
        "T9 checked {n} tape batches / {count} samples / {nulls} nulls / persisted {persist}"
    );
}

#[test]
#[ignore = "Requires Node 24 and the public, previously recorded tapes"]
fn public_recordings() {
    for file in [
        "sentinel/tests/fixtures/psapi-process-count.json",
        "gpu/src/radeon.json",
        "etw/fixtures/memory-info.json",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../crates")
            .join(file);
        recorded_tape(&std::fs::read(path).unwrap(), false);
    }
}
#[test]
#[ignore = "Opt-in private closed v1 tape and admitted scratch storage required"]
fn tape_restart() {
    use std::io::Read;
    let input = std::fs::File::open(std::env::var_os("AF_TAPE_REPLAY").unwrap()).unwrap();
    assert!(input.metadata().unwrap().len() <= 2 << 20);
    let mut data = vec![];
    input.take(2 << 20).read_to_end(&mut data).unwrap();
    recorded_tape(&data, true);
}

#[test]
fn standard_respects_the_setup_cost_floor_without_reading_a_worker() {
    use astral_sentinel::schedule::Adaptive;
    let (mut f, _) = fixture();
    let mut b = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
    b.put("example", "Example", "cpu", "%", "fixture", Ok(20.));
    let (mut cat, _) = phase1::decode(&serde_json::to_vec(&b).unwrap(), "fixture", 1).unwrap();
    cat.provider = Source::Pnp.id().into();
    cat.modes = vec![Mode::Poll];
    cat.metrics[0].cadence = Cadence {
        min_us: SECOND,
        default_us: 5 * SECOND,
        max_us: 300 * SECOND,
        stale_us: 15 * SECOND,
    };
    let id = cat.metrics[0].id.as_str();
    let mut policy = Sampling::default();
    policy.context = Selection::default().context(true, false);
    for (ms, expected) in [(1, 5_000_000), (208, 10_400_000)] {
        policy
            .configure(
                &cat,
                id,
                5 * SECOND,
                5 * SECOND,
                Duration::from_millis(ms),
                false,
            )
            .unwrap();
        assert_eq!(policy.period(&cat.provider, id, 5 * SECOND, 0), expected);
    }
    assert_eq!(policy.period(&cat.provider, id, 5 * SECOND, 1), 20 * SECOND);
}

mod graphics {
    use super::*;

    const POWER: &str = "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState";

    fn later(stamp: &Stamp, us: u64) -> Stamp {
        let mut next = stamp.clone();
        next.mono_us += us;
        next.utc_us += us;
        next
    }

    fn frame(source: Source, stamp: &Stamp, sequence: u64) -> (Catalog, Batch) {
        let mut cat = Catalog {
            provider: source.id().into(),
            provider_version: "fixture".into(),
            generation: 1,
            modes: vec![Mode::Poll],
            dependencies: BTreeMap::new(),
            privileges: BTreeMap::new(),
            conflicts: if source == Source::Engines {
                vec!["dxcore.engines".into()]
            } else {
                vec![]
            },
            devices: vec![],
            metrics: vec![],
        };
        let mut batch = Batch {
            provider: cat.provider.clone(),
            provider_version: cat.provider_version.clone(),
            generation: 1,
            sequence,
            stamp: stamp.clone(),
            gap: sequence == 1,
            samples: vec![],
        };
        for (vendor, luid, delta) in [(4098, 71, 500_000), (4318, 42, 1_500_000)] {
            let key = if source == Source::Pnp {
                format!("pci.{vendor}.0.1.0.0")
            } else {
                format!("luid.{luid}")
            };
            cat.devices.push(Device {
                local_id: key.clone(),
                label: "Identical fixture labels".into(),
                kind: DeviceKind::Gpu,
                state: Capability::Available,
                anchor: Anchor::Boot {
                    boot: stamp.boot.clone(),
                    key: key.clone(),
                },
            });
            let mut add = |original: &str, unit: &str, kind: Kind, value: Value| {
                let id = format!("{key}/{original}");
                cat.metrics.push(Descriptor {
                    id: id.clone(),
                    device: key.clone(),
                    name: original.into(),
                    original_id: original.into(),
                    original_unit: unit.into(),
                    unit: unit.into(),
                    kind,
                    class: Class::OperatingSystem,
                    source: source.id().into(),
                    semantics: original.into(),
                    description: "Synthetic".into(),
                    taxonomy: "gpu".into(),
                    verification: Verification::Unverified,
                    state: Capability::Available,
                    cadence: Cadence {
                        min_us: SECOND,
                        default_us: SECOND,
                        max_us: 10 * SECOND,
                        stale_us: 3 * SECOND,
                    },
                });
                batch.samples.push(Sample {
                    id,
                    value: Some(value),
                    quality: Quality::Good,
                    age_us: 0,
                    interval_us: 0,
                    uncertainty: None,
                });
            };
            if source == Source::Pnp {
                add(
                    POWER,
                    "enum",
                    Kind::Enumeration,
                    Value::Enumeration("D0".into()),
                );
            } else {
                add(
                    "DXCore.HardwareIDParts.vendorID",
                    "id",
                    Kind::Gauge,
                    Value::Gauge(vendor as f64),
                );
                add(
                    "DXCore.HardwareIDParts.deviceID",
                    "id",
                    Kind::Gauge,
                    Value::Gauge(123.),
                );
                add(
                    "DXCore.IsIntegrated",
                    "bool",
                    Kind::Boolean,
                    Value::Boolean(vendor == 4098),
                );
                add(
                    "DXCore.PhysicalAdapterCount",
                    "nodes",
                    Kind::Gauge,
                    Value::Gauge(1.),
                );
                add(
                    "DXCore.node[0].AdapterEngineCount",
                    "engines",
                    Kind::Gauge,
                    Value::Gauge(2.),
                );
                for (i, amount) in [200_000, delta].into_iter().enumerate() {
                    add(
                        &format!("DXCore.node[0].engine[{i}].AdapterEngineRunningTimeMicroseconds"),
                        "us",
                        Kind::Cumulative {
                            bits: 64,
                            wraps: false,
                        },
                        Value::Count((amount * sequence).to_string()),
                    );
                }
            }
        }
        (cat, batch)
    }

    fn arm(gate: &mut gpu::Gate, stamp: &Stamp) {
        for i in 0..2 {
            let (cat, b) = frame(Source::Pnp, &later(stamp, i * gpu::PERIOD), i + 1);
            gate.observe(&cat, &b);
            assert_eq!(gate.fresh(&b.stamp), i == 1);
        }
    }

    #[test]
    fn reduced_catalog_cannot_authorize_aero_or_replace_an_established_set() {
        let (mut f, c) = fixture();
        f.selection.profile = Profile::Graphics;
        f.policy = f.selection.policy().unwrap();
        f.active.insert(
            Source::Pnp,
            Active {
                expires: f.stamp.mono_us + TTL,
                cost: Duration::ZERO,
            },
        );
        let t = f.stamp.clone();
        let pair = |f: &mut Fusion, generation: u64, omit: Option<usize>, change: bool| {
            for i in 0..2 {
                f.stamp = later(&t, ((generation - 1) * 2 + i) * gpu::PERIOD);
                let (mut cat, mut b) = frame(Source::Pnp, &f.stamp, i + 1);
                cat.generation = generation;
                b.generation = generation;
                cat.devices[0].label = "AMD Radeon(TM) Graphics".into();
                cat.devices[1].label = "NVIDIA GeForce RTX 5070 Laptop GPU".into();
                if change {
                    let new = "pci.4318.0.3.0.0";
                    cat.devices[1].local_id = new.into();
                    cat.devices[1].anchor = Anchor::Boot {
                        boot: t.boot.clone(),
                        key: new.into(),
                    };
                    cat.metrics[1].device = new.into();
                    cat.metrics[1].id = format!("{new}/{POWER}");
                    b.samples[1].id.clone_from(&cat.metrics[1].id);
                }
                if let Some(index) = omit {
                    cat.devices.remove(index);
                    cat.metrics.remove(index);
                    b.samples.remove(index);
                }
                // The reduced catalog is internally valid and reports D0 for every listed device.
                cat.validate().unwrap().check(&cat, &b).unwrap();
                f.gpu.observe(&cat, &b);
                if i == 0 {
                    assert!(!f.may_open_engines());
                }
            }
            f.may_open_engines()
        };
        f.gpu = gpu::Gate::aero_fixture();
        assert!(!pair(&mut f, 1, Some(0), false));
        assert!(!pair(&mut f, 2, Some(1), false));
        assert_eq!(f.start(Source::Engines, &c), Err(Fault::Denied));
        assert!(pair(&mut f, 3, None, false));
        f.gpu.reset();
        assert!(!pair(&mut f, 4, Some(1), false));
        assert!(!pair(&mut f, 5, None, true));
        assert!(pair(&mut f, 6, None, false));
        f.gpu = gpu::Gate::default();
        assert!(pair(&mut f, 7, Some(1), false));
        assert!(!pair(&mut f, 8, Some(0), false));
    }

    #[test]
    fn dual_d0_spacing_epoch_and_loss() {
        let (mut f, c) = fixture();
        assert_eq!(f.gpu_period(Source::Pnp), 5 * SECOND);
        assert_eq!(f.start(Source::Engines, &c), Err(Fault::Denied));
        assert!(matches!(f.read_once(Source::Engines), Err(Fault::Denied)));
        let t = f.stamp.clone();
        for dt in [gpu::PERIOD - 1, gpu::PERIOD, 4 * SECOND - 1, 4 * SECOND] {
            let mut gate = gpu::Gate::default();
            let (cat, first) = frame(Source::Pnp, &t, 1);
            let (_, second) = frame(Source::Pnp, &later(&t, dt), 2);
            gate.observe(&cat, &first);
            gate.observe(&cat, &second);
            assert_eq!(
                gate.fresh(&second.stamp),
                (gpu::PERIOD..4 * SECOND).contains(&dt)
            );
        }
        for case in 0..9 {
            let mut gate = gpu::Gate::default();
            arm(&mut gate, &t);
            assert!(!gate.fresh(&later(&t, 6 * SECOND)));
            let (mut cat, mut b) = frame(Source::Pnp, &later(&t, 4 * SECOND), 3);
            match case {
                0 => b.samples[1].age_us = 1,
                1 => b.samples[1].value = Some(Value::Enumeration("D3".into())),
                2 => b.samples[0].expire(Quality::Denied),
                3 => b.gap = true,
                4 => b.sequence += 1,
                5 => {
                    cat.generation += 1;
                    b.generation += 1;
                }
                6 => {
                    b.samples.pop();
                }
                7 => b.stamp.utc_us += SECOND,
                _ => b.stamp.run.push('x'),
            }
            gate.observe(&cat, &b);
            assert!(!gate.fresh(&b.stamp));
        }
    }

    #[test]
    fn committed_per_luid_maximum_partial_coverage_and_retirement() {
        let (mut f, c) = fixture();
        let t = f.stamp.clone();
        arm(&mut f.gpu, &t);
        f.gpu.lease = Some(
            f.host
                .reserve_host(background(gpu::PERIOD, 10, &[]), &c)
                .unwrap(),
        );
        for i in 0..2 {
            f.stamp = later(&t, (3 + i * 2) * SECOND);
            f.leases(&c).unwrap();
            let (catalog, mut batch) = frame(Source::Engines, &f.stamp, i + 1);
            if i == 1 {
                batch.samples[5].expire(Quality::Reset);
                batch.samples.reverse();
            }
            let record = Record {
                catalog: Arc::new(catalog),
                batch,
            };
            let r = f.commit_engines(&c, &record).unwrap();
            let sample = |id: &str| r.batch.samples.iter().find(|v| v.id == id).unwrap();
            assert_eq!(r.catalog.provider, gpu::SUMMARY);
            assert_eq!(r.catalog.metrics.len(), 10);
            if i == 0 {
                assert_eq!(
                    sample("luid.71/busiest_engine_pct").quality,
                    Quality::Missing
                );
            } else {
                let usage = sample("luid.71/busiest_engine_pct");
                assert_eq!(usage.value, Some(Value::Gauge(25.)));
                assert_eq!(usage.interval_us, gpu::PERIOD);
                assert_eq!(
                    sample("luid.71/complete").value,
                    Some(Value::Boolean(false))
                );
                assert_eq!(sample("luid.42/complete").value, Some(Value::Boolean(true)));
                assert_eq!(sample("luid.42/vendor_id").value, Some(Value::Gauge(4318.)));
                assert_eq!(
                    sample("luid.42/busiest_engine_pct").value,
                    Some(Value::Gauge(75.))
                );
                assert_eq!(
                    f.host.hub().live(gpu::SUMMARY, &f.stamp).unwrap().sequence,
                    2
                );
            }
        }
        f.retire(Source::Engines, Fault::Disconnected);
        assert!(!f.projection.current.contains_key(gpu::SUMMARY));
        assert!(f.gpu.lease.is_none() && f.gpu.previous.is_none());
    }

    #[test]
    fn counter_identity_change_and_gap_cannot_bridge() {
        let (f, _) = fixture();
        let t = &f.stamp;
        let mut gate = gpu::Gate::default();
        arm(&mut gate, t);
        let (cat, old) = frame(Source::Engines, &later(t, 3 * SECOND), 1);
        gate.summarize(&cat, &old).unwrap();
        let (_, mut next) = frame(Source::Engines, &later(t, 5 * SECOND), 2);
        next.gap = true;
        assert_eq!(gate.summarize(&cat, &next), Err(Fault::Unavailable));
        next.gap = false;
        next.samples[1].value = Some(Value::Gauge(456.));
        assert_eq!(gate.summarize(&cat, &next), Err(Fault::Incompatible));
    }

    fn dx_fixture(stamp: &Stamp) -> (Catalog, Batch) {
        let (mut cat, mut b) = frame(Source::Engines, stamp, 1);
        cat.provider = "graphics.dxgi".into();
        b.provider.clone_from(&cat.provider);
        cat.modes = vec![Mode::OnDemand];
        cat.conflicts.clear();
        let base = cat.metrics[0].clone();
        cat.metrics.clear();
        b.samples.clear();
        for (luid, vendor) in [(71, 4098.), (42, 4318.)] {
            for i in 0..32 {
                let (field, kind, unit, value) = match i {
                    0 => (
                        "DXGI_ADAPTER_DESC1.VendorId".into(),
                        Kind::Gauge,
                        "id",
                        Value::Gauge(vendor),
                    ),
                    1 => (
                        "DXGI_ADAPTER_DESC1.DeviceId".into(),
                        Kind::Gauge,
                        "id",
                        Value::Gauge(123.),
                    ),
                    2 => (
                        "KMTQAITYPE_ADAPTERADDRESS".into(),
                        Kind::Enumeration,
                        "enum",
                        Value::Enumeration("1.0.0".into()),
                    ),
                    3 => (
                        "KMTQAITYPE_ADAPTERPERFDATA.Temperature".into(),
                        Kind::Gauge,
                        "deciC",
                        Value::Gauge(511.),
                    ),
                    _ => (
                        format!("fixture.{i}"),
                        Kind::Gauge,
                        "B",
                        Value::Gauge(i as f64),
                    ),
                };
                let mut m = base.clone();
                m.device = format!("luid.{luid}");
                m.id = format!("{}/{field}", m.device);
                m.original_id = field;
                m.source = "dxgi".into();
                m.kind = kind;
                m.unit = unit.into();
                m.original_unit = unit.into();
                m.cadence.max_us = 300 * SECOND;
                m.cadence.stale_us = 90 * SECOND;
                b.samples.push(Sample {
                    id: m.id.clone(),
                    value: Some(value),
                    quality: Quality::Good,
                    interval_us: 0,
                    age_us: 0,
                    uncertainty: None,
                });
                cat.metrics.push(m);
            }
        }
        (cat, b)
    }

    #[test]
    fn dxgi_join_requires_full_boot_luid_hardware_and_pci_match() {
        let (mut f, _) = fixture();
        let t = f.stamp.clone();
        arm(&mut f.gpu, &t);
        let stamp = later(&t, 3 * SECOND);
        let (cat, b) = frame(Source::Engines, &stamp, 1);
        f.gpu.summarize(&cat, &b).unwrap();
        let expected = f.gpu.identity().unwrap();
        let (mut dx, mut batch) = dx_fixture(&stamp);
        expected.catalog(&dx).unwrap();
        expected.verify(&batch).unwrap();
        for i in [0, 1, 2, 32, 33, 34] {
            let mut mismatch = batch.clone();
            mismatch.samples[i].value = Some(if i % 32 == 2 {
                Value::Enumeration("8.0.0".into())
            } else {
                Value::Gauge(777.)
            });
            assert_eq!(expected.verify(&mismatch), Err(Fault::Incompatible));
        }
        batch.samples[0].age_us = 1;
        assert!(expected.verify(&batch).is_err());
        dx.devices[0].anchor = Anchor::Boot {
            boot: "other".into(),
            key: dx.devices[0].local_id.clone(),
        };
        assert_eq!(expected.catalog(&dx), Err(Fault::Incompatible));
    }

    #[test]
    fn dxgi_attempts_and_reopens_share_a_floor_and_clock_lanes_are_bounded() {
        let start = Instant::now();
        let mut slot = None;
        assert!(gpu::claim(&mut slot, start));
        assert!(!gpu::claim(
            &mut slot,
            start + Duration::from_micros(60 * SECOND - 1)
        ));
        assert!(gpu::claim(&mut slot, start + Duration::from_secs(60)));
        assert!(!gpu::claim(&mut slot, start + Duration::from_secs(61)));
        let (f, _) = fixture();
        let (mut cat, _) = frame(Source::Engines, &f.stamp, 1);
        for i in 0..75 {
            let mut d = cat.metrics[0].clone();
            d.original_id = match i {
                0 => "DXCore.node[0].shared.AdapterMemoryUsageBytes.resident".into(),
                1 => "DXCore.node[0].AdapterMemoryFrequencyHertz".into(),
                _ => format!("DXCore.node[0].engine[{i}].AdapterEngineFrequencyHertz"),
            };
            d.id = format!("{}/{}", d.device, d.original_id);
            cat.metrics.push(d);
        }
        let selected: Vec<_> = cat
            .metrics
            .iter()
            .filter(|m| gpu::selected_in(&cat, m))
            .collect();
        assert_eq!(selected.len(), 64);
        assert!(cat.metrics[..16].iter().all(|d| selected.contains(&d)));
    }

    #[test]
    fn dxgi_is_unscheduled_budgeted_and_delivered_before_worker_loss() {
        use astral_echo::store::{Store, Tier};
        let (mut f, c) = fixture();
        let mut raw = f.clock.next(f.stamp.utc_us / 1000, f.stamp.mono_us / 1000);
        raw.put("busy", "Load", "cpu", "%", "PDH", Ok(20.));
        f.snapshot(&raw, &c).unwrap();
        let t = f.stamp.clone();
        arm(&mut f.gpu, &t);
        f.stamp = later(&t, 3 * SECOND);
        f.leases(&c).unwrap();
        let (mut engines, mut current) = frame(Source::Engines, &f.stamp, 1);
        let summary = f.gpu.summarize(&engines, &current).unwrap();
        let (mut power, mut b) = frame(Source::Pnp, &f.stamp, 1);
        // Max registrations, with only 64 lanes per worker sampled.
        for (cat, batch, size) in [(&mut power, &mut b, 64), (&mut engines, &mut current, 256)] {
            while cat.metrics.len() < size {
                let mut d = cat.metrics[0].clone();
                d.id = format!("fixture.{}", cat.metrics.len());
                d.description = "x".repeat(512);
                if batch.samples.len() < 64 {
                    let mut v = batch.samples[0].clone();
                    v.id.clone_from(&d.id);
                    batch.samples.push(v);
                } else {
                    d.state = Capability::Unsupported;
                }
                cat.metrics.push(d);
            }
        }
        let mut records = vec![];
        for (cat, b) in [(power, b), (engines, current), summary] {
            let mut budget = background(gpu::PERIOD, cat.metrics.len(), &[]);
            budget.exclusive = cat.conflicts.clone();
            let id = f.host.reserve_host(budget, &c).unwrap();
            let cursor = f.host.publish(id, &c, cat, b).unwrap();
            records.push(f.record(cursor).unwrap());
        }
        f.dx_room(None).unwrap();
        let (cat, batch) = dx_fixture(&f.stamp);
        let p = "graphics.dxgi";
        f.dx_room(Some(&cat)).unwrap();
        f.policy.series = 64 + 256 + 10 + 64 + astral_gpu::power::FIELD_COUNT;
        assert_eq!(f.dx_room(Some(&cat)), Err(Fault::Exhausted));
        f.policy.series = 2048;
        let ids = cat.metrics.iter().map(|m| m.id.clone()).collect();
        let budget = astral_gpu::Source::Graphics
            .budget(60 * SECOND, TTL, 64)
            .unwrap();
        f.host
            .connect(
                p,
                Leaf {
                    cat,
                    batch,
                    fail: None,
                    rediscover: false,
                },
                budget,
                &c,
                &f.cancel,
            )
            .unwrap();
        f.dx_connected();
        assert!(f.host.scheduler().periods_us(p).is_none());
        let cursor = f.host.sample_once(p, ids, &f.cancel).unwrap();
        let record = f.record(cursor).unwrap();
        assert!(record.batch.gap);
        assert_eq!(record.batch.samples.len(), 64);
        records.push(record);
        assert_eq!(f.host.hub().subscribe(0, 16).unwrap().lost, 0);
        f.clear_engines();
        assert!(!f.projection.current.contains_key(p));
        assert_eq!(
            f.host.manage(p, Request::Health, &f.cancel),
            Err(Fault::Unavailable)
        );
        let mut echo = Store::memory(policy(Limits { days: 7, mib: 16 })).unwrap();
        for record in records {
            echo.append(&record.catalog, &[record.batch], Tier::Raw, &f.cancel)
                .unwrap();
        }
        assert_eq!(echo.streams(0, 8).unwrap().len(), 4);
    }

    #[test]
    fn delayed_dispatch_and_refused_power_commit_clear_the_worker() {
        let (mut f, c) = fixture();
        f.selection.profile = Profile::Graphics;
        f.policy = f.selection.policy().unwrap();
        let t = f.stamp.clone();
        arm(&mut f.gpu, &t);
        let id = Source::Pnp.id();
        f.stamp = later(&t, 5 * SECOND);
        let (cat, mut b) = frame(Source::Pnp, &f.stamp, 3);
        let ids = cat.metrics.iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        b.samples.pop(); // A valid-looking D0 reply rejected by T0 for a missing requested ID.
        f.host
            .connect(
                id,
                Leaf {
                    cat,
                    batch: b,
                    fail: None,
                    rediscover: false,
                },
                astral_gpu::Source::Power
                    .budget(gpu::PERIOD, TTL, 64)
                    .unwrap(),
                &c,
                &f.cancel,
            )
            .unwrap();
        for key in ids {
            f.host.configure(id, &key, gpu::PERIOD).unwrap();
        }
        let (cat, batch) = frame(Source::Engines, &f.stamp, 1);
        let engine = Source::Engines.id();
        let lane = cat.metrics[0].id.clone();
        let budget = astral_gpu::Source::Engines
            .budget(gpu::PERIOD, TTL, 64)
            .unwrap();
        f.host
            .connect(
                engine,
                Leaf {
                    cat,
                    batch,
                    fail: None,
                    rediscover: false,
                },
                budget.clone(),
                &c,
                &f.cancel,
            )
            .unwrap();
        f.host.configure(engine, &lane, gpu::PERIOD).unwrap();
        assert_eq!(
            f.host.reserve_host(budget.clone(), &c),
            Err(Fault::Conflict)
        );
        for s in [Source::Pnp, Source::Engines] {
            f.active.insert(
                s,
                Active {
                    expires: t.mono_us + TTL,
                    cost: Duration::ZERO,
                },
            );
        }
        f.gpu.due = f.stamp.mono_us;
        assert!(f.gpu.fresh(&f.stamp));
        f.screen_engines(&c, false);
        assert!(!f.active.contains_key(&Source::Engines));
        assert!(f.host.scheduler().periods_us(engine).is_none());
        let released = f.host.reserve_host(budget, &c).unwrap();
        assert!(f.host.release_host(released));
        assert!(!f.may_open_engines());
        f.dispatch(&c, |_, _| panic!("refused frame escaped"))
            .unwrap();
        assert!(!f.active.contains_key(&Source::Pnp));
        assert!(!f.gpu.fresh(&f.stamp));
        arm(&mut f.gpu, &f.stamp);
        f.active.insert(
            Source::Pnp,
            Active {
                expires: f.stamp.mono_us + TTL,
                cost: Duration::ZERO,
            },
        );
        f.stamp = later(&f.stamp, 3 * SECOND);
        assert!(f.may_open_engines());
        f.cancel.cancel();
        assert!(!f.may_open_engines());
    }
}
