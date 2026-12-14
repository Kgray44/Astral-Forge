use super::*;
use crate::archive::{echo_path, policy, Archive};
use crate::store::{erase, Limits};
use astral_sentinel::admission::RESERVE;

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
}

/// Only an explicit, privately supplied recording is opened. Preserve the
/// recorded verification level. Exercise ingestion, shutdown and reopen.
#[test]
#[ignore = "a private native.jsonl and admitted storage on both volumes are required"]
fn recorded_restart() {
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
    let path = std::env::temp_dir().join(format!(
        "af-t10-{}-{}.sqlite",
        std::process::id(),
        metrics::ticks()
    ));
    assert!(!path.exists() && !echo_path(&path).exists());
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
    let mut archive = Archive::new(path.clone(), limits, f.permit.clone());
    let mut hub = Hub::new(32, 8 << 20).unwrap();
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
        if hub.discover(CORE).is_ok_and(|c| c != &cat) {
            generation += 1;
            cat.generation = generation;
            batch.generation = generation;
        }
        hub.register(cat.clone()).unwrap();
        let cursor = hub.ingest(batch).unwrap();
        let (_, measured) = hub.evidence(cursor).unwrap();
        for s in &measured.samples {
            let m = &b.metrics[&s.id];
            assert_eq!(s.value, m.value.map(Value::Gauge));
            assert_eq!(hub.descriptor(CORE, &s.id).unwrap().unit, m.unit);
            count += 1;
            nulls += usize::from(m.value.is_none());
        }
        archive
            .append(&[Record {
                catalog: Arc::new(cat),
                batch: measured.clone(),
            }])
            .unwrap();
        saved.push(measured.clone());
    }
    drop(archive);
    let mut db = Archive::new(path.clone(), limits, f.permit.clone());
    let mut restored = 0;
    for id in frames
        .iter()
        .flat_map(|b| b.metrics.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let page = db
            .series(
                CORE,
                id,
                frames[0].utc * 1000 - 1,
                frames.last().unwrap().utc * 1000,
            )
            .unwrap();
        assert!(!page.truncated);
        for group in page.epochs {
            for b in group.batches {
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
                restored += 1;
            }
        }
    }
    assert_eq!(count, restored);
    drop(db);
    eprintln!(
        "reopened {} batches / {} samples / {} nulls / {} epochs / {} bytes",
        frames.len(),
        count,
        nulls,
        generation,
        echo_path(&path).metadata().unwrap().len()
    );
    erase(&echo_path(&path)).unwrap();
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
