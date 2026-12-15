mod common;
use astral_echo::{runtime::Inbox, store::*, v1::*};
use astral_sentinel::{hub::Hub, sdk::reading};
use common::*;
use std::{collections::BTreeMap, sync::Arc};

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
fn utc_projection_keeps_latest_frames_in_order_across_device_replacement() {
    let (mut c, mut batches) = fixture("%", &[0.; 513]);
    for b in &mut batches {
        // Several receipts per second share a UTC stamp. Cursor breaks ties.
        b.stamp.utc_us = DAY + (b.sequence / 10) * SECOND;
        b.stamp.mono_us = b.sequence * (SECOND / 10);
    }
    let mut db = store();
    let stop = Cancellation::default();
    for chunk in batches[..512].chunks(64) {
        db.append(&c, chunk, Tier::Raw, &stop).unwrap();
    }
    c.generation += 1;
    c.devices[0].anchor = Anchor::Persistent("replacement".into());
    batches[512].generation = c.generation;
    batches[512].samples[0].expire(Quality::Denied);
    db.append(&c, &batches[512..], Tier::Raw, &stop).unwrap();
    let mut query = |end| db.series_utc(&c.provider, "test.0", DAY, end, &stop);
    assert!(matches!(query(DAY + 300 * SECOND + 1), Err(Fault::Invalid)));
    let page = query(DAY + 300 * SECOND).unwrap();
    assert!(page.truncated);
    assert_eq!(page.epochs.len(), 2);
    let old = &page.epochs[0];
    assert_eq!(old.batches.len(), 511);
    assert_eq!(old.batches[0].sequence, 2);
    assert_eq!(old.batches[510].sequence, 512);
    assert_ne!(old.catalog.devices, c.devices);
    let new = &page.epochs[1];
    assert_eq!(new.catalog, c);
    assert!(new.batches[0].gap);
    assert_eq!(new.batches[0].samples, batches[512].samples);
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
fn live_storage_admission_precedes_any_file_creation() {
    let path = std::env::temp_dir().join(format!(
        "astral-echo-admission-{}.sqlite",
        std::process::id()
    ));
    assert!(!path.exists());
    let policy = Policy {
        mib: 4,
        ..Default::default()
    };
    assert!(matches!(
        Store::open(&path, policy, |_| Err(Fault::Denied)),
        Err(Fault::Denied)
    ));
    assert!(!path.exists());
    let opened = Store::open(&path, policy, |budget| {
        assert_eq!(budget, 20 << 20);
        Ok(())
    });
    match opened {
        Ok(mut s) => {
            let (c, b) = fixture("%", &[1., 2.]);
            let mut reader = s.reader().unwrap();
            assert!(reader.streams(0, 1).unwrap().is_empty());
            s.append(&c, &b, Tier::Raw, &Cancellation::default())
                .unwrap();
            let stop = Cancellation::default();
            assert_eq!(reader.catalog(1).unwrap(), c);
            assert_eq!(reader.history(1, &window(), &stop).unwrap().batches, b);
            let t = reader
                .track(1, "test.0", &window(), Default::default(), &stop)
                .unwrap();
            assert_eq!(t.points().len(), 2);
            let layout = s.layout().unwrap();
            assert_eq!(layout.database_bytes, path.metadata().unwrap().len());
            assert_eq!((layout.frames, layout.streams), (2, 1));
            drop(reader);
            drop(s);
            let mut s = Store::open(&path, policy, |_| Ok(())).unwrap();
            assert_eq!(
                s.history(1, &window(), &Cancellation::default())
                    .unwrap()
                    .batches,
                b
            );
            drop(s);
            std::fs::remove_file(&path).unwrap();
        }
        #[cfg(windows)]
        Err(Fault::Exhausted | Fault::Unavailable) => {
            assert!(!path.exists(), "pressure must stop open before allocation");
        }
        Err(e) => panic!("unexpected admission error {e:?}"),
    }
}

#[test]
fn batch_window_and_late_sample_membership_differ() {
    let (c, mut b) = fixture("%", &[1., 2., 3.]);
    b[1].samples[0].age_us = SECOND / 2;
    let stop = Cancellation::default();
    let mut db = store();
    let id = db.append(&c, &b, Tier::Raw, &stop).unwrap();
    let when = SECOND + SECOND / 2;
    let w = Window {
        from_us: when,
        through_us: when,
        ..window()
    };
    assert!(db.history(id, &w, &stop).unwrap().batches.is_empty());
    let t = db
        .track(id, "test.0", &w, Default::default(), &stop)
        .unwrap();
    assert_eq!(t.points()[0].at_us, when);
    assert_eq!(t.points()[0].gauge(), Ok(2.));
}

#[test]
fn projected_free_bytes_must_exceed_each_owner_floor() {
    use astral_sentinel::admission::RESERVE;
    let mut b: StorageBudget =
        serde_json::from_str(r#"{"policy":{"mib":4,"raw_us":2000000},"commit_frames":4}"#).unwrap();
    assert_eq!(b.policy.ten_us, 30 * DAY);
    b.c_free_bytes = RESERVE + 321;
    b.d_free_bytes = RESERVE + 456;
    b.volume_free_bytes = RESERVE + 123;
    let ok = [b.c_free_bytes, b.d_free_bytes, b.volume_free_bytes].map(|n| n + (20 << 20) + 1);
    assert_eq!(b.check_windows(ok), Ok(()));
    for i in 0..3 {
        let mut at = ok;
        at[i] -= 1;
        assert_eq!(b.check_windows(at), Err(Fault::Exhausted));
        at[i] = 0;
        assert_eq!(b.check_windows(at), Err(Fault::Exhausted));
    }
    b.volume_free_bytes = 1;
    assert_eq!(
        b.check_windows([ok[0], ok[1], RESERVE + (20 << 20)]),
        Err(Fault::Exhausted)
    );
    for invalid in [
        r#"{"policy":{"mib":3}}"#,
        r#"{"policy":{"raw_us":0}}"#,
        r#"{"policy":{"minute_us":1}}"#,
        r#"{"policy":{"event_us":1}}"#,
        r#"{"policy":{"benchmark_us":0}}"#,
        r#"{"policy":{"critical_us":0}}"#,
        r#"{"policy":{"event_us":9007199254740992}}"#,
        r#"{"queue_bytes":0}"#,
        r#"{"queue_items":257}"#,
        r#"{"writer_cache_kib":16385}"#,
        r#"{"writer_cache_kib":0}"#,
        r#"{"commit_frames":65}"#,
        r#"{"commit_frames":0}"#,
        r#"{"volume_free_bytes":0}"#,
        r#"{"c_free_bytes":1}"#,
        r#"{"d_free_bytes":1}"#,
    ] {
        let bad: StorageBudget = serde_json::from_str(invalid).unwrap();
        assert_eq!(bad.validate(), Err(Fault::Invalid), "{invalid}");
    }
    assert!(serde_json::from_str::<StorageBudget>(r#"{"policy":{"raw_ms":1}}"#).is_err());
}

#[test]
fn grouped_queue_accounts_for_shared_catalog_and_splits_evidence() {
    let (c, b) = fixture("%", &[1., 2., 3., 4., 5., 6.]);
    let mut q = StorageBudget::default().inbox().unwrap();
    let mut s = store();
    assert!(matches!(s.reader(), Err(Fault::Unsupported)));
    let stop = Cancellation::default();
    let cat = Arc::new(c);
    let mut bytes = serde_json::to_vec(cat.as_ref()).unwrap().len();
    for batch in &b[..3] {
        q.offer(cat.clone(), batch.clone(), Tier::Raw).unwrap();
        bytes += serde_json::to_vec(batch).unwrap().len();
        assert_eq!(q.metrics().queue_bytes, bytes);
    }
    q.offer(cat.clone(), b[3].clone(), Tier::Critical).unwrap();
    let mut other = b[4].clone();
    other.stamp.run = "new.run".into();
    q.offer(cat.clone(), other, Tier::Critical).unwrap();
    let mut next = cat.as_ref().clone();
    next.generation += 1;
    let mut fresh = b[5].clone();
    fresh.generation = next.generation;
    fresh.stamp.run = "new.run".into();
    q.offer(Arc::new(next), fresh, Tier::Critical).unwrap();
    q.close(&mut s, &stop).unwrap();
    let costs = s.costs().unwrap();
    assert_eq!(
        (costs.writes.calls, costs.committed, q.metrics().queue_bytes),
        (4, 6, 0)
    );
    assert_eq!(s.streams(0, 8).unwrap().len(), 3);
    assert_eq!(s.history(1, &window(), &stop).unwrap().batches, b[..4]);
}

#[test]
fn failed_group_rolls_back_and_preserves_queued_tail_charge() {
    let (c, b) = fixture("%", &[1., 2., 3.]);
    let cat = Arc::new(c);
    let mut q = Inbox::new(4, MAX_FRAME).unwrap().grouped(2).unwrap();
    let mut s = store();
    let stop = Cancellation::default();
    for i in [0, 0, 2] {
        q.offer(cat.clone(), b[i].clone(), Tier::Raw).unwrap();
    }
    assert_eq!(q.flush(&mut s, &stop), Err(Fault::Conflict));
    assert!(s.streams(0, 8).unwrap().is_empty());
    assert_eq!((q.metrics().dropped, q.metrics().queue_depth), (2, 1));
    assert_eq!(
        q.metrics().queue_bytes,
        serde_json::to_vec(cat.as_ref()).unwrap().len() + serde_json::to_vec(&b[2]).unwrap().len()
    );
    q.flush(&mut s, &stop).unwrap();
    assert_eq!(q.metrics().queue_bytes, 0);
    assert!(s.history(1, &window(), &stop).unwrap().batches[0].gap);
}

#[test]
fn track_cache_eviction_and_expired_streams_never_alias_reused_ids() {
    let mut store = Store::memory(Policy {
        raw_us: SECOND,
        ten_us: SECOND,
        minute_us: SECOND,
        ..Default::default()
    })
    .unwrap();
    let (mut c, mut b) = fixture("%", &[42.]);
    let stop = Cancellation::default();
    let mut ids = vec![];
    for generation in 1..=14 {
        c.generation = generation;
        c.metrics[0].original_id = format!("field-{generation}");
        b[0].generation = generation;
        let id = store.append(&c, &b, Tier::Raw, &stop).unwrap();
        ids.push(id);
        let t = store
            .track(id, "test.0", &window(), Default::default(), &stop)
            .unwrap();
        assert_eq!(t.source().generation, generation);
        assert_eq!(t.source().descriptor.original_id, c.metrics[0].original_id);
    }
    let t = store
        .track(ids[0], "test.0", &window(), Default::default(), &stop)
        .unwrap();
    assert_eq!(t.source().descriptor.original_id, "field-1");
    assert_eq!(store.maintain(2 * DAY, &stop).unwrap().removed_streams, 14);
    let id = store.append(&c, &b, Tier::Raw, &stop).unwrap();
    assert!(id > ids[13]);
    for expired in ids {
        assert_eq!(
            store
                .track(expired, "test.0", &window(), Default::default(), &stop)
                .unwrap_err(),
            Fault::Unavailable
        );
    }
}

#[test]
fn sparse_membership_and_expiry_are_independent_across_block_edges() {
    let c = astral_sentinel::sdk::Synthetic::new(34).unwrap().catalog;
    let (_, mut batches) = fixture("%", &[1., 2., 3.]);
    for (b, indices) in batches.iter_mut().zip([[0, 31], [1, 32], [2, 33]]) {
        b.samples = indices
            .map(|i| reading(&format!("test.{i}"), Value::Gauge(i as f64)))
            .to_vec();
    }
    batches[2].stamp.mono_us = 11 * SECOND;
    batches[2].stamp.utc_us = DAY + 11 * SECOND;
    let mut db = Store::memory(Policy {
        raw_us: SECOND,
        ten_us: TEN,
        minute_us: MINUTE,
        ..Default::default()
    })
    .unwrap();
    let cancel = Cancellation::default();
    let id = db.append(&c, &batches, Tier::Raw, &cancel).unwrap();
    db.maintain(DAY + 4 * SECOND, &cancel).unwrap();
    let layout = db.layout().unwrap();
    assert_eq!((layout.summaries, layout.summary_records), (8, 4));
    let at = DAY + 12 * SECOND;
    assert_eq!(db.maintain(at, &cancel).unwrap().expired, 2);
    for i in [0, 1, 31, 32] {
        let metric = format!("test.{i}");
        let rows = db.summaries(id, &metric, TEN, 0, TEN, 1).unwrap();
        assert_eq!(rows.is_empty(), i == 0 || i == 31);
        let rows = db.summaries(id, &metric, MINUTE, 0, TEN, 1).unwrap();
        assert_eq!(rows[0].1.mean, Some(i as f64));
    }
    db.maintain(at + 1, &cancel).unwrap();
    let rows = db.summaries(id, "test.2", TEN, 0, MINUTE, 1).unwrap();
    assert_eq!((rows[0].0, rows[0].1.mean), (TEN, Some(2.)));
    db.maintain(DAY + 2 * MINUTE, &cancel).unwrap();
    assert_eq!(db.layout().unwrap().summaries, 0);
    assert!(db.streams(0, 1).unwrap().is_empty());
}
