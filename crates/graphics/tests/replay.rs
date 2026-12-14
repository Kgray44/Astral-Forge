use astral_graphics::{analysis::*, *};
use astral_sentinel::v1::*;
const CSV: &str = include_str!("../fixtures/default.csv");
const V2: &str = include_str!("../fixtures/v2.csv");
#[test]
fn etw_exclusive_and_storage_reserved() {
    use astral_sentinel::admission::*;
    let mut g = Governor::default();
    let mut env = Conditions::default();
    let budget = capture_budget(4, 0).unwrap();
    assert_eq!(g.admit(0, budget.clone(), &env), Err(Fault::Denied));
    env.approved = budget.activities.clone();
    env.free = Some([RESERVE + budget.write_bytes[0], RESERVE + 1]);
    assert_eq!(g.admit(0, budget.clone(), &env), Err(Fault::Exhausted));
    env.free = Some([RESERVE + 512 * 1024 * 1024; 2]);
    let key = g.admit(0, budget.clone(), &env).unwrap();
    assert_eq!(g.admit(1, budget, &env), Err(Fault::Conflict));
    assert_eq!(g.revoked(12_000_000, &env), vec![key]);
    assert!(g.release(key));
}
fn anchor() -> Anchor {
    Anchor::Task {
        boot: "epoch".into(),
        id: 42,
        creation_ticks: "12345".into(),
    }
}
#[test]
fn admit_before_launch_then_discover_real_columns_and_revoke_while_idle() {
    use astral_sentinel::{
        admission::{Activity, Conditions, RESERVE},
        hub::Hub,
        runtime::Runtime,
        schedule::Scheduler,
    };
    let mut runtime = Runtime::new(
        Hub::new(32, 8 << 20).unwrap(),
        Scheduler::new(32).unwrap(),
        stamp(0),
    )
    .unwrap();
    let mut budget = capture_budget(2, 0).unwrap();
    budget.activities.insert(Activity::Benchmark);
    let mut env = Conditions {
        approved: budget.activities.clone(),
        free: Some([RESERVE + 512 * 1024 * 1024; 2]),
        ac: true,
        quiet: true,
        visible_stop: true,
        watchdog: true,
        ..Conditions::default()
    };
    let cancel = Cancellation::default();
    let (denied, pipe) = PresentMon::pending(anchor()).unwrap().split();
    assert_eq!(
        runtime.connect(NAME, denied, budget.clone(), &env, &cancel),
        Err(Fault::Denied)
    );
    assert!(!pipe.is_attached());
    env.fresh_safe_sensors = true;
    let (provider, input) = PresentMon::pending(anchor()).unwrap().split();
    let mut csv = V2.lines();
    let header = csv.next().unwrap();
    assert_eq!(input.bind_header(header), Err(Fault::Conflict));
    runtime
        .connect(NAME, provider, budget, &env, &cancel)
        .unwrap();
    assert!(input.is_attached());
    let pending = runtime.hub().discover(NAME).unwrap();
    assert_eq!(pending.privileges["ETW.realtime"], Capability::Unavailable);
    assert!(pending
        .metrics
        .iter()
        .all(|d| d.state == Capability::Unavailable));
    let subscribe = Request::Subscribe {
        mode: Mode::Event,
        ids: vec!["FrameTime".into()],
    };
    assert_eq!(
        runtime.manage(NAME, subscribe.clone(), &cancel),
        Err(Fault::Unavailable)
    );
    assert_eq!(input.bind_header("unexpected"), Err(Fault::Incompatible));
    input.bind_header(header).unwrap();
    assert_eq!(input.bind_header(header), Err(Fault::Conflict));
    let Reply::Catalog(c) = runtime.manage(NAME, Request::Discover, &cancel).unwrap() else {
        panic!()
    };
    assert_eq!(c.generation, 2);
    assert_eq!(c.privileges["ETW.realtime"], Capability::Available);
    let row = csv.next().unwrap();
    assert_eq!(input.ingest(row, 10), Err(Fault::Conflict));
    runtime.manage(NAME, subscribe, &cancel).unwrap();
    input.ingest(row, 10).unwrap();
    runtime.advance(stamp(1000), &env).unwrap();
    let Reply::Batch(b) = runtime
        .manage(NAME, Request::Next { stamp: stamp(1000) }, &cancel)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(b.samples[0].age_us, 990);
    assert_eq!(b.generation, 2);
    env.quiet = false;
    assert_eq!(runtime.advance(stamp(1100), &env).unwrap(), [NAME]);
    assert!(!input.is_attached());
    assert_eq!(input.bind_header(header), Err(Fault::Disconnected));
}

#[test]
fn host_owns_lifetime_and_expires_at_boundary() {
    use astral_sentinel::{
        admission::{Conditions, RESERVE},
        hub::Hub,
        runtime::Runtime,
        schedule::Scheduler,
    };
    let mut runtime = Runtime::new(
        Hub::new(32, 8 << 20).unwrap(),
        Scheduler::new(32).unwrap(),
        stamp(0),
    )
    .unwrap();
    let budget = capture_budget(4, 0).unwrap();
    let env = Conditions {
        approved: budget.activities.clone(),
        free: Some([RESERVE + 512 * 1024 * 1024; 2]),
        ..Conditions::default()
    };
    let mut csv = CSV.lines();
    let (provider, input) = PresentMon::new(anchor(), csv.next().unwrap(), Verification::Synthetic)
        .unwrap()
        .split();
    let cancel = Cancellation::default();
    runtime
        .connect(NAME, provider, budget, &env, &cancel)
        .unwrap();
    let sub = Request::Subscribe {
        mode: Mode::Event,
        ids: vec!["MsBetweenPresents".into()],
    };
    runtime.manage(NAME, sub.clone(), &cancel).unwrap();
    let row = csv.next().unwrap();
    input.ingest(row, 0).unwrap();
    runtime.advance(stamp(STALE_US), &env).unwrap();
    let Reply::Batch(batch) = runtime
        .manage(
            NAME,
            Request::Next {
                stamp: stamp(STALE_US),
            },
            &cancel,
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(batch.samples[0].quality, Quality::Stale);
    assert!(batch.samples[0].value.is_none());
    input.disconnect(Fault::Disconnected).unwrap();
    runtime.manage(NAME, Request::Recover, &cancel).unwrap();
    runtime.manage(NAME, sub, &cancel).unwrap();
    input.ingest(row, STALE_US + 1).unwrap();
    runtime.advance(stamp(STALE_US + 1000), &env).unwrap();
    let Reply::Batch(b) = runtime
        .manage(
            NAME,
            Request::Next {
                stamp: stamp(STALE_US + 1000),
            },
            &cancel,
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(b.samples[0].value, Some(Value::Gauge(10.)));
    assert_eq!(runtime.advance(stamp(12_000_000), &env).unwrap(), [NAME]);
    assert_eq!(input.ingest(row, 12_000_000), Err(Fault::Disconnected));
}
fn stamp(t: u64) -> Stamp {
    Stamp {
        boot: "epoch".into(),
        run: "test".into(),
        mono_us: t,
        utc_us: 1_000_000 + t,
    }
}
fn call(p: &mut PresentMon, r: Request) -> Response {
    p.handle(r, &Cancellation::default())
}
fn subscribe(p: &mut PresentMon) -> Catalog {
    let Reply::Catalog(cat) = call(p, Request::Discover).unwrap() else {
        panic!()
    };
    cat.validate().unwrap();
    let ids = cat
        .metrics
        .iter()
        .filter(|d| d.state == Capability::Available)
        .map(|d| d.id.clone())
        .collect();
    assert_eq!(
        call(
            p,
            Request::Subscribe {
                mode: Mode::Event,
                ids
            }
        ),
        Ok(Reply::Ready)
    );
    cat
}
fn start(csv: &str) -> PresentMon {
    let mut p = PresentMon::new(
        anchor(),
        csv.lines().next().unwrap(),
        Verification::Synthetic,
    )
    .unwrap();
    assert_eq!(call(&mut p, Request::Initialize), Ok(Reply::Ready));
    subscribe(&mut p);
    p
}
fn next(p: &mut PresentMon, t: u64) -> Batch {
    let Reply::Batch(batch) = call(p, Request::Next { stamp: stamp(t) }).unwrap() else {
        panic!()
    };
    let data = serde_json::to_vec(&Envelope::new(&batch)).unwrap();
    let copy = serde_json::from_slice::<Envelope<Batch>>(&data)
        .unwrap()
        .open()
        .unwrap();
    assert_eq!(copy, batch);
    batch
}
fn replay(csv: &str) -> serde_json::Value {
    let mut p = start(csv);
    let mut a = Analysis::new(Some(60.), 1_000_000).unwrap();
    for (index, row) in csv.lines().skip(1).enumerate() {
        let t = index as u64;
        p.ingest(row, t).unwrap();
        a.push(&next(&mut p, t)).unwrap();
    }
    serde_json::to_value(a.finish().unwrap()).unwrap()
}

#[test]
fn streams_are_separate_and_missing_is_not_zero() {
    let report = replay(CSV);
    let a = &report["0xA"];
    assert_eq!(a["presented"]["n"], 4);
    assert_eq!(a["presented"]["mean_fps"], 1000. / 15.);
    assert_eq!(a["displayed"]["mean_fps"], 50.);
    assert_eq!(a["application"]["n"], 3);
    assert_eq!(a["counts"]["generated"], 1);
    assert_eq!(a["counts"]["composed"], 4);
    assert_eq!(a["counts"]["over_nominal_period"], 1);
    assert_eq!(a["counts"]["missing_display_timestamp"], 1);
    assert_eq!(a["means_ms"]["derived.cpu_start_to_display"][1], 11.);
    assert_eq!(a["means_ms"]["MsAllInputToPhotonLatency"][0], 1);
    assert_eq!(report["0xB"]["presented"]["mean_fps"], 50.);
    let v2 = replay(V2);
    assert_eq!(v2["0xC"]["counts"]["undisplayed_v2"], 1);
    assert!(v2["0xC"]["presented"].is_null());
    assert_eq!(v2["0xC"]["means_ms"]["DisplayLatency"][1], 14.);
}

#[test]
fn percentiles_lows_and_pacing() {
    let mut v = vec![Some(10.); 1000];
    for x in &mut v[0..9] {
        *x = Some(30.)
    }
    v[999] = Some(50.);
    let s = statistics(&v).unwrap().unwrap();
    assert_eq!(s.p99_ms, 10.);
    assert_eq!(s.p999_ms, 30.);
    assert_eq!(s.low_1_fps, Some(31.25));
    assert_eq!(s.low_01_fps, Some(20.));
    assert_eq!(
        (s.longest_slow_run, s.stutter_episodes, s.slow_frames),
        (9, 2, 10)
    );
    assert!((s.episodes_per_min - 120000. / 10220.).abs() < 1e-9);
    let s = statistics(&[Some(10.), Some(20.)]).unwrap().unwrap();
    assert_eq!(s.median_fps, 75.);
    assert_eq!(s.p50_ms, 15.);
    assert_eq!(s.variance_ms2, 25.);
    assert_eq!(s.stddev_ms, 5.);
    assert_eq!(s.pacing_cv, 1. / 3.);
    assert!(s.low_1_fps.is_none());
    assert!(statistics(&[None]).unwrap().is_none());
    for x in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(statistics(&[Some(x)]).is_err())
    }
    assert!(matches!(
        statistics(&vec![None; MAX_ROWS + 1]),
        Err(Fault::Exhausted)
    ));
}

#[test]
fn seeded_intervals_are_scale_invariant() {
    let mut seed = 0x31415926u32;
    for n in 1..128 {
        let data: Vec<_> = (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                Some(1. + (seed % 100) as f64)
            })
            .collect();
        let slow: Vec<_> = data.iter().map(|x| x.map(|v| v * 2.)).collect();
        let a = statistics(&data).unwrap().unwrap();
        let b = statistics(&slow).unwrap().unwrap();
        assert_eq!(a.mean_fps, 2. * b.mean_fps);
        assert_eq!(a.pacing_cv, b.pacing_cv);
        assert_eq!(a.stutter_episodes, b.stutter_episodes);
        assert!(a.p50_ms <= a.p95_ms && a.p95_ms <= a.p99_ms && a.p99_ms <= a.p999_ms);
    }
}

#[test]
fn queue_overflow_age_order_and_reset() {
    let mut p = start(CSV);
    let row = CSV.lines().nth(1).unwrap();
    assert_eq!(
        call(&mut p, Request::Next { stamp: stamp(0) }),
        Ok(Reply::Idle)
    );
    for t in 0..300 {
        p.ingest(row, t).unwrap()
    }
    assert_eq!(
        call(&mut p, Request::Next { stamp: stamp(43) }),
        Err(Fault::Invalid)
    );
    let batch = next(&mut p, 300);
    assert!(batch.gap);
    assert_eq!(batch.samples[0].age_us, 256);
    assert!(p.ingest(row, 299).is_err());
    let stale = next(&mut p, STALE_US + 300);
    assert!(
        stale.gap
            && stale
                .samples
                .iter()
                .all(|s| s.quality == Quality::Stale && s.value.is_none())
    );
    let Reply::Health(h) = call(&mut p, Request::Health).unwrap() else {
        panic!()
    };
    assert_eq!(h.diagnostics["overruns"], 44);
    assert_eq!(call(&mut p, Request::Unsubscribe), Ok(Reply::Ready));
    assert!(p.ingest(row, STALE_US + 301).is_err());
}

#[test]
fn loss_denial_recovery_and_shutdown() {
    let mut p = start(CSV);
    for (i, (fault, state)) in [
        (Fault::Denied, Capability::Denied),
        (Fault::Disconnected, Capability::Gone),
        (Fault::Unsupported, Capability::Unsupported),
        (Fault::Failed, Capability::Failed),
    ]
    .into_iter()
    .enumerate()
    {
        p.disconnect(fault);
        let Reply::Health(h) = call(&mut p, Request::Health).unwrap() else {
            panic!()
        };
        assert_eq!(h.state, state);
        assert_eq!(call(&mut p, Request::Discover), Err(fault));
        assert_eq!(call(&mut p, Request::Recover), Ok(Reply::Ready));
        assert_eq!(subscribe(&mut p).generation, i as u64 + 2);
        p.ingest(CSV.lines().nth(1).unwrap(), 1).unwrap();
        assert!(next(&mut p, 1).gap);
    }
    let stop = Cancellation::default();
    stop.cancel();
    assert_eq!(
        p.handle(Request::Next { stamp: stamp(1) }, &stop),
        Err(Fault::Cancelled)
    );
    assert_eq!(p.handle(Request::Shutdown, &stop), Ok(Reply::Stopped));
    assert_eq!(call(&mut p, Request::Shutdown), Ok(Reply::Stopped));
}

#[test]
fn bad_schema_pid_paths_nonfinite_and_wrong_run() {
    for header in [
        "A,B",
        "ProcessID,ProcessID",
        "Application,ProcessID,SwapChainAddress,CPUStartQPC,FrameTime,Unknown",
    ] {
        assert!(PresentMon::new(anchor(), header, Verification::Synthetic).is_err())
    }
    let mut p = start(CSV);
    let row = CSV.lines().nth(1).unwrap();
    for text in [
        row.replace("42", "43"),
        row.replace("scene.exe", "C:\\private"),
        row.replace("-0.5", "NaN"),
        format!("{row},extra"),
        "a".repeat(MAX_LINE + 1),
    ] {
        assert!(p.ingest(&text, 1).is_err());
    }
    p.ingest(row, 1).unwrap();
    let mut b = next(&mut p, 1);
    assert!(b.gap);
    let mut a = Analysis::new(None, 1).unwrap();
    a.push(&b).unwrap();
    assert!(a.push(&b).is_err());
    b.sequence += 1;
    b.stamp.run = "next".into();
    assert!(a.push(&b).is_err());
    call(&mut p, Request::Unsubscribe).unwrap();
    assert_eq!(
        call(
            &mut p,
            Request::Subscribe {
                mode: Mode::Event,
                ids: vec!["DisplayedTime".into()]
            }
        ),
        Err(Fault::Unsupported)
    );
    assert_eq!(
        call(
            &mut p,
            Request::Subscribe {
                mode: Mode::Event,
                ids: vec!["MsGPUWait".into()]
            }
        ),
        Ok(Reply::Ready)
    );
    p.ingest(row, 2).unwrap();
    assert_eq!(next(&mut p, 2).samples.len(), 1)
}
