use astral_echo::store::{Policy, Store, Tier};
use astral_graphics::PresentMon;
use astral_hardware::Source;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions, Governor},
    hub::Hub,
    sdk::Tape,
    v1::*,
};

#[test]
fn single_owner_and_trace_budget() {
    for (a, b) in [
        (Source::Hwinfo, Source::Libre),
        (Source::Storage, Source::Libre),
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
