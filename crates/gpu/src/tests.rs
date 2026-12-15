use super::*;
use std::cell::Cell;

thread_local! {
    static SCENARIO:Cell<u32>=const { Cell::new(0) };
}
fn row<'a>(key: &'a str, original: &'a str, unit: &'a str) -> Reading<'a> {
    Reading {
        key,
        label: "Synthetic test device",
        original,
        unit,
        note: "Fixture",
        quality: Quality::Good,
        number: 0.,
        text: "",
        pid: 0,
        birth: 0,
        interval: 0,
    }
}
fn fixture(source: Source, boot: &str, _: &Cancellation) -> Result<Frame, Fault> {
    let mut frame = Frame::default();
    let scenario = SCENARIO.get();
    let mut r = row("luid.10", "ctlPowerGetEnergyCounter[0].energy", "uJ");
    r.text = "18446744073709551615";
    match scenario {
        1 => r.quality = Quality::Denied,
        2 => return Ok(frame),
        3 => return Err(Fault::Unavailable),
        4 => r.text = "1",
        5 => r.quality = Quality::Unsupported,
        6 => r.quality = Quality::Failed,
        7 => return Err(Fault::Disconnected),
        _ => {}
    }
    frame.insert(source, boot, r)?;
    Ok(frame)
}
fn init() -> (Graphics, Catalog) {
    SCENARIO.set(0);
    let mut g = Graphics::new(Source::Igcl, "epoch".into());
    g.reader = fixture;
    assert_eq!(call(&mut g, Request::Initialize), Ok(Reply::Ready));
    let Ok(Reply::Catalog(c)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    (g, c)
}
fn call(g: &mut Graphics, r: Request) -> Response {
    g.handle(r, &Cancellation::default())
}
fn request(c: &Catalog, t: u64) -> Request {
    Request::Sample {
        ids: c.metrics.iter().map(|m| m.id.clone()).collect(),
        stamp: Stamp {
            boot: "epoch".into(),
            run: "test".into(),
            mono_us: t,
            utc_us: 1000 + t,
        },
    }
}
fn sample(g: &mut Graphics, c: &Catalog, t: u64) -> Batch {
    let Ok(Reply::Batch(b)) = call(g, request(c, t)) else {
        panic!()
    };
    b
}

#[test]
fn intel_capability_and_recorded_envelope_roundtrip() {
    let (mut g, c) = init();
    assert_eq!(c.provider, "graphics.igcl");
    assert_eq!(
        c.metrics[0].kind,
        Kind::Cumulative {
            bits: 64,
            wraps: false
        }
    );
    let b = sample(&mut g, &c, 1);
    assert_eq!(b.samples[0].value, Some(Value::Count(u64::MAX.to_string())));
    let data = serde_json::to_vec(&Envelope::new(&b)).unwrap();
    let replay: Envelope<Batch> = serde_json::from_slice(&data).unwrap();
    assert_eq!(replay.open(), Ok(b));
    SCENARIO.set(4);
    let s = &sample(&mut g, &c, 2).samples[0];
    assert_eq!((s.quality, &s.value), (Quality::Reset, &None));
    SCENARIO.set(5);
    let Ok(Reply::Catalog(next)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    assert!(next.generation > c.generation);
    assert_eq!(next.metrics[0].state, Capability::Unsupported);
}

#[test]
fn loss_denial_unsupported_and_recovery() {
    let (mut g, c) = init();
    for (i, q) in [
        (1, Quality::Denied),
        (2, Quality::Gone),
        (5, Quality::Unsupported),
        (6, Quality::Failed),
    ] {
        SCENARIO.set(i);
        let s = &sample(&mut g, &c, i.into()).samples[0];
        assert_eq!((s.quality, &s.value), (q, &None));
        assert!(g.refresh);
    }
    SCENARIO.set(3);
    assert_eq!(call(&mut g, request(&c, 7)), Err(Fault::Unavailable));
    let Ok(Reply::Health(h)) = call(&mut g, Request::Health) else {
        panic!()
    };
    assert_eq!(h.last_fault, Some(Fault::Unavailable));
    assert_eq!(call(&mut g, Request::Recover), Ok(Reply::Ready));
    SCENARIO.set(0);
    let Ok(Reply::Catalog(next)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    assert!(next.generation > c.generation);
    let b = sample(&mut g, &next, 8);
    assert!(b.gap);
    assert_eq!(b.samples[0].quality, Quality::Good);
}

#[test]
fn cadence_gaps_boot_and_monotonic_validation() {
    let (mut g, c) = init();
    assert!(sample(&mut g, &c, 1).gap);
    assert!(!sample(&mut g, &c, 2).gap);
    assert!(sample(&mut g, &c, 20_000_000).gap);
    assert_eq!(call(&mut g, request(&c, 5)), Err(Fault::Invalid));
    let Request::Sample { mut ids, mut stamp } = request(&c, 20_000_001) else {
        panic!()
    };
    stamp.boot = "another".into();
    assert_eq!(
        call(
            &mut g,
            Request::Sample {
                ids: ids.clone(),
                stamp: stamp.clone()
            }
        ),
        Err(Fault::Incompatible)
    );
    stamp.boot = "epoch".into();
    ids.push(ids[0].clone());
    assert_eq!(
        call(&mut g, Request::Sample { ids, stamp }),
        Err(Fault::Invalid)
    );
    assert_eq!(
        call(&mut g, request(&c, MAX_SAFE_INTEGER)),
        Err(Fault::Invalid)
    );
}
#[test]
fn driver_loss_forgets_prior_counters_and_requires_discovery() {
    let (mut g, c) = init();
    sample(&mut g, &c, 1);
    SCENARIO.set(7);
    assert_eq!(call(&mut g, request(&c, 2)), Err(Fault::Disconnected));
    assert!(g.counters.is_empty() && g.catalog.is_none());
    assert_eq!(call(&mut g, request(&c, 3)), Err(Fault::Unavailable));
    SCENARIO.set(4);
    let Ok(Reply::Catalog(next)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    assert!(next.generation > c.generation);
    let b = sample(&mut g, &next, 4);
    assert!(b.gap);
    assert_eq!(b.samples[0].quality, Quality::Good);
    assert_eq!(g.costs["sample.attempts"], 3);
    assert_eq!(g.costs["sample.faults"], 1);
}

#[test]
fn shutdown_even_after_cancellation() {
    let (mut g, c) = init();
    let cancel = Cancellation::default();
    cancel.cancel();
    assert_eq!(g.handle(request(&c, 1), &cancel), Err(Fault::Cancelled));
    assert_eq!(g.handle(Request::Shutdown, &cancel), Ok(Reply::Stopped));
    assert!(g.catalog.is_none() && g.counters.is_empty());
    assert_eq!(call(&mut g, Request::Discover), Err(Fault::Unavailable));
}

#[test]
fn multiple_adapters_and_reused_pids_are_independent() {
    let mut f = Frame::default();
    for key in ["npu.luid.6", "luid.1", "luid.2", "compute.luid.99"] {
        for birth in [99, 100] {
            let mut r = row(
                key,
                "DXCore.node[0].shared.AdapterMemoryUsageByProcessBytes.resident",
                "B",
            );
            r.pid = 81;
            r.birth = birth;
            f.insert(Source::Clients, "boot", r).unwrap();
        }
    }
    assert_eq!(f.devices.len(), 6);
    assert_eq!(f.rows.len(), 8);
    assert_eq!(f.devices["npu.luid.6"].kind, DeviceKind::Npu);
    let mut r = row("luid.2", "memory", "B");
    r.pid = 81;
    assert_eq!(f.insert(Source::Clients, "boot", r), Err(Fault::Invalid));
}

#[test]
fn invalid_driver_values_are_not_measurements() {
    assert!(!valid_runtime("1844674406742963560", 100_000_000));
    assert!(valid_runtime("2934", 1000));
    let mut f = Frame::default();
    for (unit, x) in [("%", 101.), ("B", -1.), ("MHz", f64::NAN), ("bool", 2.)] {
        let mut r = row("luid.3", unit, unit);
        r.number = x;
        f.insert(Source::Igcl, "boot", r).unwrap();
    }
    assert!(f
        .rows
        .values()
        .all(|(_, s)| s.value.is_none() && s.quality == Quality::Invalid));
}

#[test]
fn frame_limit_is_enforced() {
    let mut f = Frame::default();
    for i in 0..MAX_SERIES {
        f.insert(Source::Compute, "boot", row("luid.5", &i.to_string(), "Hz"))
            .unwrap();
    }
    assert_eq!(
        f.insert(Source::Compute, "boot", row("luid.5", "overflow", "Hz")),
        Err(Fault::Exhausted)
    );
    assert_eq!(f.rows.len(), MAX_SERIES);
}

#[test]
fn activity_requires_two_distinct_adapters_in_one_unbroken_window() {
    let (mut g, mut c) = init();
    let mut frame = Frame::default();
    for key in ["luid.1", "luid.2"] {
        let mut r = row(
            key,
            "DXCore.node[0].engine[0].AdapterEngineRunningTimeByProcessMicroseconds",
            "us",
        );
        r.pid = 17;
        r.birth = 100;
        r.text = "100";
        frame.insert(Source::Clients, "epoch", r).unwrap();
    }
    let mut a = sample(&mut g, &c, 1);
    a.provider = "graphics.clients".into();
    c.provider = a.provider.clone();
    c.devices = frame.devices.into_values().collect();
    (c.metrics, a.samples) = frame.rows.into_values().unzip();
    let mut b = a.clone();
    b.sequence += 1;
    b.gap = false;
    b.stamp.mono_us += 1000;
    b.samples[0].value = Some(Value::Count("101".into()));
    assert!(multi_adapter_activity(&c, &a, &b).unwrap().is_empty());
    b.samples[1].value = Some(Value::Count("105".into()));
    assert_eq!(
        multi_adapter_activity(&c, &a, &b).unwrap()["task.17.100"].len(),
        2
    );
    b.gap = true;
    assert_eq!(multi_adapter_activity(&c, &a, &b), Err(Fault::Invalid));
}
#[test]
fn replay_sanitized_radeon_with_shared_sdk_and_expire() {
    use astral_sentinel::{hub::Hub, sdk::Tape};
    let tape = Tape::decode(include_bytes!("radeon.json")).unwrap();
    let mut hub = Hub::new(4, MAX_FRAME).unwrap();
    assert_eq!(tape.replay(&mut hub, &Cancellation::default()), Ok(2));
    let (c, b) = hub.evidence(2).unwrap();
    assert!(c
        .metrics
        .iter()
        .all(|m| m.verification == Verification::Recorded));
    assert_eq!(b.samples[0].value, Some(Value::Gauge(600.)));
    assert_eq!(b.samples[1].value, Some(Value::Gauge(0.)));
    assert_eq!(b.samples[2].quality, Quality::Unsupported);
    assert_eq!(b.samples[2].value, None);
    assert_eq!(
        b.stamp.elapsed(&hub.evidence(1).unwrap().1.stamp),
        Ok(1_070_385)
    );
    let mut now = b.stamp.clone();
    now.mono_us += 15_000_000;
    now.utc_us += 15_000_000;
    let expired = hub.live(&c.provider, &now).unwrap();
    assert!(expired.samples.iter().all(|s| s.value.is_none()));
    assert_eq!(
        expired
            .samples
            .iter()
            .filter(|s| s.quality == Quality::Stale)
            .count(),
        2
    );
}

#[test]
fn runtime_blocks_vendor_overlap_before_read_and_accepts_passive_concurrently() {
    use astral_sentinel::{admission::Conditions, hub::Hub, runtime::Runtime, schedule::Scheduler};
    let stamp = Stamp {
        mono_us: 1,
        utc_us: 100,
        boot: "epoch".into(),
        run: "test".into(),
    };
    let mut host = Runtime::new(
        Hub::new(4, MAX_FRAME).unwrap(),
        Scheduler::new(4).unwrap(),
        stamp.clone(),
    )
    .unwrap();
    let cancel = Cancellation::default();
    let mut conditions = Conditions::default();
    let source = |s| {
        let mut g = Graphics::new(s, "epoch".into());
        g.reader = fixture;
        g
    };
    let budget = |s: Source| s.budget(1_000_000, 20_000_000, 100).unwrap();
    assert_eq!(
        host.connect(
            "graphics.igcl",
            source(Source::Igcl),
            budget(Source::Igcl),
            &conditions,
            &cancel
        ),
        Err(Fault::Denied)
    );
    conditions.approved.insert(Activity::LowLevel);
    conditions.external_sensor_clear = true;
    host.connect(
        "graphics.igcl",
        source(Source::Igcl),
        budget(Source::Igcl),
        &conditions,
        &cancel,
    )
    .unwrap();
    assert_eq!(
        host.connect(
            "graphics.adl",
            source(Source::Adl),
            budget(Source::Adl),
            &conditions,
            &cancel
        ),
        Err(Fault::Conflict)
    );
    host.connect(
        "graphics.pnp",
        source(Source::Power),
        budget(Source::Power),
        &conditions,
        &cancel,
    )
    .unwrap();
    for p in ["graphics.igcl", "graphics.pnp"] {
        let c = host.hub().discover(p).unwrap();
        let ids = vec![c.metrics[0].id.clone()];
        let r = Request::Sample {
            ids,
            stamp: stamp.clone(),
        };
        assert!(matches!(host.manage(p, r, &cancel), Ok(Reply::Batch(_))));
    }
    assert_eq!(host.hub().retained().0, 2);
    assert!(host.shutdown().is_empty());
}
#[test]
fn hybrid_activity_is_scoped_to_engines_and_fresh_display_observations() {
    use activity::{adapters, utilization, Role};
    use astral_sentinel::hub::Hub;
    let make = |source: Source| {
        let (mut g, mut c) = init();
        let mut b = sample(&mut g, &c, 1);
        let mut f = Frame::default();
        for (key, integrated) in [("luid.1", 1.), ("luid.2", 0.)] {
            if source == Source::Power {
                let mut r = row(
                    if integrated > 0. {
                        "pci.4098.0.2.0.0"
                    } else {
                        "pci.4318.0.1.0.0"
                    },
                    "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState",
                    "enum",
                );
                r.text = "D0";
                f.insert(source, "epoch", r).unwrap();
                continue;
            }
            let mut add = |id: &str, unit: &str, x: f64| {
                let mut r = row(key, id, unit);
                r.number = x;
                if unit == "us" {
                    if id.contains("engine[0]") {
                        r.note = "Cumulative engine running time 3D";
                    }
                    r.text = "0"
                }
                f.insert(source, "epoch", r).unwrap();
            };
            if source == Source::Engines {
                add("DXCore.HardwareIDParts.vendorID", "id", 4318.);
                add("DXCore.HardwareIDParts.deviceID", "id", 42.);
                add("DXCore.IsIntegrated", "bool", integrated);
                add("DXCore.PhysicalAdapterCount", "nodes", 1.);
                add("DXCore.node[0].AdapterEngineCount", "engines", 2.);
                for n in 0..2 {
                    add(
                        &format!("DXCore.node[0].engine[{n}].AdapterEngineRunningTimeMicroseconds"),
                        "us",
                        0.,
                    );
                }
            } else {
                add(
                    "DXGI_ADAPTER_DESC1.VendorId",
                    "id",
                    if integrated > 0. { 4098. } else { 4318. },
                );
                add("DXGI_ADAPTER_DESC1.DeviceId", "id", 42.);
                add("QueryDisplayConfig.activeTargets", "targets", integrated);
                add("KMTQAITYPE_ADAPTERTYPE.RenderSupported", "bool", 1.);
                add("DXGI_ADAPTER_DESC1.DedicatedVideoMemory", "B", 800.);
                add("DXGI_ADAPTER_DESC1.SharedSystemMemory", "B", 1600.);
                let mut r = row(key, "KMTQAITYPE_ADAPTERADDRESS", "enum");
                r.text = if integrated > 0. { "2.0.0" } else { "1.0.0" };
                f.insert(source, "epoch", r).unwrap();
            }
        }
        c.provider = format!("graphics.{}", source.name());
        b.provider = c.provider.clone();
        c.devices = f.devices.into_values().collect();
        (c.metrics, b.samples) = f.rows.into_values().unzip();
        (c, b)
    };
    let (dx, paths) = make(Source::Graphics);
    let (c, a) = make(Source::Engines);
    let mut b = a.clone();
    b.stamp.mono_us += 1_000_000;
    b.stamp.utc_us += 1_000_000;
    b.sequence += 1;
    b.gap = false;
    for s in &mut b.samples {
        if s.id.starts_with("luid.2/") && s.id.ends_with("Microseconds") {
            s.value = Some(Value::Count("750000".into()));
        }
    }
    let (derived, duty) = utilization(&c, &a, &b).unwrap();
    let mut hub = Hub::new(8, MAX_FRAME).unwrap();
    for (catalog, reading) in [
        make(Source::Power),
        (dx, paths),
        (c.clone(), a.clone()),
        (c.clone(), b.clone()),
        (derived.clone(), duty),
    ] {
        hub.register(catalog).unwrap();
        hub.ingest(reading).unwrap();
    }
    let views = adapters(&hub, &b.stamp, Source::Engines).unwrap();
    assert_eq!(views["luid.1"].active_targets, Some(1));
    assert_eq!(views["luid.1"].role, Role::Integrated);
    let gpu = &views["luid.2"];
    assert_eq!(gpu.role, Role::Discrete);
    assert_eq!(gpu.busiest_3d_pct, Some(75.));
    assert_eq!(gpu.last_pci_power, Some(host::Power::D0));
    assert_eq!(views["luid.1"].last_pci_power, None);
    assert_eq!(gpu.active_targets, Some(0));
    assert_eq!(gpu.render_supported, Some(true));
    assert_eq!(gpu.busiest_engine_pct, Some(75.));
    assert!(gpu.complete_engine_coverage);
    assert_eq!(
        (gpu.dedicated_capacity, gpu.shared_limit),
        (Some(800), Some(1600))
    );
    let mut now = b.stamp.clone();
    now.mono_us += 90_000_000;
    now.utc_us += 90_000_000;
    let stale = adapters(&hub, &now, Source::Engines).unwrap();
    assert_eq!(stale["luid.2"].busiest_engine_pct, None);
    assert_eq!(stale["luid.1"].active_targets, None);
    b.samples.retain(|s| {
        s.id.ends_with("engine[0].AdapterEngineRunningTimeMicroseconds")
    });
    b.samples[0].value = Some(Value::Count("1000001".into()));
    let (same, partial) = utilization(&c, &a, &b).unwrap();
    assert_eq!(derived, same);
    assert_eq!(
        partial
            .samples
            .iter()
            .filter(|s| s.quality == Quality::Missing)
            .count(),
        2
    );
    assert_eq!(partial.samples[0].quality, Quality::Invalid);
    b.gap = true;
    assert_eq!(utilization(&c, &a, &b), Err(Fault::Invalid));
}

#[test]
fn electrical_domains_ignore_limits_and_keep_estimates_separate() {
    use activity::{electrical, Electrical};
    let (_, c) = init();
    let mut d = c.metrics[0].clone();
    d.source = "nvml".into();
    d.unit = "mW".into();
    d.original_id = "nvmlDeviceGetPowerManagementLimit".into();
    assert_eq!(electrical(&d), None);
    d.original_id = "nvmlDeviceGetPowerUsage".into();
    assert_eq!(electrical(&d), Some(Electrical::Reported));
    for (class, kind) in [
        (Class::Physical, Electrical::Measured),
        (Class::Modeled, Electrical::Estimated),
        (Class::FirmwareEstimate, Electrical::Estimated),
        (Class::Derived, Electrical::Derived),
    ] {
        d.class = class;
        assert_eq!(electrical(&d), Some(kind));
    }
}

#[test]
fn duplicate_target_numbers_on_different_adapters_do_not_collide() {
    use astral_sentinel::hub::Hub;
    let mut frame = Frame::default();
    for key in ["luid.3", "luid.4"] {
        let mut r = row(key, "QueryDisplayConfig.target[7].outputTechnology", "enum");
        r.text = "11";
        frame.insert(Source::Graphics, "epoch", r).unwrap();
    }
    let (_, mut c) = init();
    c.provider = "graphics.dxgi".into();
    c.devices = frame.devices.into_values().collect();
    c.metrics = frame.rows.into_values().map(|(d, _)| d).collect();
    let mut hub = Hub::new(4, MAX_FRAME).unwrap();
    hub.register(c.clone()).unwrap();
    let edges = hub
        .topology(display_links(&c).unwrap())
        .unwrap()
        .open()
        .unwrap();
    assert_eq!(edges.len(), 2);
    assert_ne!(edges[0].to, edges[1].to);
    c.generation += 1;
    assert_eq!(
        hub.topology(display_links(&c).unwrap()),
        Err(Fault::Incompatible)
    );
}

#[test]
fn recycled_client_pid_requires_new_catalog_and_baseline() {
    fn clients(source: Source, boot: &str, _: &Cancellation) -> Result<Frame, Fault> {
        let mut frame = Frame::default();
        let mut r = row(
            "luid.1",
            "DXCore.node[0].engine[0].AdapterEngineRunningTimeByProcessMicroseconds",
            "us",
        );
        r.pid = 81;
        r.birth = u64::from(SCENARIO.get());
        r.text = if r.birth == 100 { "500" } else { "10" };
        frame.insert(source, boot, r)?;
        Ok(frame)
    }
    SCENARIO.set(100);
    let mut g = Graphics::new(Source::Clients, "epoch".into());
    g.reader = clients;
    assert_eq!(call(&mut g, Request::Initialize), Ok(Reply::Ready));
    let Ok(Reply::Catalog(old)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    let first = sample(&mut g, &old, 1);
    assert_eq!(first.samples[0].quality, Quality::Good);
    SCENARIO.set(101);
    let lost = sample(&mut g, &old, 1_000_001);
    assert_eq!(lost.samples[0].quality, Quality::Gone);
    assert!(lost.samples[0].value.is_none());
    assert!(g.refresh && g.counters.is_empty());
    let Ok(Reply::Catalog(new)) = call(&mut g, Request::Discover) else {
        panic!()
    };
    assert!(new.generation > old.generation);
    assert_eq!(new.metrics[0].device, "task.81.101");
    let next = sample(&mut g, &new, 2_000_001);
    assert!(next.gap);
    assert_eq!(next.samples[0].value, Some(Value::Count("10".into())));
    assert!(activity::utilization(&new, &first, &next).is_err());
}
