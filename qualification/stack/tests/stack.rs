use astral_echo::store::{Policy, Store, Tier};
use astral_graphics::PresentMon;
use astral_hardware::Source;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions, Governor},
    hub::Hub,
    sdk::Tape,
    v1::*,
};

#[cfg(windows)]
#[test]
fn hardware_and_gpu_keys_survive_host_composition() {
    use astral_gpu::Source as Gpu;
    let c = Conditions {
        approved: [Activity::LowLevel].into(),
        external_sensor_clear: true,
        ..Default::default()
    };
    let claim = |s: Gpu| s.budget(5_000_000, 10_000_000, 1).unwrap();
    let mut g = Governor::default();
    let compute = g.admit(0, claim(Gpu::Compute), &c).unwrap();
    assert_eq!(g.admit(0, claim(Gpu::Engines), &c), Err(Fault::Conflict));
    assert!(g.release(compute));
    for src in [Gpu::Nvml, Gpu::Nvapi, Gpu::Adl, Gpu::Igcl] {
        let graphics = claim(src);
        assert!(graphics.activities.contains(&Activity::LowLevel));
        assert!(graphics.exclusive.contains(&"sensor.low-level".to_string()));
        assert_eq!(
            g.admit(0, graphics.clone(), &Conditions::default()),
            Err(Fault::Denied)
        );
        let lease = g.admit(0, graphics, &c).unwrap();
        // A passive SM2 reader can still represent a polling owner.
        let mut passive = astral_qualification::budget(Activity::Background);
        passive.exclusive = Source::Hwinfo.resources();
        assert_eq!(g.admit(0, passive, &c), Err(Fault::Conflict));
        assert_eq!(g.revoked(1, &Conditions::default()), vec![lease]);
        assert!(g.release(lease));
    }
}

#[test]
fn single_owner_and_trace_budget() {
    for (a, b) in [
        (Source::Hwinfo, Source::Libre),
        (Source::Storage, Source::Libre),
        (Source::Storage, Source::Hwinfo),
        (Source::Hwinfo, Source::Storage),
    ] {
        let mut governor = Governor::default();
        let mut make = |source: Source| {
            governor.admit(
                0,
                Budget {
                    activities: [Activity::Background].into(),
                    duration_us: 10_000_000,
                    period_us: 1_000_000,
                    series: 1,
                    write_bytes: [0; 2],
                    exclusive: source.resources(),
                },
                &Conditions::default(),
            )
        };
        // Isolate key intersection from the additional LowLevel activity mutex.
        let lease = make(a).unwrap();
        assert_eq!(make(b), Err(Fault::Conflict));
        assert!(governor.release(lease));
    }
    for profile in astral_etw::PROFILES {
        let c = astral_etw::Config {
            profile,
            ..Default::default()
        };
        c.validate().unwrap();
        assert!(astral_etw::Config {
            duration_ms: u32::MAX,
            ..c
        }
        .validate()
        .is_err());
    }
}

#[test]
fn pcm_import_crosses_owning_tape_boundary() {
    use astral_profiling::imports::{pcm, Export};
    let export = || {
        Export{version:"1.0",capture_id:9,data:b"System,System,System,System,System,System\nDate,Time,EXEC,IPC,FREQ,AFREQ\n2026-12-14,15:29:00.100,0.7,1.25,1,1\n2026-12-14,15:29:01.100,0.7,1.75,1,1\n"}
    };
    let t = Cancellation::default();
    assert!(matches!(
        pcm(export(), "AuthenticAMD", 0x600, 0, &t),
        Err(Fault::Unsupported)
    ));
    let c = pcm(export(), "GenuineIntel", 0x600, 0, &t).unwrap();
    let tape = c.tape().unwrap();

    let mut hub = Hub::new(8, 1 << 20).unwrap();
    Tape::decode(&tape.encode().unwrap())
        .unwrap()
        .replay(&mut hub, &t)
        .unwrap();
    assert_eq!(hub.subscribe(0, 8).unwrap().batches.len(), 2);
    assert_eq!(
        hub.evidence(2).unwrap().1.samples[0].value,
        Some(Value::Gauge(1.75))
    );
}

#[test]
fn presentation_to_sentinel_to_echo() {
    let anchor = Anchor::Task {
        boot: "fixture".into(),
        id: 42,
        creation_ticks: "200".into(),
    };
    let mut p = PresentMon::new(
        anchor,
        "Application,ProcessID,SwapChainAddress,CPUStartQPC,FrameTime",
        Verification::Synthetic,
    )
    .unwrap();
    let t = Cancellation::default();
    p.handle(Request::Initialize, &t).unwrap();
    let Reply::Catalog(c) = p.handle(Request::Discover, &t).unwrap() else {
        panic!()
    };
    let mut hub = Hub::new(32, 8 << 20).unwrap();
    hub.register(c.clone()).unwrap();
    p.handle(
        Request::Subscribe {
            ids: vec!["FrameTime".into()],
            mode: Mode::Event,
        },
        &t,
    )
    .unwrap();
    assert!(p.ingest("fixture.exe,43,0x01,123,5.0", 100).is_err());
    let mut db = Store::memory(Policy {
        mib: 4,
        ..Default::default()
    })
    .unwrap();
    let mut saved = vec![];
    for i in 1..=24 {
        let at = i * 16_000;
        let row = format!("fixture.exe,42,0x01,{at},16.0");
        p.ingest(&row, at).unwrap();
        let stamp = Stamp {
            boot: "fixture".into(),
            run: "stack".into(),
            mono_us: at + 100,
            utc_us: 1_700_000_000_000_000 + at + 100,
        };
        let Reply::Batch(b) = p.handle(Request::Next { stamp }, &t).unwrap() else {
            panic!()
        };
        let cursor = hub.ingest(b).unwrap();
        let b = hub.evidence(cursor).unwrap().1;
        assert_eq!(b.samples[0].age_us, 100);
        assert_eq!(b.samples[0].value, Some(Value::Gauge(16.0)));
        saved.push(b.clone());
    }
    assert_eq!(p.handle(Request::Shutdown, &t), Ok(Reply::Stopped));
    let cancel = Cancellation::default();
    cancel.cancel();
    assert_eq!(
        db.append(&c, &saved[..4], Tier::Raw, &cancel),
        Err(Fault::Cancelled)
    );
    assert!(db.streams(0, 8).unwrap().is_empty());
    for group in saved.chunks(4) {
        db.append(&c, group, Tier::Raw, &t).unwrap();
    }
    let streams = db.streams(0, 8).unwrap();
    assert_eq!(streams.len(), 1);
    let id = streams[0].id;
    assert_eq!(db.catalog(id).unwrap(), c);
    let w = Window {
        run: "stack".into(),
        provider: Some(c.provider.clone()),
        from_us: 0,
        through_us: 1_000_000,
        after: 0,
        limit: 32,
    };
    let page = db.history(id, &w, &t).unwrap();
    assert_eq!(page.lost, 0);
    assert_eq!(page.batches, saved);
    let costs = db.costs().unwrap();
    assert!(costs.database_bytes <= 4 << 20);
    println!(
        "history rows={} sqlite_bytes={} write_calls={} query_calls={}",
        saved.len(),
        costs.database_bytes,
        costs.writes.calls,
        costs.queries.calls
    );
}

#[cfg(windows)]
#[test]
fn adapter_lifecycles_without_hardware_discovery() {
    fn check(mut adapter: impl Provider) {
        let cancelled = Cancellation::default();
        cancelled.cancel();
        let live = Cancellation::default();
        assert_eq!(
            adapter.handle(Request::Initialize, &cancelled),
            Err(Fault::Cancelled)
        );
        assert_eq!(adapter.handle(Request::Initialize, &live), Ok(Reply::Ready));
        let Reply::Health(health) = adapter.handle(Request::Health, &live).unwrap() else {
            panic!()
        };
        assert_eq!(health.state, Capability::Available);
        assert_eq!(
            adapter.handle(Request::Discover, &cancelled),
            Err(Fault::Cancelled)
        );
        assert_eq!(
            adapter.handle(Request::Shutdown, &cancelled),
            Ok(Reply::Stopped)
        );
    }
    for name in astral_windows::GROUPS {
        check(astral_windows::WindowsProvider::new(name, "fixture").unwrap());
    }
    for source in astral_gpu::SOURCES {
        check(astral_gpu::Graphics::new(source, "fixture".into()));
    }
}

#[test]
fn shared_trace_admission_in_both_orders() {
    use astral_sentinel::admission::RESERVE;
    let conditions = Conditions {
        approved: [Activity::Etw, Activity::HighFrequency, Activity::Storage].into(),
        free: Some([RESERVE + (128 << 20); 2]),
        ..Default::default()
    };
    for drive in 0..2 {
        let frames = astral_graphics::capture_budget(2, drive).unwrap();
        let mut near = Conditions {
            free: conditions.free,
            approved: conditions.approved.clone(),
            ..Default::default()
        };
        near.free.as_mut().unwrap()[drive] = RESERVE + frames.write_bytes[drive];
        let mut g = Governor::default();
        assert_eq!(g.admit(0, frames.clone(), &near), Err(Fault::Exhausted));
        for profile in astral_etw::PROFILES {
            let mut g = Governor::default();
            let events = astral_etw::Config {
                profile,
                ..Default::default()
            }
            .budget()
            .unwrap();
            let f = g.admit(0, frames.clone(), &conditions).unwrap();
            assert_eq!(
                g.admit(0, events.clone(), &conditions),
                Err(Fault::Conflict)
            );
            assert_eq!(g.revoked(1, &near), vec![f]);
            assert!(g.release(f));
            let e = g.admit(1, events, &conditions).unwrap();
            assert_eq!(
                g.admit(1, frames.clone(), &conditions),
                Err(Fault::Conflict)
            );
            assert!(g.release(e));
        }
    }
}

#[test]
fn presentmon_qpc_and_etw_coincidence_are_separate_from_arrival_time() {
    use astral_etw::correlate;
    let cancel = Cancellation::default();
    let task = Anchor::Task {
        boot: "fixture".into(),
        id: 42,
        creation_ticks: "200".into(),
    };
    let mut source = PresentMon::new(
        task,
        "Application,ProcessID,SwapChainAddress,CPUStartQPC,FrameTime,GPUBusy",
        Verification::Synthetic,
    )
    .unwrap();
    source.handle(Request::Initialize, &cancel).unwrap();
    let Reply::Catalog(cat) = source.handle(Request::Discover, &cancel).unwrap() else {
        panic!()
    };
    source
        .handle(
            Request::Subscribe {
                ids: vec!["CPUStartQPC".into(), "GPUBusy".into()],
                mode: Mode::Event,
            },
            &cancel,
        )
        .unwrap();
    source
        .ingest("fixture.exe,42,0x01,10000000,16.0,2.5", 1_050_000)
        .unwrap();
    let Reply::Batch(frame) = source
        .handle(
            Request::Next {
                stamp: astral_qualification::stamp(1_060_000),
            },
            &cancel,
        )
        .unwrap()
    else {
        panic!()
    };
    source.handle(Request::Shutdown, &cancel).unwrap();
    cat.validate().unwrap().check(&cat, &frame).unwrap();

    // A coincident numerical QPC from another session cannot join the frame.
    let recording = include_bytes!("../../../crates/etw/fixtures/memory-info.json");
    let replay = astral_qualification::replay(recording).unwrap();
    let event = replay.evidence(1).unwrap().1;
    assert!(matches!(
        correlate(&cat, &frame, event, 1000),
        Err(Fault::Incompatible)
    ));

    // Synthetic events only. Keep the recorded fixture unchanged.
    let synthetic = |ticks: &str, owner: &str| Batch {
        provider: astral_etw::NAME.into(),
        provider_version: event.provider_version.clone(),
        generation: 1,
        sequence: 1,
        gap: false,
        stamp: astral_qualification::stamp(1_000_010),
        samples: vec![astral_sentinel::sdk::reading(
            astral_etw::EVENT,
            Value::Event(
                [
                    ("kind".into(), "fixture".into()),
                    ("qpc_hz".into(), "10000000".into()),
                    ("qpc".into(), ticks.into()),
                    ("pid".into(), "42".into()),
                    ("process_creation_ticks".into(), owner.into()),
                ]
                .into(),
            ),
        )],
    };
    let row = synthetic("10000100", "200");
    let matched = correlate(&cat, &frame, &row, 10).unwrap().unwrap();
    assert_eq!(
        (matched.delta_us, matched.same_process, matched.gpu_busy_ms),
        (10, Some(true), Some(2.5))
    );
    assert!(correlate(&cat, &frame, &row, 9).unwrap().is_none());
    let reused = correlate(&cat, &frame, &synthetic("9999900", "201"), 10)
        .unwrap()
        .unwrap();
    assert_eq!((reused.delta_us, reused.same_process), (-10, Some(false)));
    assert!(matches!(
        correlate(&cat, &frame, &synthetic("bad", "200"), 10),
        Err(Fault::Invalid)
    ));
}
