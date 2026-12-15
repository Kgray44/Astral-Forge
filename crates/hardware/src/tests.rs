use super::*;
use serde_json::json;

fn set(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes())
}
fn field(b: &mut [u8], i: usize, s: &str) {
    b[i..i + s.len()].copy_from_slice(s.as_bytes())
}
pub(super) fn fixture(extended: bool) -> Vec<u8> {
    let (ss, rs) = if extended { (392, 460) } else { (264, 316) };
    let p = 44 + ss;
    let mut b = vec![0; p + rs * 2];
    field(&mut b, 0, "HWiS");
    for (i, n) in [
        (4, 2),
        (8, extended as u32),
        (12, 100),
        (20, 44),
        (24, ss as u32),
        (28, 1),
        (32, p as u32),
        (36, rs as u32),
        (40, 2),
        (44, 0xabcd),
        (48, 3),
        (p, 1),
        (p + 8, 88),
        (p + rs, 62),
        (p + rs + 8, 90),
    ] {
        set(&mut b, i, n)
    }
    field(&mut b, 52, "CPU [#0]: AMD Ryzen test: Enhanced");
    field(&mut b, p + 12, "CPU (Tctl/Tdie)");
    field(&mut b, p + 140, "CPU Die"); // untrusted user alias
    field(&mut b, p + 268, "C");
    if extended {
        field(&mut b, p + 444, "°C")
    }
    field(&mut b, p + rs + 12, "Vendor reading");
    for (j, v) in [47.0_f64, 41., 72., 52.].iter().enumerate() {
        let off = p + 284 + 8 * j;
        b[off..off + 8].copy_from_slice(&v.to_le_bytes())
    }
    b[p + rs + 284..p + rs + 292].copy_from_slice(&f64::NAN.to_le_bytes());
    b
}
fn source(_: Source, boot: &str, _: &Cancellation) -> Result<Snapshot, Fault> {
    hwinfo::decode(&fixture(true), boot)
}
fn stamp(t: u64) -> Stamp {
    Stamp {
        boot: "b".into(),
        run: "r".into(),
        utc_us: t * 1_000_000,
        mono_us: t * 1_000_000,
    }
}
fn setup() -> Hardware {
    let mut h = Hardware::new(Source::Hwinfo, "b").unwrap();
    h.read = source;
    let c = Cancellation::default();
    assert_eq!(h.handle(Request::Initialize, &c), Ok(Reply::Ready));
    assert!(matches!(
        h.handle(Request::Discover, &c),
        Ok(Reply::Catalog(_))
    ));
    h
}
fn request(t: u64) -> Request {
    Request::Sample {
        ids: vec!["0000abcd.3:00000058.current".into()],
        stamp: stamp(t),
    }
}
pub(super) fn batch(h: &mut Hardware, t: u64) -> Batch {
    let reply = h.handle(request(t), &Cancellation::default()).unwrap();
    let data = serde_json::to_vec(&Envelope::new(&reply)).unwrap();
    let Reply::Batch(b) = serde_json::from_slice::<Envelope<Reply>>(&data)
        .unwrap()
        .open()
        .unwrap()
    else {
        panic!()
    };
    b
}
#[test]
fn originals_units_unknown_and_statistics() {
    let s = source(Source::Hwinfo, "b", &Cancellation::default()).unwrap();
    assert_eq!(s.catalog.devices[0].local_id, "0000abcd.3");
    let m = &s.catalog.metrics[0];
    assert_eq!((&*m.name, &*m.original_unit), ("CPU (Tctl/Tdie)", "°C"));
    assert_eq!(m.taxonomy, "cpu.temperature.tctl_tdie.report");
    assert_eq!(m.class, Class::Unspecified);
    assert_eq!(s.data.len(), 8);
    for (j, v) in [47., 41., 72., 52.].iter().enumerate() {
        assert_eq!(s.data[&s.catalog.metrics[j].id], Ok(Value::Gauge(*v)))
    }
    assert_eq!(s.catalog.metrics[4].taxonomy, "vendor.unknown");
    assert_eq!(s.data[&s.catalog.metrics[4].id], Err(Quality::Invalid));
    assert_eq!(
        hwinfo::decode(&fixture(false), "b")
            .unwrap()
            .catalog
            .metrics[0]
            .unit,
        "C"
    );
}
#[test]
fn invalid_headers_short_frames_unknown_revision_and_size_caps() {
    let bytes = fixture(true);
    for i in 0..bytes.len() {
        assert!(hwinfo::decode(&bytes[..i], "b").is_err())
    }
    for (pos, n) in [
        (0, 0),
        (4, 3),
        (8, 2),
        (12, 0),
        (20, 43),
        (24, 1),
        (28, u32::MAX),
        (32, 44),
        (36, 2048),
        (40, 2049),
        (440, 2),
        (436 + 460 + 8, 88),
    ] {
        let mut b = bytes.clone();
        set(&mut b, pos, n);
        assert!(hwinfo::decode(&b, "b").is_err(), "{pos}");
    }
    let mut b = bytes;
    field(&mut b, 0, "DEAD");
    assert!(matches!(hwinfo::decode(&b, "b"), Err(Fault::Disconnected)));
}
#[test]
fn frozen_future_and_regressed_stamps() {
    let mut h = setup();
    assert_eq!(batch(&mut h, 98).samples[0].quality, Quality::Invalid);
    let first = batch(&mut h, 101);
    assert!(first.gap);
    assert_eq!(first.samples[0].age_us, 1_000_000);
    assert_eq!(
        h.handle(request(100), &Cancellation::default()),
        Err(Fault::Invalid)
    );
    let stale = batch(&mut h, 111);
    assert_eq!(stale.samples[0].quality, Quality::Stale);
    assert!(stale.gap && stale.samples[0].value.is_none());
    h.read = |_, boot, _| {
        let mut b = fixture(true);
        set(&mut b, 12, 112);
        hwinfo::decode(&b, boot)
    };
    h.attempted = None;
    let next = batch(&mut h, 113);
    assert!(next.gap && next.samples[0].value.is_some());
    assert_eq!(next.generation, first.generation);
}
fn poll_at<const T: u32>(_: Source, boot: &str, _: &Cancellation) -> Result<Snapshot, Fault> {
    let mut frame = fixture(true);
    set(&mut frame, 12, T);
    hwinfo::decode(&frame, boot)
}

#[test]
fn frozen_poll_stays_stale_across_clock_rollback_and_recovery() {
    let mut h = setup();
    let c = Cancellation::default();
    assert_eq!(batch(&mut h, 101).samples[0].quality, Quality::Good);
    assert_eq!(batch(&mut h, 110).samples[0].quality, Quality::Stale);
    for mono in [111, 112] {
        if mono == 112 {
            h.attempted = None;
            assert_eq!(h.handle(Request::Recover, &c), Ok(Reply::Ready));
            assert!(matches!(
                h.handle(Request::Discover, &c),
                Ok(Reply::Catalog(_))
            ));
        }
        let mut r = request(mono);
        if let Request::Sample { stamp, .. } = &mut r {
            stamp.utc_us -= 9_000_000;
        }
        let Ok(Reply::Batch(b)) = h.handle(r, &c) else {
            panic!()
        };
        assert!(b.gap);
        assert_eq!(b.samples[0].quality, Quality::Stale);
        assert_eq!(b.samples[0].value, None);
    }
    h.read = poll_at::<113>;
    h.attempted = None;
    let resumed = batch(&mut h, 114);
    assert!(resumed.gap);
    assert_eq!(resumed.samples[0].quality, Quality::Good);
}

#[test]
fn closed_mapping_cannot_republish_a_previous_poll_as_fresh() {
    let mut h = setup();
    let c = Cancellation::default();
    let initial = batch(&mut h, 101);
    h.read = |_, _, _| Err(Fault::Unavailable);
    h.attempted = None;
    let lost = batch(&mut h, 102);
    assert_eq!(lost.samples[0].quality, Quality::Gone);
    assert!(lost.gap && lost.samples[0].value.is_none());
    h.read = source;
    h.attempted = None;
    assert_eq!(h.handle(request(103), &c), Err(Fault::Incompatible));
    let Ok(Reply::Catalog(cat)) = h.handle(Request::Discover, &c) else {
        panic!()
    };
    assert!(cat.generation > initial.generation);
    let old = batch(&mut h, 104);
    assert!(old.gap && old.samples[0].value.is_none());
    assert_eq!(old.samples[0].quality, Quality::Stale);
    h.read = poll_at::<105>;
    h.attempted = None;
    let fresh = batch(&mut h, 106);
    assert!(fresh.gap && fresh.samples[0].value.is_some());
    assert_eq!(fresh.generation, cat.generation);
}

#[test]
fn runtime_recovers_through_discovery_only_after_a_new_sm2_poll() {
    use astral_sentinel::{admission::Conditions, hub::Hub, runtime::Runtime, schedule::Scheduler};
    // Emulate publisher events at the reader boundary. Never touch global
    // objects or adjust the system clock, even on a Windows runner.
    struct Reader(Hardware, std::vec::IntoIter<Read>);
    impl Provider for Reader {
        fn handle(&mut self, r: Request, c: &Cancellation) -> Response {
            // Runtime uses explicit timestamps. Avoid sleeping for the real
            // adapter's second rate limiter in this deterministic fixture.
            self.0.attempted = None;
            if matches!(r, Request::Discover | Request::Sample { .. }) {
                self.0.read = self.1.next().unwrap();
            }
            self.0.handle(r, c)
        }
    }
    let gone: Read = |_, _, _| Err(Fault::Unavailable);
    let reads: Vec<Read> = vec![source, source, gone, gone, source, source, poll_at::<105>];
    let h = Hardware::new(Source::Hwinfo, "b").unwrap();
    let c = Cancellation::default();
    let cond = Conditions::default();
    let p = Source::Hwinfo.id();
    let mut rt = Runtime::new(
        Hub::new(8, 1 << 20).unwrap(),
        Scheduler::new(1).unwrap(),
        stamp(100),
    )
    .unwrap();
    rt.connect(
        p,
        Reader(h, reads.into_iter()),
        Source::Hwinfo.budget(),
        &cond,
        &c,
    )
    .unwrap();
    let sample = |rt: &mut Runtime, t, quality| {
        rt.advance(stamp(t), &cond).unwrap();
        let Ok(Reply::Batch(b)) = rt.manage(p, request(t), &c) else {
            panic!()
        };
        let s = &b.samples[0];
        assert_eq!(s.quality, quality);
        assert_eq!(s.value.is_some(), quality == Quality::Good);
        assert!(b.gap);
        b.generation
    };
    let initial = sample(&mut rt, 101, Quality::Good);
    sample(&mut rt, 102, Quality::Gone);
    assert_eq!(rt.manage(p, Request::Discover, &c), Err(Fault::Unavailable));
    let Ok(Reply::Catalog(cat)) = rt.manage(p, Request::Discover, &c) else {
        panic!()
    };
    assert!(cat.generation > initial);
    assert_eq!(sample(&mut rt, 104, Quality::Stale), cat.generation);
    assert_eq!(sample(&mut rt, 106, Quality::Good), cat.generation);
    assert!(rt.shutdown().is_empty());
}

#[test]
fn failed_poll_is_null_reconnect_requires_matching_generation() {
    for (fault, q) in [
        (Fault::Denied, Quality::Denied),
        (Fault::Unavailable, Quality::Gone),
        (Fault::Disconnected, Quality::Gone),
        (Fault::Unsupported, Quality::Unsupported),
        (Fault::Failed, Quality::Failed),
        (Fault::Incompatible, Quality::Failed),
    ] {
        let mut h = setup();
        h.attempted = None;
        h.read = match fault {
            Fault::Denied => |_, _, _| Err(Fault::Denied),
            Fault::Unavailable => |_, _, _| Err(Fault::Unavailable),
            Fault::Disconnected => |_, _, _| Err(Fault::Disconnected),
            Fault::Unsupported => |_, _, _| Err(Fault::Unsupported),
            Fault::Failed => |_, _, _| Err(Fault::Failed),
            _ => |_, _, _| Err(Fault::Incompatible),
        };
        let b = batch(&mut h, 101);
        assert_eq!(b.samples[0].quality, q);
        assert_eq!(b.samples[0].value, None);
        assert_eq!(h.health.last_fault, Some(fault));
        h.read = poll_at::<102>;
        h.attempted = None;
        let c = Cancellation::default();
        assert_eq!(h.handle(request(102), &c), Err(Fault::Incompatible));
        let Reply::Catalog(cat) = h.handle(Request::Discover, &c).unwrap() else {
            panic!()
        };
        let next = batch(&mut h, 103);
        assert_eq!(next.samples[0].quality, Quality::Good);
        assert!(next.gap && next.generation > b.generation && next.generation == cat.generation);
    }
}
#[test]
fn bounded_ids_cancel_and_shutdown() {
    let mut h = setup();
    let c = Cancellation::default();
    let id = "0000abcd.3:00000058.current".to_string();
    for ids in [vec![], vec![id.clone(); 2], vec![id; MAX_SERIES + 1]] {
        assert_eq!(
            h.handle(
                Request::Sample {
                    ids,
                    stamp: stamp(101)
                },
                &c
            ),
            Err(Fault::Invalid)
        );
    }
    assert_eq!(
        h.handle(
            Request::Sample {
                ids: vec!["absent".into()],
                stamp: stamp(101)
            },
            &c
        ),
        Err(Fault::Unsupported)
    );
    c.cancel();
    assert_eq!(h.handle(request(101), &c), Err(Fault::Cancelled));
    assert_eq!(h.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
    assert!(h.current.is_none());
    assert_eq!(
        h.handle(Request::Discover, &Cancellation::default()),
        Err(Fault::Unavailable)
    );
}
#[test]
fn libre_topology_and_unavailable_sensors() {
    let mut fixture = json!({"version":"0.9.6.0","nodes":[
        {"id":"/amdcpu/0","kind":"Cpu","name":"test","parent":"","sensors":[
            {"id":"/amdcpu/0/temperature/2","type":"Temperature","name":"Core (Tctl/Tdie)","value":56.5}]},
        {"id":"/child","kind":"Other","name":"test","parent":"/amdcpu/0","sensors":[
            {"id":"/child/test","type":"Unknown","name":"test","value":null}]}]});
    let s = managed::libre(&fixture, "b").unwrap();
    assert_eq!(
        s.catalog.metrics[0].taxonomy,
        "cpu.temperature.tctl_tdie.report"
    );
    assert!(s.catalog.metrics[1]
        .description
        .contains("parent=/amdcpu/0"));
    assert_eq!(s.data[&s.catalog.metrics[1].id], Err(Quality::Missing));
    fixture["nodes"][1]["parent"] = json!("/absent");
    assert!(matches!(managed::libre(&fixture, "b"), Err(Fault::Invalid)));
    fixture["version"] = json!("1.0");
    assert!(matches!(
        managed::libre(&fixture, "b"),
        Err(Fault::Incompatible)
    ));
}
#[test]
fn no_equivalence_from_strings_and_no_default_low_level() {
    assert_eq!(
        semantics::sm2(1, "TZ01", "CPU (Tctl/Tdie)", "°C"),
        "vendor.temperature"
    );
    assert_eq!(
        semantics::libre("Cpu", "/other", "Temperature", "Core (Tctl/Tdie)"),
        "vendor.libre"
    );
    assert_eq!(
        semantics::DISTINCT.iter().collect::<BTreeSet<_>>().len(),
        semantics::DISTINCT.len()
    );
    assert!(matches!(
        Hardware::new(Source::Libre, "b"),
        Err(Fault::Conflict)
    ));
    for s in [Source::Storage, Source::Hwinfo] {
        assert!(s
            .resources()
            .iter()
            .any(|key| Source::Libre.resources().contains(key)));
    }
    assert_ne!(Source::Hwinfo.resources(), Source::Storage.resources());
}
#[test]
fn nvme_raw_precision_invalid_and_no_spurious_temperature() {
    let mut s = Snapshot::new(Source::Storage, "b", "test", "test");
    let mut b = [0u8; 512];
    assert_eq!(storage::health(&mut s, "disk", &b), Err(Fault::Invalid));
    b[0] = 3;
    b[1..3].copy_from_slice(&311u16.to_le_bytes());
    b[5] = 129;
    b[32..48].copy_from_slice(&u128::MAX.to_le_bytes());
    b[192] = 33;
    b[200] = 50;
    b[201] = 1;
    storage::health(&mut s, "disk", &b).unwrap();
    assert_eq!(s.data["disk:DataUnitRead"], Err(Quality::Invalid));
    assert_eq!(
        s.data["disk:DataUnitRead.raw128"],
        Ok(Value::Enumeration(u128::MAX.to_string()))
    );
    assert_eq!(s.data["disk:PercentageUsed"], Ok(Value::Gauge(129.)));
    assert_eq!(s.data["disk:TemperatureSensor2"], Err(Quality::Unsupported));
    assert_eq!(s.data["disk:TemperatureSensor1"], Ok(Value::Gauge(306.)));
    assert_eq!(
        s.data["disk:WarningCompositeTemperatureTime"],
        Ok(Value::Count("33".into()))
    );
}
#[test]
fn recorded_smart_attributes_never_live_or_include_device_metadata() {
    let json=br#"{"serial_number":"private","ata_smart_attributes":{"table":[{"id":194,"name":"Temperature","raw":{"value":123,"string":"123 44"},"value":55}]}}"#;
    let data = ata_recording(json, "opaque", stamp(101)).unwrap();
    assert_eq!(data.0.metrics.len(), 3);
    assert!(data
        .0
        .metrics
        .iter()
        .all(|m| m.verification == Verification::Recorded && m.class == Class::Unspecified));
    assert!(!serde_json::to_string(&data).unwrap().contains("private"));
    assert!(ata_recording(b"{}", "opaque", stamp(101)).is_err());
}

#[test]
fn header_extension_and_reordered_records() {
    let mut b = fixture(true);
    b.splice(44..44, 2000_u32.to_le_bytes());
    set(&mut b, 20, 48);
    set(&mut b, 32, 440);
    let mut a = hwinfo::decode(&b, "b").unwrap();
    a.finish().unwrap();
    assert_eq!(a.diagnostics["polling_period_raw"], 2000);
    b[440..].rotate_left(460);
    let mut other = hwinfo::decode(&b, "b").unwrap();
    other.finish().unwrap();
    assert_eq!(a.catalog, other.catalog);
    assert_eq!(a.data, other.data);
}
#[test]
fn admission_requires_clearance_and_revokes_on_competition() {
    use astral_sentinel::admission::{Activity, Conditions, Governor};
    let mut gov = Governor::default();
    let mut conditions = Conditions::default();
    assert_eq!(
        gov.admit(1, Source::Libre.budget(), &conditions),
        Err(Fault::Denied)
    );
    conditions.approved.insert(Activity::LowLevel);
    assert_eq!(
        gov.admit(2, Source::Libre.budget(), &conditions),
        Err(Fault::Denied)
    );
    conditions.external_sensor_clear = true;
    let lease = gov.admit(3, Source::Libre.budget(), &conditions).unwrap();
    assert_eq!(
        gov.admit(4, Source::Hwinfo.budget(), &conditions),
        Err(Fault::Conflict)
    );
    assert_eq!(
        gov.admit(5, Source::Storage.budget(), &conditions),
        Err(Fault::Conflict)
    );
    conditions.external_sensor_clear = false;
    assert!(gov.revoked(6, &conditions).contains(&lease));
    let mut other = Governor::default();
    other
        .admit(7, Source::Hwinfo.budget(), &conditions)
        .unwrap();
    assert_eq!(
        other.admit(8, Source::Storage.budget(), &conditions),
        Err(Fault::Conflict)
    );
    other
        .admit(9, Source::Platform.budget(), &conditions)
        .unwrap();
}
#[test]
fn replay_redacted_battery_observation() {
    use astral_sentinel::{hub::Hub, sdk::Tape};
    // Sanitized excerpt of the 2026-12-14 standard-user battery capture.
    let mut s = Snapshot::new(Source::Platform, "b", "poclass.1", "Windows battery class");
    s.device("pack", "Windows battery", DeviceKind::Battery)
        .unwrap();
    for (name, unit, v) in [
        ("DesignedCapacity", "mWh", 76088.),
        ("FullChargedCapacity", "mWh", 59439.),
        ("Capacity", "mWh", 59424.),
        ("Voltage", "mV", 17406.),
        ("Rate", "mW", 0.),
        ("CycleCount", "cycles", 134.),
    ] {
        s.add(
            "pack",
            name,
            name,
            unit,
            "battery.windows",
            "Windows battery class",
            Class::DriverReport,
            Kind::Gauge,
            Ok(Value::Gauge(v)),
        )
        .unwrap();
    }
    s.finish().unwrap();
    for m in &mut s.catalog.metrics {
        m.verification = Verification::Recorded
    }
    let mut when = stamp(1);
    when.utc_us = 1797275979928764;
    let b = Batch {
        provider: s.catalog.provider.clone(),
        provider_version: s.catalog.provider_version.clone(),
        stamp: when,
        sequence: 1,
        generation: 1,
        gap: true,
        samples: s
            .data
            .into_iter()
            .map(|(id, v)| Sample {
                id,
                value: v.ok(),
                quality: Quality::Good,
                uncertainty: None,
                age_us: 3415,
                interval_us: 0,
            })
            .collect(),
    };
    let mut tape = Tape::new("pack", s.catalog.clone()).unwrap();
    tape.record("pack", &s.catalog, &b).unwrap();
    tape.finish("pack").unwrap();
    let bytes = tape.encode().unwrap();
    let mut hub = Hub::new(2, 1024 * 1024).unwrap();
    assert_eq!(
        Tape::decode(&bytes)
            .unwrap()
            .replay(&mut hub, &Cancellation::default()),
        Ok(1)
    );
    let (cat, replayed) = hub.evidence(1).unwrap();
    assert!(cat
        .metrics
        .iter()
        .all(|m| m.verification == Verification::Recorded));
    assert_eq!(&b, replayed);
    assert!(Tape::decode(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn non_equivalent_sensors_never_compete_even_on_same_device() {
    use astral_sentinel::hub::Hub;
    let mut hub = Hub::new(5, 4 * 1024 * 1024).unwrap();
    let mut h = setup();
    let b = batch(&mut h, 101);
    let cat = h.current.as_ref().unwrap().catalog.clone();
    hub.register(cat.clone()).unwrap();
    hub.ingest(b.clone()).unwrap();
    let mut other = cat.clone();
    other.provider = "another".into();
    let mut alt = b.clone();
    alt.provider = other.provider.clone();
    hub.register(other).unwrap();
    hub.ingest(alt).unwrap();
    let preferred = hub
        .select(
            (&cat.provider, &b.samples[0].id),
            &b.stamp,
            &["another"],
            0.,
            100_000,
        )
        .unwrap();
    assert!(preferred.alternatives.is_empty());
    assert_eq!(preferred.preferred.provider, cat.provider);
    assert!(matches!(
        hub.select(
            (&cat.provider, &b.samples[0].id),
            &stamp(112),
            &[],
            0.,
            1000
        ),
        Err(Fault::Unavailable)
    ));
}

#[test]
fn typed_location_and_unit_required() {
    let gpu = "GPU [#0]: Example";
    let cpu = "CPU [#0]: AMD Ryzen test: Enhanced";
    for (ty, device, label, unit, taxonomy) in [
        (
            1,
            gpu,
            "GPU Temperature",
            "°C",
            "gpu.temperature.core.report",
        ),
        (
            1,
            gpu,
            "GPU Hot Spot Temperature",
            "°C",
            "gpu.temperature.hotspot.report",
        ),
        (
            1,
            gpu,
            "GPU Memory Junction Temperature",
            "°C",
            "memory.temperature.junction.report",
        ),
        (1, cpu, "GPU Temperature", "°C", "vendor.temperature"),
        (1, cpu, "Core 0", "°C", "cpu.temperature.core.report"),
        (1, cpu, "CPU Package", "°F", "vendor.temperature"),
        (
            2,
            cpu,
            "Core 0 VID",
            "V",
            "cpu.voltage.vid.requested.report",
        ),
        (
            6,
            cpu,
            "Core 1 Effective Clock",
            "MHz",
            "cpu.clock.effective.report",
        ),
        (6, cpu, "Core 1 Clock", "MHz", "vendor.clock"),
        (5, cpu, "CPU Package Power", "W", "cpu.power.package.report"),
        (5, cpu, "Platform Power", "W", "vendor.power"),
    ] {
        assert_eq!(semantics::sm2(ty, device, label, unit), taxonomy)
    }
}
#[test]
fn mobile_original_labels_keep_location_and_threshold_separate() {
    use semantics::sm2;
    let ryzen = "CPU [#0]: AMD Ryzen AI 7 350";
    let enhanced = "CPU [#0]: AMD Ryzen AI 7 350: Enhanced";
    let dgpu = "dGPU [#0]: NVIDIA";
    for (ty, group, name, unit, key) in [
        (1, enhanced, "Core0", "°C", "cpu.temperature.core.report"),
        (1, enhanced, "Core7", "°C", "cpu.temperature.core.report"),
        (1, enhanced, "CPU Core", "°C", "vendor.temperature"),
        (1, ryzen, "Core0", "°C", "vendor.temperature"),
        (
            1,
            enhanced,
            "CPU VDDCR_SOC VRM (SVI3 TFN)",
            "°C",
            "vrm.temperature.soc.report",
        ),
        (1, enhanced, "L3 Cache", "°C", "cpu.temperature.l3.report"),
        (
            6,
            ryzen,
            "Zen5c Core 7 T1 Effective Clock",
            "MHz",
            "cpu.clock.thread_effective.report",
        ),
        (
            6,
            ryzen,
            "Zen5 Core 0 T0 Effective Clock",
            "MHz",
            "cpu.clock.thread_effective.report",
        ),
        (
            6,
            ryzen,
            "Zen5 Core 0 Clock (perf #3)",
            "MHz",
            "vendor.clock",
        ),
        (
            2,
            ryzen,
            "Zen5c Core 1 VID",
            "V",
            "cpu.voltage.vid.requested.report",
        ),
        (
            1,
            dgpu,
            "GPU Thermal Limit",
            "°C",
            "gpu.limit.thermal_celsius.report",
        ),
        (
            1,
            dgpu,
            "GPU Memory Junction Temperature",
            "°C",
            "memory.temperature.junction.report",
        ),
        (
            1,
            "iGPU [#1]: AMD",
            "GPU Temperature",
            "°C",
            "gpu.temperature.core.report",
        ),
        (
            1,
            "DDR5 DIMM [#1]: Test",
            "SPD Hub Temperature",
            "°C",
            "memory.temperature.spd_hub.report",
        ),
    ] {
        assert_eq!(sm2(ty, group, name, unit), key);
        assert!(sm2(ty, "ACPI", name, unit).starts_with("vendor."));
    }
}

#[test]
fn enhanced_reports_require_original_group_type_and_unit() {
    use semantics::sm2;
    let amd = "CPU [#0]: AMD Ryzen test: Enhanced";
    for (ty, unit, name, quantity) in [
        (1, "°C", "CPU SOC", "temperature.soc"),
        (1, "°C", "CPU CCD2 (Tdie)", "temperature.ccd_tdie"),
        (5, "W", "Core 7 Power", "power.core"),
        (7, "%", "CPU PPT Limit", "limit.ppt.percent"),
        (7, "%", "CPU PPT FAST Limit", "limit.ppt_fast.percent"),
        (7, "%", "CPU PPT SLOW Limit", "limit.ppt_slow.percent"),
        (7, "%", "CPU TDC Limit", "limit.tdc.percent"),
        (7, "%", "CPU EDC Limit", "limit.edc.percent"),
        (7, "%", "Thermal Limit", "limit.thermal.percent"),
        (8, "Yes/No", "Thermal Throttling (HTC)", "throttling.htc"),
        (
            8,
            "Yes/No",
            "Thermal Throttling (PROCHOT CPU)",
            "throttling.prochot_cpu",
        ),
        (
            8,
            "Yes/No",
            "Thermal Throttling (PROCHOT EXT)",
            "throttling.prochot_ext",
        ),
    ] {
        assert_eq!(sm2(ty, amd, name, unit), format!("cpu.{quantity}.report"));
        for other in [
            "CPU [#0]: AMD Ryzen test",
            "CPU [#+1]: AMD Ryzen test: Enhanced",
            "ACPI",
            "GPU [#0]: AMD Ryzen test: Enhanced",
        ] {
            assert!(sm2(ty, other, name, unit).starts_with("vendor."));
        }
        assert!(sm2(ty, amd, name, "").starts_with("vendor."));
        assert!(sm2(99, amd, name, unit).starts_with("vendor."));
    }
    for name in [
        "CPU CCD (Tdie)",
        "CPU CCD-1 (Tdie)",
        "CPU CCD1",
        "CPU Skin Temperature",
        "Core +1",
    ] {
        assert_eq!(sm2(1, amd, name, "°C"), "vendor.temperature");
    }
    assert_eq!(
        sm2(
            6,
            "CPU [#1]: AMD Ryzen test",
            "Core 3 T1 Effective Clock",
            "MHz"
        ),
        "cpu.clock.thread_effective.report"
    );
    for name in [
        "Core 3 T Effective Clock",
        "Core 3 T1 Clock",
        "Core 3 T+1 Effective Clock",
        "Core 3 T1 Effective Clock (avg)",
    ] {
        assert_eq!(sm2(6, amd, name, "MHz"), "vendor.clock");
    }
}

#[test]
fn throttle_history_keeps_the_fractional_provider_statistic() {
    let mut data = fixture(true);
    let p = 44 + 392;
    set(&mut data, p, 8);
    field(&mut data, p + 12, "Thermal Throttling (PROCHOT EXT)");
    field(&mut data, p + 444, "Yes/No");
    for (i, v) in [0.0_f64, 0., 1., 0.125].iter().enumerate() {
        let start = p + 284 + i * 8;
        data[start..start + 8].copy_from_slice(&v.to_le_bytes());
    }
    let s = hwinfo::decode(&data, "b").unwrap();
    for (i, v) in [0., 0., 1., 0.125].into_iter().enumerate() {
        let m = &s.catalog.metrics[i];
        assert_eq!(m.taxonomy, "cpu.throttling.prochot_ext.report");
        assert_eq!(m.original_unit, "Yes/No");
        assert_eq!(m.class, Class::Unspecified);
        assert_eq!(s.data[&m.id], Ok(Value::Gauge(v)));
    }
}

#[test]
fn repeated_observation_is_not_a_new_poll_and_recovery_is_rate_limited() {
    let mut h = setup();
    let c = Cancellation::default();
    assert_eq!(h.handle(Request::Recover, &c), Err(Fault::Exhausted));
    let b = batch(&mut h, 101);
    h.attempted = None;
    let b2 = batch(&mut h, 102);
    assert_eq!(h.health.diagnostics["unchanged_poll"], 1);
    assert_eq!(b.generation, b2.generation);
    assert!(b2.samples[0].age_us > b.samples[0].age_us);
    assert_eq!(batch(&mut h, 110).samples[0].quality, Quality::Stale);
}
#[test]
fn repeated_poll_survives_wall_clock_jitter_in_live_hub() {
    let mut h = setup();
    let mut hub = astral_sentinel::hub::Hub::new(4, 1 << 20).unwrap();
    hub.register(h.current.as_ref().unwrap().catalog.clone())
        .unwrap();
    let first = batch(&mut h, 101);
    let anchor = first.stamp.mono_us - first.samples[0].age_us;
    hub.ingest(first).unwrap();
    let mut req = request(102);
    if let Request::Sample { stamp, .. } = &mut req {
        stamp.utc_us += 6_000;
    }
    h.attempted = None;
    let Ok(Reply::Batch(second)) = h.handle(req, &Cancellation::default()) else {
        panic!()
    };
    assert!(!second.gap);
    assert_eq!(second.stamp.mono_us - second.samples[0].age_us, anchor);
    hub.ingest(second).unwrap();
}

#[test]
fn capacity_and_catalog_wire_limit() {
    let mut bytes = fixture(true);
    let one = bytes[436..896].to_vec();
    bytes.truncate(436);
    for i in 0..MAX_SERIES / 4 {
        bytes.extend_from_slice(&one);
        set(&mut bytes, 436 + 460 * i + 8, i as u32);
    }
    set(&mut bytes, 40, (MAX_SERIES / 4) as u32);
    let mut out = hwinfo::decode(&bytes, "b").unwrap();
    out.finish().unwrap();
    assert_eq!(out.data.len(), MAX_SERIES);
    let frame = Envelope::new(Ok::<_, Fault>(Reply::Catalog(out.catalog)));
    assert!(serde_json::to_vec(&frame).unwrap().len() < MAX_FRAME);
    set(&mut bytes, 40, (MAX_SERIES / 4 + 1) as u32);
    assert!(matches!(hwinfo::decode(&bytes, "b"), Err(Fault::Exhausted)));
}

#[test]
fn interrupted_sm2_session_requires_a_new_tick_before_reuse() {
    let c = Cancellation::default();
    for (fault, expected) in [
        (Fault::Denied, Quality::Denied),
        (Fault::Conflict, Quality::Unavailable),
        (Fault::Invalid, Quality::Failed),
    ] {
        let mut h = setup();
        let initial = batch(&mut h, 101);
        h.read = match fault {
            Fault::Denied => |_, _, _| Err(Fault::Denied),
            Fault::Conflict => |_, _, _| Err(Fault::Conflict),
            _ => |_, _, _| Err(Fault::Invalid),
        };
        h.attempted = None;
        let interruption = batch(&mut h, 102);
        assert_eq!(interruption.samples[0].quality, expected);
        assert!(interruption.gap && interruption.samples[0].value.is_none());
        assert_eq!(h.health.last_fault, Some(fault));
        assert!(!h
            .health
            .diagnostics
            .contains_key("mapping_closed_or_session_expired"));
        h.read = source;
        h.attempted = None;
        assert!(matches!(
            h.handle(Request::Discover, &c),
            Ok(Reply::Catalog(_))
        ));
        let old = batch(&mut h, 103);
        assert!(old.generation > initial.generation);
        assert_eq!(old.samples[0].quality, Quality::Stale);
        assert!(old.gap && old.samples[0].value.is_none());
        h.read = poll_at::<104>;
        h.attempted = None;
        let next = batch(&mut h, 105);
        assert!(next.gap && next.samples[0].quality == Quality::Good);
    }
}

#[test]
fn interrupted_sm2_recover_during_silence_cannot_reset_age() {
    let mut h = setup();
    let c = Cancellation::default();
    let first = batch(&mut h, 101);
    // No sample observed the outage. The host recovers after a long
    // suspension, with UTC also corrected back toward the original poll.
    h.attempted = None;
    assert_eq!(h.handle(Request::Recover, &c), Ok(Reply::Ready));
    assert!(matches!(
        h.handle(Request::Discover, &c),
        Ok(Reply::Catalog(_))
    ));
    let resumed = |h: &mut Hardware, utc| {
        let mut req = request(utc);
        if let Request::Sample { stamp, .. } = &mut req {
            stamp.mono_us += 43_200_000_000;
        }
        let Ok(Reply::Batch(b)) = h.handle(req, &c) else {
            panic!()
        };
        b
    };
    let old = resumed(&mut h, 102);
    assert!(old.generation > first.generation);
    assert_eq!(old.samples[0].quality, Quality::Stale);
    assert!(old.gap && old.samples[0].value.is_none());
    h.read = poll_at::<103>;
    h.attempted = None;
    let next = resumed(&mut h, 104);
    assert!(next.gap && next.samples[0].quality == Quality::Good);
}

#[test]
fn interrupted_sm2_publisher_regression_cannot_lower_the_watermark() {
    let mut h = setup();
    let c = Cancellation::default();
    let first = batch(&mut h, 101);
    h.read = poll_at::<99>;
    h.attempted = None;
    let Ok(Reply::Catalog(cat)) = h.handle(Request::Discover, &c) else {
        panic!()
    };
    assert!(cat.generation > first.generation);
    let regressed = batch(&mut h, 102);
    assert_eq!(regressed.samples[0].quality, Quality::Stale);
    assert!(regressed.gap && regressed.samples[0].value.is_none());
    h.read = source;
    h.attempted = None;
    assert_eq!(batch(&mut h, 103).samples[0].quality, Quality::Stale);
    h.read = poll_at::<104>;
    h.attempted = None;
    let fresh = batch(&mut h, 105);
    assert!(fresh.gap && fresh.samples[0].quality == Quality::Good);
}
