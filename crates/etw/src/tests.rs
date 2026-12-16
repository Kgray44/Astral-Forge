use super::*;
use crate::decode::{Data, Event, Header};
use crate::timeline::{build, Capture, Identities};

const CLOCK: Clock = Clock {
    qpc: 1_000,
    hz: 10_000_000,
    uncertainty_us: 1,
};
fn stamp() -> Stamp {
    Stamp {
        boot: "test".into(),
        run: "synthetic".into(),
        mono_us: 1_000_000,
        utc_us: 1_800_000_000_000_000,
    }
}
fn event(t: u64, data: Data) -> Event {
    Event {
        qpc: t + 1_000,
        source: Source::Thread,
        id: 36,
        opcode: 36,
        version: 2,
        cpu: 1,
        pid: 0,
        tid: 17,
        data,
    }
}
fn replay(events: Vec<Event>, loss: Loss) -> Capture {
    let mut r = Ring::new(Config::default());
    r.loss = loss;
    for e in events {
        r.push(e, CLOCK)
    }
    build(r, CLOCK, stamp(), 1000, 10_001_000, Identities::default()).unwrap()
}
fn subscribe() -> Request {
    Request::Subscribe {
        mode: Mode::Event,
        ids: vec![EVENT.into()],
    }
}
fn fake(
    _: Config,
    _: &Cancellation,
    _: &dyn Fn() -> Stamp,
    _: &mut Codes,
    _: Option<ReadySignal>,
    _: Option<&mut diagnostic::FullFaults>,
) -> Result<Capture, Fault> {
    Ok(replay(vec![event(50, Data::Ready)], Loss::default()))
}

#[test]
fn admission_and_bounded_backpressure() {
    let mut c = Config::default();
    for p in PROFILES {
        c.profile = p;
        c.duration_ms = 15_001;
        assert_eq!(c.validate(), Err(Fault::Invalid));
        c.duration_ms = 100;
        assert!(c.validate().is_ok());
        for &src in p.sources() {
            assert!((1..=32).contains(&src.filter().1.len()))
        }
    }
    c.capacity = 16385;
    assert!(c.validate().is_err());
    c.capacity = 64;
    c.buffer_kib = 128;
    c.buffers = 128;
    assert!(c.validate().is_err());
    c.buffers = 64;
    let mut r = Ring::new(c);
    for i in 0..100_000 {
        r.push(event(i, Data::Ready), CLOCK);
    }
    assert_eq!(r.data.len(), 64);
    assert_eq!(r.loss.dropped, 99936);
    assert!(std::mem::size_of::<Event>() * 16384 <= 2 * 1024 * 1024);
}

#[test]
fn rolling_preserves_anomaly_and_tail() {
    let mut r = Ring::new(Config {
        capacity: 64,
        rolling_threshold_us: Some(5),
        ..Config::default()
    });
    for n in 0..200 {
        r.push(event(n, Data::Ready), CLOCK);
    }
    r.push(
        event(
            200,
            Data::Disk {
                disk: 0,
                bytes: 4096,
                ticks: 50,
            },
        ),
        CLOCK,
    );
    for n in 201..217 {
        r.push(event(n, Data::Ready), CLOCK);
    }
    assert!(r.full());
    assert_eq!(r.loss.rotated, 153);
    assert_eq!(
        (r.data[0].qpc, r.data[47].qpc, r.data[63].qpc),
        (1153, 1200, 1216)
    );
}

#[test]
fn regular_timeline_preserves_v5_switch_identity_and_order() {
    let header = |version| Header {
        source: Source::Thread,
        id: 36,
        opcode: 36,
        version,
        qpc: 1100,
        cpu: 1,
        pid: 0,
        tid: 0,
        width: 8,
    };
    let mut bytes = [0; 32];
    bytes[..4].copy_from_slice(&17u32.to_le_bytes());
    bytes[4..8].copy_from_slice(&9u32.to_le_bytes());
    assert!(header(5).decode(&bytes[..23]).is_none());
    assert!(header(6).decode(&bytes).is_none());
    for version in 2..=5 {
        let switched = header(version).decode(&bytes).unwrap();
        let result = replay(vec![switched, event(20, Data::Ready)], Loss::default());
        let fields = &result.rows[1].fields;
        assert_eq!(fields["kind"], "cpu.switch");
        assert_eq!(fields["version"], version.to_string());
        assert_eq!(fields["tid"], "17");
        assert_eq!(fields["old_tid"], "9");
        assert_eq!(fields["derived_ready_delay_us"], "8");
        assert!(!fields.contains_key("pid"));
        assert_eq!(result.summary.counts["cpu.switch"], 1);
    }
}

#[test]
fn scheduling_order_migration_and_id_reuse() {
    let first = event(100, Data::Switch { old: 0 });
    let mut second = event(150, Data::Switch { old: 17 });
    second.tid = 9;
    let mut third = event(200, Data::Switch { old: 0 });
    third.cpu = 2;
    let mut start = event(220, Data::Thread);
    start.id = 3;
    start.pid = 4;
    let after = event(250, Data::Switch { old: 9 });
    let c = replay(
        vec![first, event(20, Data::Ready), third, second, start, after],
        Loss::default(),
    );
    assert_eq!(c.rows[1].fields["derived_ready_delay_us"], "8");
    assert_eq!(c.rows[2].fields["derived_old_execution_us"], "5");
    assert_eq!(c.rows[3].fields["derived_migrated"], "true");
    assert!(!c.rows[5].fields.contains_key("derived_migrated"));
    assert_eq!(c.rows[5].fields["pid"], "4");
    assert!(!c.rows[5].fields.contains_key("process_creation_ticks"));
}

#[test]
fn no_pairing_across_loss_or_clock_steps() {
    for loss in [
        Loss {
            events: 4,
            ..Loss::default()
        },
        Loss {
            realtime_buffers: 1,
            ..Loss::default()
        },
        Loss {
            clock_step: true,
            ..Loss::default()
        },
        Loss {
            rejected: 1,
            ..Loss::default()
        },
        Loss {
            dropped: 1,
            ..Loss::default()
        },
    ] {
        let c = replay(
            vec![
                event(0, Data::Ready),
                event(50, Data::Switch { old: 0 }),
                event(60, Data::File { key: 7, bytes: 10 }),
                event(90, Data::End { key: 7, status: 0 }),
            ],
            loss,
        );
        assert!(c.rows[0].gap);
        assert_eq!(c.rows[0].fields["kind"], "trace.gap");
        assert!(c.summary.derived_latency_us.is_empty());
        assert!(c.summary.derived_per_second.is_empty());
        assert!(!c.rows[2].fields.contains_key("derived_ready_delay_us"));
    }
}

#[test]
fn decoder_drops_paths_addresses_unknown_versions_and_truncation() {
    let header = |source, id, version| Header {
        source,
        id,
        opcode: 0,
        version,
        qpc: 1000,
        cpu: 0,
        pid: 1,
        tid: 9,
        width: 8,
    };
    let mut bytes = vec![0; 64];
    bytes[..4].copy_from_slice(&7u32.to_le_bytes());
    bytes[12..20].copy_from_slice(&301u64.to_le_bytes());
    bytes[20..].fill(65);
    let e = header(Source::Process, 1, 4).decode(&bytes).unwrap();
    let c = replay(vec![e], Loss::default());
    assert_eq!(c.rows[0].fields["process_creation_ticks"], "301");
    assert!(!format!("{:?}", c.rows[0].fields).contains("AAAA"));
    assert!(header(Source::Process, 1, 5).decode(&bytes).is_none());
    assert!(header(Source::Disk, 10, 0).decode(&bytes[..47]).is_none());
    assert!(header(Source::Network, 10, 0)
        .decode(&bytes[..26])
        .is_none());
    let n = header(Source::Network, 14, 0).decode(&bytes).unwrap();
    assert_eq!(n.pid, 7);
    assert!(n.anomaly(CLOCK, 10));
    let c = replay(vec![n], Loss::default());
    assert!(!c.rows[0].fields.contains_key("daddr"));
    assert!(c.summary.derived_bytes_per_second.is_empty());
}

#[test]
fn file_and_disk_semantics() {
    let mut read = event(
        0,
        Data::File {
            key: 42,
            bytes: 1024,
        },
    );
    read.id = 15;
    let mut disk = event(
        90,
        Data::Disk {
            disk: 3,
            bytes: 512,
            ticks: 50,
        },
    );
    disk.id = 10;
    let c = replay(
        vec![read, disk, event(200, Data::End { key: 42, status: 0 })],
        Loss::default(),
    );
    assert_eq!(c.summary.peak_observed_file_requests, Some(1));
    assert_eq!(c.summary.derived_latency_us["file.read"].p95, 20);
    assert_eq!(c.summary.derived_latency_us["disk.read"].p50, 5);
    assert_eq!(c.summary.derived_bytes_per_second["disk.read"], 512.0);
    assert!(!c.rows[0].fields.contains_key("key"));
    let c = replay(
        vec![read, read, event(200, Data::End { key: 42, status: 0 })],
        Loss::default(),
    );
    assert_eq!(c.summary.ambiguous_file_keys, 1);
    assert!(c.summary.derived_latency_us.is_empty());
}

#[test]
fn subscription_failures_and_recovery() {
    let token = Cancellation::default();
    let mut p = Diagnostics::new(Config::default(), stamp).unwrap();
    assert_eq!(p.handle(subscribe(), &token), Err(Fault::Unavailable));
    p.handle(Request::Initialize, &token).unwrap();
    let initial = p.generation;
    for (backend, fault, state) in [
        (
            (|_, _, _, _, _, _| Err(Fault::Denied)) as Record,
            Fault::Denied,
            Capability::Denied,
        ),
        (
            (|_, _, _, _, _, _| Err(Fault::Disconnected)) as Record,
            Fault::Disconnected,
            Capability::Gone,
        ),
        (
            (|_, _, _, _, _, _| Err(Fault::Unsupported)) as Record,
            Fault::Unsupported,
            Capability::Unsupported,
        ),
        (
            (|_, _, _, _, _, _| Err(Fault::Conflict)) as Record,
            Fault::Conflict,
            Capability::Failed,
        ),
    ] {
        p.backend = Some(backend);
        assert_eq!(p.handle(subscribe(), &token), Err(fault));
        assert_eq!(p.health.state, state);
        assert!(p.capture.is_none());
        p.handle(Request::Recover, &token).unwrap();
    }
    assert!(p.generation > initial);
    p.backend = Some(fake);
    p.handle(subscribe(), &token).unwrap();
    assert_eq!(p.handle(subscribe(), &token), Err(Fault::Conflict));
    let mut wrong = stamp();
    wrong.boot = "other".into();
    assert_eq!(
        p.handle(Request::Next { stamp: wrong }, &token),
        Err(Fault::Incompatible)
    );
    assert_eq!(
        p.handle(Request::Next { stamp: stamp() }, &token),
        Err(Fault::Invalid)
    );
    let mut late = stamp();
    late.mono_us += STALE + 5;
    let Reply::Batch(b) = p.handle(Request::Next { stamp: late }, &token).unwrap() else {
        panic!()
    };
    assert!(b.gap && b.samples[0].value.is_none());
    assert_eq!(b.samples[0].quality, Quality::Stale);
    token.cancel();
    assert_eq!(p.handle(subscribe(), &token), Err(Fault::Cancelled));
    assert_eq!(p.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
    assert!(p.origin.is_none() && p.capture.is_none());
}

#[test]
fn live_and_replayed_identities_do_not_alias() {
    let mut start = event(0, Data::Process { created: 700 });
    start.pid = 4;
    start.id = 1;
    start.tid = 0;
    let mut observed = event(
        50,
        Data::Net {
            size: 50,
            send: None,
        },
    );
    observed.id = 11;
    observed.pid = 4;
    observed.tid = 0;
    let mut stop = start;
    stop.id = 2;
    stop.qpc += 100;
    let mut reused = start;
    reused.data = Data::Process { created: 800 };
    reused.qpc += 200;
    let mut later = observed;
    later.qpc += 200;
    let trace = replay(vec![start, observed, stop, reused, later], Loss::default());
    assert_eq!(trace.rows[1].fields["process_creation_ticks"], "700");
    assert_eq!(trace.rows[4].fields["process_creation_ticks"], "800");
    assert_eq!(trace.summary.derived_bytes_per_second["tcp.receive"], 100.0);

    let mut known = Identities::default();
    let e = event(0, Data::Ready);
    known.resolve(&e, |_, _| Some((4, u64::MAX)));
    let mut ring = Ring::new(Config::default());
    ring.push(e, CLOCK);
    let t = build(ring, CLOCK, stamp(), 1000, 2000, known).unwrap();
    assert!(!t.rows[0].fields.contains_key("thread_creation_ticks"));
    assert!(!t.rows[0].fields.contains_key("pid"));
}
#[test]
fn interrupts_disk_and_paging_keep_private_keys_local() {
    let mut name = [0; 48];
    name[..8].copy_from_slice(b"test.sys");
    let mut image = event(
        0,
        Data::Module {
            base: 0x8000,
            len: 0x100,
            name,
        },
    );
    image.id = 3;
    let mut isr = event(
        500,
        Data::Interrupt {
            entry: 1100,
            routine: 0x8020,
        },
    );
    isr.id = 67;
    let mut unload = image;
    unload.id = 2;
    unload.qpc += 700;
    let mut dpc = isr;
    dpc.id = 68;
    dpc.qpc += 400;
    let mut init = event(0, Data::DiskStart { key: 0x9876 });
    init.id = 12;
    let mut done = event(
        600,
        Data::DiskDone {
            key: 0x9876,
            disk: 1,
            bytes: 8192,
            ticks: 400,
        },
    );
    done.id = 10;
    let page = event(
        300,
        Data::Hard {
            entry: 1050,
            bytes: 4096,
        },
    );
    let c = replay(
        vec![image, init, page, isr, done, unload, dpc],
        Loss::default(),
    );
    assert_eq!(c.summary.derived_latency_us["isr"].max, 40);
    assert_eq!(c.summary.derived_latency_us["paging.read"].p95, 25);
    assert_eq!(c.rows[3].fields["derived_driver"], "test.sys");
    assert!(!c.rows[6].fields.contains_key("derived_driver"));
    assert!(!c.rows[3].fields.contains_key("routine"));
    assert_eq!(c.rows[4].fields["derived_init_to_complete_us"], "60");
    assert_eq!(c.summary.peak_observed_disk_requests, Some(1));
    assert_eq!(c.summary.unmatched_disk_starts, 0);
}

#[test]
fn t0_hub_admission_and_t4_correlate_on_raw_qpc() {
    use astral_sentinel::{
        admission::{Activity, Conditions, Governor},
        hub::Hub,
    };
    let config = Config::default();
    let token = Cancellation::default();
    let mut governor = Governor::default();
    let mut conditions = Conditions::default();
    assert_eq!(
        governor.admit(0, config.budget().unwrap(), &conditions),
        Err(Fault::Denied)
    );
    conditions.approved = [Activity::Etw, Activity::HighFrequency].into();
    let lease = governor
        .admit(0, config.budget().unwrap(), &conditions)
        .unwrap();
    assert_eq!(
        governor.admit(0, config.budget().unwrap(), &conditions),
        Err(Fault::Conflict)
    );
    let mut p = Diagnostics::new(config, stamp).unwrap();
    p.handle(Request::Initialize, &token).unwrap();
    p.discovery = Discovery::default();
    p.backend = Some(fake);
    let Reply::Catalog(mut catalog) = p.handle(Request::Discover, &token).unwrap() else {
        panic!()
    };
    let mut hub = Hub::new(10, 1024 * 1024).unwrap();
    hub.register(catalog.clone()).unwrap();
    p.handle(subscribe(), &token).unwrap();
    let mut now = stamp();
    now.mono_us += 100;
    now.utc_us += 100;
    let Reply::Batch(mut b) = p.handle(Request::Next { stamp: now }, &token).unwrap() else {
        panic!()
    };
    let Some(Value::Event(ref mut f)) = b.samples[0].value else {
        panic!()
    };
    f.insert("pid".into(), "18".into());
    f.insert("process_creation_ticks".into(), "789".into());
    hub.ingest(b.clone()).unwrap();
    assert_eq!(b.samples[0].age_us, 95);
    let mut frame = b.clone();
    frame.provider = "graphics.presentmon".into();
    catalog.provider = frame.provider.clone();
    catalog.metrics[0].id = "CPUStartQPC".into();
    catalog.devices[0].anchor = Anchor::Task {
        boot: "test".into(),
        id: 18,
        creation_ticks: "789".into(),
    };
    frame.samples = vec![
        astral_sentinel::sdk::reading("CPUStartQPC", Value::Enumeration("1030".into())),
        astral_sentinel::sdk::reading("GPUBusy", Value::Gauge(2.5)),
    ];
    let link = correlate(&catalog, &frame, &b, 100).unwrap().unwrap();
    assert_eq!(
        (link.delta_us, link.same_process, link.gpu_busy_ms),
        (2, Some(true), Some(2.5))
    );
    assert!(correlate(&catalog, &frame, &b, 1).unwrap().is_none());
    if let Anchor::Task { creation_ticks, .. } = &mut catalog.devices[0].anchor {
        *creation_ticks = "790".into()
    }
    assert_eq!(
        correlate(&catalog, &frame, &b, 20)
            .unwrap()
            .unwrap()
            .same_process,
        Some(false)
    );
    frame.stamp.run = "unrelated".into();
    assert!(matches!(
        correlate(&catalog, &frame, &b, 20),
        Err(Fault::Incompatible)
    ));
    assert!(governor.release(lease));
}

#[test]
fn sanitized_windows_recording_replays_on_the_t0_port() {
    use astral_sentinel::{hub::Hub, sdk::Tape};
    let tape = Tape::decode(include_bytes!("../fixtures/memory-info.json")).unwrap();
    let mut hub = Hub::new(16, 1024 * 1024).unwrap();
    assert_eq!(tape.replay(&mut hub, &Cancellation::default()), Ok(4));
    let mut last = None;
    for (i, commit) in ["12825094", "12823579", "12784463", "12792852"]
        .iter()
        .enumerate()
    {
        let (catalog, batch) = hub.evidence(1 + i as u64).unwrap();
        assert_eq!(catalog.metrics[0].verification, Verification::Recorded);
        assert_eq!(batch.gap, i == 0);
        let s = &batch.samples[0];
        let Some(Value::Event(f)) = &s.value else {
            panic!()
        };
        assert_eq!(f["kind"], "memory.info");
        assert_eq!(&f["commit_pages"], commit);
        assert_eq!(f["guid"], format!("{:032x}", Source::Memory.guid()));
        let at = batch.stamp.mono_us - s.age_us;
        let qpc = f["qpc"].parse::<u64>().unwrap();
        if let Some((prev, ticks)) = last {
            assert!(at > prev);
            assert!((at - prev).abs_diff((qpc - ticks) / 10) <= 1);
        }
        last = Some((at, qpc));
    }
}

#[test]
fn seeded_decoder_boundaries_are_panic_free() {
    let mut seed = 317u32;
    let mut payload = [0u8; 192];
    for x in &mut payload {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *x = (seed >> 24) as u8;
    }
    for p in PROFILES {
        for &source in p.sources() {
            for &id in source.filter().1 {
                for version in 0..=5 {
                    for width in [4, 8] {
                        for len in [0, 1, 4, 7, 8, 9, 12, 15, 16, 24, 32, 40, 48, 52, 60, 192] {
                            let h = Header {
                                source,
                                id,
                                version,
                                opcode: 0,
                                qpc: 1234,
                                cpu: 0,
                                pid: 0,
                                tid: 0,
                                width,
                            };
                            let _ = h.decode(&payload[..len]);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn sentinel_runtime_drains_events_and_revokes_expired_capture() {
    use astral_sentinel::{
        admission::{Activity, Conditions},
        hub::Hub,
        runtime::Runtime,
        schedule::Scheduler,
    };
    // Only the transport is exercised here. No native record() call.
    struct Fixture(Diagnostics);
    impl Provider for Fixture {
        fn handle(&mut self, req: Request, cancel: &Cancellation) -> Response {
            let init = matches!(req, Request::Initialize | Request::Recover);
            let reply = self.0.handle(req, cancel)?;
            if init {
                self.0.discovery = Discovery::default();
                self.0.health.state = Capability::Available;
            }
            if let Reply::Catalog(mut catalog) = reply {
                catalog.metrics[0].verification = Verification::Synthetic;
                catalog.metrics[0].class = Class::Synthetic;
                return Ok(Reply::Catalog(catalog));
            }
            Ok(reply)
        }
    }
    let config = Config::default();
    let mut adapter = Diagnostics::new(config, stamp).unwrap();
    adapter.backend = Some(fake);
    let mut host = Runtime::new(
        Hub::new(16, 1 << 20).unwrap(),
        Scheduler::new(8).unwrap(),
        stamp(),
    )
    .unwrap();
    let token = Cancellation::default();
    let cond = Conditions {
        approved: [Activity::Etw, Activity::HighFrequency].into(),
        ..Conditions::default()
    };
    host.connect(
        NAME,
        Fixture(adapter),
        config.budget().unwrap(),
        &cond,
        &token,
    )
    .unwrap();
    host.manage(NAME, subscribe(), &token).unwrap();
    let mut now = stamp();
    now.mono_us += 200;
    now.utc_us += 200;
    host.advance(now.clone(), &cond).unwrap();
    host.manage(NAME, Request::Next { stamp: now.clone() }, &token)
        .unwrap();
    let page = host
        .hub()
        .correlate(&Window {
            run: now.run.clone(),
            from_us: 1_000_005,
            through_us: 1_000_005,
            provider: Some(NAME.into()),
            after: 0,
            limit: 1,
        })
        .unwrap();
    assert_eq!(page.batches.len(), 1);
    assert_eq!(page.batches[0].samples[0].age_us, 195);
    now.mono_us += config.budget().unwrap().duration_us;
    assert_eq!(host.advance(now, &cond).unwrap(), vec![NAME]);
    let health = host.hub().health(NAME).unwrap();
    assert_eq!(health.state, Capability::Unavailable);
    assert_eq!(health.last_fault, Some(Fault::Disconnected));
}

#[test]
fn one_attempt_needs_explicit_approval_and_cannot_be_rearmed() {
    use astral_sentinel::admission::{Activity, Conditions};
    let c = Config::default();
    let mut cond = Conditions::default();
    for i in 0..4 {
        assert!(matches!(
            Diagnostics::for_session(c, stamp, &cond),
            Err(Fault::Denied)
        ));
        match i {
            0 => cond.visible_stop = true,
            1 => cond.watchdog = true,
            2 => {
                cond.approved.insert(Activity::Etw);
            }
            _ => {
                cond.approved.insert(Activity::HighFrequency);
            }
        }
    }
    let request = Diagnostics::for_session(c, stamp, &cond);
    #[cfg(windows)]
    {
        let (worker, budget) = request.unwrap();
        assert!(worker.backend.is_some());
        assert_eq!(budget.exclusive, vec![EXCLUSIVE]);
        assert_eq!(budget.write_bytes, [0, 0]);
        assert_eq!(budget.activities, cond.approved);
    }
    #[cfg(not(windows))]
    assert!(matches!(request, Err(Fault::Unsupported)));

    let token = Cancellation::default();
    let mut p = Diagnostics::new(c, stamp).unwrap();
    p.handle(Request::Initialize, &token).unwrap();
    assert!(p.backend.is_none());
    assert!(matches!(
        p.handle(subscribe(), &token),
        Err(Fault::Denied | Fault::Unsupported)
    ));
    p.handle(Request::Recover, &token).unwrap();
    p.backend = Some(|_, _, _, codes, _, _| {
        codes.insert("StartTraceW".into(), 0);
        codes.insert("EnableTraceEx2.Process".into(), 5);
        codes.insert("ControlTraceW.stop".into(), 0);
        Err(Fault::Denied)
    });
    assert_eq!(p.handle(subscribe(), &token), Err(Fault::Denied));
    let Reply::Health(h) = p.handle(Request::Health, &token).unwrap() else {
        panic!()
    };
    assert_eq!(h.state, Capability::Denied);
    assert_eq!(h.diagnostics["EnableTraceEx2.Process"], 5);
    assert_eq!(h.diagnostics["ControlTraceW.stop"], 0);
    p.handle(Request::Recover, &token).unwrap();
    assert!(p.health().diagnostics.is_empty());
    assert!(p.backend.is_none());
    p.backend = Some(fake);
    p.handle(subscribe(), &token).unwrap();
    p.handle(Request::Unsubscribe, &token).unwrap();
    p.handle(Request::Initialize, &token).unwrap();
    assert!(p.backend.is_none());
    assert!(p.handle(subscribe(), &token).is_err());
}

#[test]
fn abandoned_authorization_is_never_reused() {
    for request in [
        Request::Shutdown,
        Request::Unsubscribe,
        Request::Initialize,
        Request::Recover,
    ] {
        let mut p = Diagnostics::new(Config::default(), stamp).unwrap();
        let token = Cancellation::default();
        p.backend = Some(fake);
        p.handle(Request::Initialize, &token).unwrap();
        assert!(p.backend.is_some());
        p.handle(request, &token).unwrap();
        assert!(p.backend.is_none());
    }
    let mut p = Diagnostics::new(Config::default(), stamp).unwrap();
    p.backend = Some(fake);
    let token = Cancellation::default();
    token.cancel();
    assert_eq!(p.handle(Request::Initialize, &token), Err(Fault::Cancelled));
    assert!(p.backend.is_none());
}
