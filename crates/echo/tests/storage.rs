mod common;
use astral_echo::{runtime::Inbox, store::*, v1::*};
use astral_sentinel::{hub::Hub, sdk::reading};
use common::*;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[test]
fn validated_hub_contract_and_paged_replay() {
    let (c, bs) = fixture("%", &[4., 70., 8.]);
    let mut hub = Hub::new(4, MAX_FRAME).unwrap();
    hub.register(c.clone()).unwrap();
    let mut s = store();
    let stop = Cancellation::default();
    let mut id = 0;
    for b in &bs {
        let cursor = hub.ingest(b.clone()).unwrap();
        let (cat, validated) = hub.evidence(cursor).unwrap();
        id = s
            .append(cat, std::slice::from_ref(validated), Tier::Raw, &stop)
            .unwrap();
    }
    assert_eq!(s.catalog(id).unwrap(), c);
    let mut w = window();
    w.limit = 2;
    let mut page = s.history(id, &w, &stop).unwrap();
    assert_eq!(page.batches, bs[..2]);
    w.after = page.cursor;
    page = s.history(id, &w, &stop).unwrap();
    assert_eq!(page.batches, bs[2..]);
    w.run = "other".into();
    assert_eq!(s.history(id, &w, &stop), Err(Fault::Incompatible));
    assert_eq!(s.costs().unwrap().committed, 3);
    assert_eq!(s.streams(0, 1).unwrap()[0].id, id);
}

#[test]
fn generation_isolation_sequence_clock_staleness_and_atomic_rejection() {
    let (mut c, mut b) = fixture("%", &[1., 2., 3., 4., 5.]);
    let mut s = store();
    let cancel = Cancellation::default();
    b[1].samples[0].value = Some(Value::Gauge(f64::NAN));
    assert!(s.append(&c, &b, Tier::Raw, &cancel).is_err());
    assert!(s.streams(0, 8).unwrap().is_empty());
    b[1].samples[0].value = Some(Value::Gauge(2.));
    b[4].samples[0].age_us = c.metrics[0].cadence.stale_us;
    b[3].stamp.utc_us += SECOND;
    b.remove(1);
    let id = s.append(&c, &b, Tier::Raw, &cancel).unwrap();
    let result = s.history(id, &window(), &cancel).unwrap();
    assert!(result.batches.iter().all(|b| b.gap));
    let expired = &result.batches[3].samples[0];
    assert_eq!((expired.quality, &expired.value), (Quality::Stale, &None));
    assert_eq!(s.append(&c, &b, Tier::Raw, &cancel), Err(Fault::Conflict));
    c.metrics[0].original_id = "replacement".into();
    assert_eq!(s.append(&c, &b, Tier::Raw, &cancel), Err(Fault::Conflict));
    c.generation += 1;
    for x in &mut b {
        x.generation = c.generation
    }
    assert_ne!(s.append(&c, &b, Tier::Raw, &cancel).unwrap(), id);
    assert_ne!(s.catalog(id).unwrap().metrics[0].original_id, "replacement");
}

#[test]
fn compaction_preserves_spikes_distributions_events_and_distinct_lifetimes() {
    let mut s = Store::memory(Policy {
        raw_us: DAY,
        ten_us: 2 * DAY,
        minute_us: 3 * DAY,
        event_us: 4 * DAY,
        critical_us: 5 * DAY,
        benchmark_us: 6 * DAY,
        ..Default::default()
    })
    .unwrap();
    let (mut c, mut b) = fixture("ms", &[2., 99., 3., 2.]);
    for (name, kind) in [
        ("event", Kind::Event),
        ("hist", Kind::Histogram),
        (
            "total",
            Kind::Cumulative {
                bits: 64,
                wraps: false,
            },
        ),
    ] {
        let mut d = c.metrics[0].clone();
        d.id = name.into();
        d.kind = kind;
        c.metrics.push(d);
    }
    b[2].samples[0].expire(Quality::Denied);
    b[1].samples.push(reading(
        "event",
        Value::Event(BTreeMap::from([("code".into(), "pulse".into())])),
    ));
    for x in &mut b {
        x.samples.push(reading(
            "hist",
            Value::Histogram {
                bounds: vec![1.],
                counts: vec!["4".into(), "3".into()],
            },
        ));
        x.samples.push(reading(
            "total",
            Value::Count((u64::MAX - 4 + x.sequence).to_string()),
        ));
    }
    let stop = Cancellation::default();
    let id = s.append(&c, &b, Tier::Raw, &stop).unwrap();
    let mut critical = b[3].clone();
    critical.sequence = 5;
    s.append(&c, &[critical], Tier::Critical, &stop).unwrap();
    s.record("bench", &c, &b[0]).unwrap();
    s.finish("bench").unwrap();
    assert_eq!(s.record("bench", &c, &b[1]), Err(Fault::Conflict));
    assert_eq!(
        s.maintain(2 * DAY + 10 * SECOND, &stop).unwrap().compacted,
        4
    );
    for width in [TEN, MINUTE] {
        let summary = s
            .summaries(id, "test.0", width, SECOND, SECOND, 8)
            .unwrap()
            .pop()
            .unwrap()
            .1;
        assert_eq!(
            (
                summary.observations,
                summary.numeric,
                summary.quality["Denied"]
            ),
            (4, 3, 1)
        );
        assert_eq!(summary.max.as_ref().unwrap().at_us, 2 * SECOND);
        assert_eq!(summary.max.as_ref().unwrap().value, Value::Gauge(99.));
        assert_eq!(summary.min.as_ref().unwrap().value, Value::Gauge(2.));
        let (lo, hi) = summary.quantile_band(1.).unwrap();
        assert!(lo <= 99. && hi >= 99.);
        let hist = s
            .summaries(id, "hist", width, 0, MINUTE, 8)
            .unwrap()
            .pop()
            .unwrap()
            .1;
        assert_eq!(hist.histogram, Some((vec![1.], vec![16, 12])));
        let counts = s
            .summaries(id, "total", width, 0, MINUTE, 8)
            .unwrap()
            .pop()
            .unwrap()
            .1;
        assert_eq!(
            counts.max.unwrap().value,
            Value::Count(u64::MAX.to_string())
        );
    }
    let page = s.history(id, &window(), &stop).unwrap();
    assert_eq!(page.batches.len(), 2);
    assert_eq!(page.batches[0].samples.len(), 1);
    assert_eq!(page.batches[0].samples[0].id, "event");
    for day in 3..=7 {
        s.maintain(day * DAY + 10 * SECOND, &stop).unwrap();
        if day < 6 {
            assert!(s
                .summaries(id, "test.0", TEN, 0, TEN, 1)
                .unwrap()
                .is_empty());
            assert_eq!(
                s.summaries(id, "test.0", MINUTE, 0, TEN, 1)
                    .unwrap()
                    .is_empty(),
                day >= 4
            );
            assert_eq!(
                s.history(id, &window(), &stop).unwrap().batches.len(),
                if day >= 5 { 1 } else { 2 }
            );
        }
        assert_eq!(s.recording("bench").is_ok(), day < 7);
    }
    assert!(s.streams(0, 8).unwrap().is_empty());
}
#[test]
fn bounded_queue_and_shutdown() {
    let (c, b) = fixture("%", &[1., 2., 3.]);
    let mut s = store();
    let mut q = Inbox::new(1, MAX_FRAME).unwrap();
    let c = Arc::new(c);
    q.offer(c.clone(), b[0].clone(), Tier::Raw).unwrap();
    assert_eq!(
        q.offer(c.clone(), b[1].clone(), Tier::Raw),
        Err(Fault::Exhausted)
    );
    let stop = Cancellation::default();
    stop.cancel();
    assert_eq!(q.flush(&mut s, &stop), Err(Fault::Cancelled));
    assert_eq!(q.metrics().queue_depth, 1);
    q.close(&mut s, &Cancellation::default()).unwrap();
    assert_eq!(
        q.offer(c, b[2].clone(), Tier::Raw),
        Err(Fault::Disconnected)
    );
    assert_eq!((q.metrics().queue_depth, q.metrics().dropped), (0, 2));
    assert!(q.metrics().peak_queue_bytes > 0);
    assert_eq!(s.costs().unwrap().committed, 1);
}

#[test]
fn real_sqlite_full_is_explicit_and_prior_commits_survive() {
    let mut s = Store::memory(Policy {
        mib: 4,
        codec: Codec::Plain,
        ..Default::default()
    })
    .unwrap();
    let (mut c, mut b) = fixture("event", &[0.]);
    c.metrics[0].kind = Kind::Event;
    b[0].samples[0].value = Some(Value::Event(
        (0..64).map(|n| (n.to_string(), "a".repeat(500))).collect(),
    ));
    let cancel = Cancellation::default();
    let mut attempts = 0;
    for i in 1..=160 {
        b[0].sequence = i;
        match s.append(&c, &b, Tier::Raw, &cancel) {
            Ok(_) => attempts += 1,
            Err(Fault::Exhausted) => break,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!((1..160).contains(&attempts));
    assert!(s.costs().unwrap().database_bytes <= 4 << 20);
    assert!(!s.history(1, &window(), &cancel).unwrap().batches.is_empty());
}
#[test]
fn durable_migration_hot_journal_recovery_pressure_and_corruption() {
    let policy = Policy {
        mib: 4,
        ..Default::default()
    };
    if let Some(path) = std::env::var_os("ECHO_CHILD_DB") {
        let path = std::path::PathBuf::from(path);
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("astral-echo-test-"));
        let db = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .unwrap();
        db.execute_batch(
            "PRAGMA cache_size=2;BEGIN IMMEDIATE;UPDATE frames SET payload=zeroblob(131072);",
        )
        .unwrap();
        std::process::exit(23);
    }
    let path = std::env::temp_dir().join(format!("astral-echo-test-{}.sqlite", std::process::id()));
    assert!(!path.exists());
    assert!(matches!(
        Store::open(&path, policy, |_| Err(Fault::Denied)),
        Err(Fault::Denied)
    ));
    assert!(!path.exists());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../src/schema.sql")).unwrap();
    drop(db);
    let lease = Arc::new(AtomicBool::new(true));
    let token = lease.clone();
    let mut s = Store::open(&path, policy, move |_| {
        if token.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(Fault::Exhausted)
        }
    })
    .unwrap();
    let (c, bs) = fixture("%", &[10., 20.]);
    let stop = Cancellation::default();
    let id = s.append(&c, &bs[..1], Tier::Raw, &stop).unwrap();
    lease.store(false, Ordering::Release);
    assert_eq!(
        s.append(&c, &bs[1..], Tier::Raw, &stop),
        Err(Fault::Exhausted)
    );
    drop(s);
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "durable_migration_hot_journal_recovery_pressure_and_corruption",
        ])
        .env("ECHO_CHILD_DB", &path)
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(23));
    let mut reopened = Store::open(&path, policy, |_| Ok(())).unwrap();
    assert_eq!(
        reopened.history(id, &window(), &stop).unwrap().batches,
        bs[..1]
    );
    drop(reopened);
    let edit = |sql: &str| {
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(sql)
            .unwrap()
    };
    edit("UPDATE frames SET payload=x'01';");
    assert!(Store::open(&path, policy, |_| Ok(()))
        .unwrap()
        .history(id, &window(), &stop)
        .is_err());
    edit("PRAGMA user_version=100;");
    assert!(matches!(
        Store::open(&path, policy, |_| Ok(())),
        Err(Fault::Incompatible)
    ));
    std::fs::remove_file(path).unwrap();
}
