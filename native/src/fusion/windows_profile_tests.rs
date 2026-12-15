//! Synthetic policy, cancellation, and Directory tests. No native readers.
use super::*;
use astral_sentinel::admission::RESERVE;
use std::collections::BTreeSet;

fn rotation() -> (Fusion, Conditions) {
    let selection: Selection = serde_json::from_str(
        r#"{"version":1,"profile":"Windows","adaptive":true,"custom_seconds":2,"sensors":false}"#,
    )
    .unwrap();
    let mut f = Fusion::new(
        Directory::default(),
        selection,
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
fn windows_is_explicit_and_owns_only_one_scheduled_source() {
    let (mut f, c) = rotation();
    assert_eq!(Selection::default().profile, Profile::Standard);
    assert_eq!(f.policy.sources, BTreeSet::from([Source::Pnp]));
    assert_eq!(
        (f.policy.core_seconds, f.policy.series, f.policy.flush),
        (1, 4096, 5)
    );
    assert!(f.policy.diagnostics.is_empty());
    for src in Source::ALL {
        assert!(matches!(f.read_once(src), Err(Fault::Denied)));
        if src != Source::Pnp {
            assert_eq!(f.start(src, &c), Err(Fault::Denied));
        }
    }
    assert_eq!(
        f.host
            .reserve_host(background(SECOND, 1, &["pdh.windows.core"]), &c),
        Err(Fault::Conflict)
    );
    let rows = f.providers();
    let names: BTreeSet<_> = rows.iter().map(|r| r.provider.as_str()).collect();
    assert_eq!(names.len(), rows.len());
    assert!(rows.len() <= 64);
    for name in ["process", "thread", "display", "audio", "events"] {
        assert!(names.contains(format!("windows.{name}").as_str()));
    }
    for name in ["windows.gpu", "windows.inventory"] {
        assert!(rows
            .iter()
            .any(|r| r.provider == name && r.status.starts_with("Held")));
    }
}

#[test]
fn pressure_and_cancellation_do_not_dispatch_windows_work() {
    let (mut f, mut c) = rotation();
    assert!(!f.windows_held(&c, false));
    assert!(f.windows_held(&c, true));
    f.adaptive.context.thermal_pressure = true;
    assert!(f.windows_held(&c, false));
    f.adaptive.context.thermal_pressure = false;
    c.free = Some([RESERVE + (128 << 20), RESERVE + (32 << 20)]);
    f.leases(&c).unwrap();
    assert!(f.storage.is_none());
    assert!(f.windows_held(&c, false));
    assert!(f.host.host_valid(f.core.unwrap(), &c));
    f.cancel.cancel();
    assert_eq!(
        f.step(false, |_, _| panic!("cancelled delivery")),
        Err(Fault::Cancelled)
    );
    assert!(f.projection.directory.manifest().unwrap().is_empty());
}

#[test]
fn manual_and_rotation_share_attempts_even_across_failed_epochs() {
    let start = Instant::now();
    let mut manual = WindowsStarts::default();
    let period = Duration::from_secs(30);
    for source in [Source::Display, Source::Audio, Source::Events] {
        assert_eq!(manual.claim(source, start), Ok(()));
    }
    let mut rotating = std::mem::take(&mut manual);
    for source in [Source::Display, Source::Audio, Source::Events] {
        let before = start + period - Duration::from_micros(1);
        assert_eq!(
            rotating.claim(source, before),
            Err(Duration::from_micros(1))
        );
        assert_eq!(rotating.claim(source, start + period), Ok(()));
    }
    manual = std::mem::take(&mut rotating);
    assert_eq!(manual.claim(Source::Events, start + period), Err(period));
    assert_eq!(manual.claim(Source::Events, start + period * 2), Ok(()));
}

#[test]
fn fresh_windows_epoch_respects_cooldown_before_worker_discovery() {
    let (mut f, c) = rotation();
    let now = Instant::now();
    for source in [Source::Display, Source::Audio, Source::Events] {
        f.windows_starts.claim(source, now).unwrap();
    }
    // A missing executable would immediately register a fault if opened.
    f.install = std::env::current_exe().unwrap();
    for _ in 0..5 {
        f.windows_step(&c, false, &mut |_, _| panic!("unexpected delivery"));
        f.stamp.mono_us += SECOND;
    }
    for row in f.windows_states() {
        let task = matches!(row.provider.as_str(), "windows.process" | "windows.thread");
        assert_eq!(row.retry_ms.is_some(), task, "{}", row.provider);
    }
}

fn page(sequence: u64, index: usize) -> Batch {
    Batch {
        provider: "windows.process".into(),
        provider_version: "1".into(),
        generation: 1,
        sequence,
        stamp: Stamp {
            boot: "fixture".into(),
            run: "synthetic".into(),
            mono_us: sequence * SECOND,
            utc_us: (sequence + 10) * SECOND,
        },
        gap: sequence == 1,
        samples: vec![Sample {
            id: format!("metric-{index:06}"),
            value: Some(Value::Gauge(12.0)),
            quality: Quality::Good,
            uncertainty: Some(0.5),
            age_us: 250_000,
            interval_us: 0,
        }],
    }
}

#[test]
fn sparse_directory_reads_keep_the_observation_clock_and_expire_at_the_boundary() {
    let mut current = DirectoryBatch {
        latest: page(1, 0),
        rotated: BTreeMap::new(),
    };
    assert_eq!(current.replace(&page(2, 1)), Some(SECOND));
    let id = "metric-000000";
    let retained = current.selected(id, 2_500_000, 2 * SECOND).unwrap();
    assert_eq!(retained.sequence, 1);
    assert!(retained.gap);
    assert_eq!(retained.samples[0].age_us, 1_750_000);
    assert_eq!(retained.samples[0].value, Some(Value::Gauge(12.0)));
    let expired = current.selected(id, 2_750_000, 2 * SECOND).unwrap();
    assert_eq!(expired.sequence, 1);
    assert_eq!(expired.samples[0].quality, Quality::Stale);
    assert!(expired.samples[0].value.is_none() && expired.samples[0].uncertainty.is_none());

    let mut missing = page(3, 0);
    missing.samples[0].expire(Quality::Gone);
    current.replace(&missing);
    current.replace(&page(4, 1));
    let gone = current.selected(id, 4 * SECOND, 2 * SECOND).unwrap();
    assert_eq!(gone.sequence, 3);
    assert_eq!(gone.samples[0].quality, Quality::Gone);
    assert!(gone.samples[0].value.is_none());
    let mut gap = page(5, 1);
    gap.gap = true;
    current.replace(&gap);
    assert!(current.selected(id, 5 * SECOND, 2 * SECOND).is_none());
}

#[test]
fn a_reused_task_id_cannot_inherit_an_earlier_directory_value() {
    let mut view = Projection::default();
    let mut catalog = crate::directory::fixture::catalog(0, 2, 1);
    catalog.provider = "windows.process".into();
    view.update(&catalog, &page(1, 0)).unwrap();
    view.update(&catalog, &page(2, 1)).unwrap();
    let revision = view.directory.manifest().unwrap()[0].revision;
    let latest = |rev| {
        view.directory
            .latest("windows.process", rev, "metric-000000")
    };
    assert_eq!(latest(revision).unwrap().unwrap().body.sequence, 1);

    let mut renewed = crate::directory::fixture::catalog(0, 2, 2);
    renewed.provider = catalog.provider.clone();
    let mut next = page(1, 1);
    next.generation = 2;
    view.update(&renewed, &next).unwrap();
    let new_rev = view.directory.manifest().unwrap()[0].revision;
    assert_ne!(revision, new_rev);
    assert!(matches!(
        view.directory
            .latest(&catalog.provider, revision, "metric-000000"),
        Err(Fault::Disconnected)
    ));
    assert!(view
        .directory
        .latest(&catalog.provider, new_rev, "metric-000000")
        .unwrap()
        .is_none());
    view.forget(&catalog.provider);
    assert!(view.directory.manifest().unwrap().is_empty());
}
