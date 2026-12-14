//! T3-shaped synthetic batches, using the shared T0 SDK.
use astral_graphics::{attribution::*, PresentMon};
use astral_sentinel::{
    sdk::{gauge, reading},
    v1::*,
};

fn stamp(mono_us: u64) -> Stamp {
    Stamp {
        boot: "b".into(),
        run: "r".into(),
        mono_us,
        utc_us: mono_us + 1000000,
    }
}
fn task(pid: u32, ticks: &str) -> Anchor {
    Anchor::Task {
        boot: "b".into(),
        id: pid,
        creation_ticks: ticks.into(),
    }
}
fn frame() -> (Catalog, Batch) {
    let mut csv = include_str!("../fixtures/default.csv").lines();
    let mut p = PresentMon::new(
        task(42, "123"),
        csv.next().unwrap(),
        Verification::Synthetic,
    )
    .unwrap();
    let cancel = Cancellation::default();
    p.handle(Request::Initialize, &cancel).unwrap();
    let Reply::Catalog(cat) = p.handle(Request::Discover, &cancel).unwrap() else {
        panic!()
    };
    let ids = cat
        .metrics
        .iter()
        .filter(|m| m.state == Capability::Available)
        .map(|m| m.id.clone())
        .collect();
    p.handle(
        Request::Subscribe {
            mode: Mode::Event,
            ids,
        },
        &cancel,
    )
    .unwrap();
    // QPC 110000 at 1 MHz precedes this delivery by 40000 us.
    p.ingest(csv.next().unwrap(), 150000).unwrap();
    let Reply::Batch(b) = p
        .handle(
            Request::Next {
                stamp: stamp(150000),
            },
            &cancel,
        )
        .unwrap()
    else {
        panic!()
    };
    (cat, b)
}
fn point<'a>(c: &'a Catalog, b: &'a Batch) -> FramePoint<'a> {
    FramePoint::new(
        c,
        b,
        ClockPair {
            stamp: &stamp(100000),
            ticks: 100000,
            frequency: 1000000,
        },
    )
    .unwrap()
}
fn device(key: &str, kind: DeviceKind) -> Device {
    Device {
        local_id: key.into(),
        kind,
        anchor: Anchor::Boot {
            boot: "b".into(),
            key: key.into(),
        },
        label: "test".into(),
        state: Capability::Available,
    }
}

#[test]
fn attribute_only_contiguous_work_in_event_window() {
    let (fc, fb) = frame();
    let f = point(&fc, &fb);
    assert_eq!(f.event_us, 110000);
    assert_eq!(f.chain, "0xA");
    let mut c = fc.clone();
    c.provider = "graphics.clients".into();
    c.metrics.clear();
    c.devices = vec![device("luid.7", DeviceKind::Gpu)];
    let mut old = Batch {
        provider: c.provider.clone(),
        stamp: stamp(100000),
        samples: vec![],
        ..fb.clone()
    };
    let original = "DXCore.node[0].engine[1].AdapterEngineRunningTimeByProcessMicroseconds";
    for (pid, ticks) in [(42, "123"), (42, "124"), (50, "999"), (51, "3"), (52, "4")] {
        let key = format!("task.{pid}.{ticks}");
        c.devices.push(Device {
            anchor: task(pid, ticks),
            ..device(&key, DeviceKind::Process)
        });
        let id = format!("luid.7/{original}/{key}");
        c.metrics.push(Descriptor {
            device: key,
            original_id: original.into(),
            unit: "us".into(),
            original_unit: "us".into(),
            kind: Kind::Cumulative {
                bits: 64,
                wraps: false,
            },
            verification: Verification::Synthetic,
            ..gauge(&id, original, "clients")
        });
        old.samples.push(reading(&id, Value::Count("10".into())));
    }
    let mut new = Batch {
        stamp: stamp(120000),
        sequence: 2,
        ..old.clone()
    };
    for (s, v) in new.samples.iter_mut().zip(["60", "80", "15", "2", "30000"]) {
        s.value = Some(Value::Count(v.into()));
    }
    let compositor = task(50, "999");
    let rows = f.activity(&c, &old, &new, Some(&compositor)).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].role, Role::Target);
    assert_eq!((rows[0].engine_us, rows[0].elapsed_us), (50, 20000));
    assert_eq!(rows[1].role, Role::OtherTask);
    assert_eq!(rows[2].role, Role::Compositor);
    new.gap = true;
    assert!(f.activity(&c, &old, &new, None).is_err());
    new.gap = false;
    new.stamp = stamp(110000);
    assert!(matches!(
        f.activity(&c, &old, &new, None),
        Err(Fault::Unavailable)
    ));
    new.stamp = stamp(120000);
    new.stamp.run = "another".into();
    assert!(matches!(
        f.activity(&c, &old, &new, None),
        Err(Fault::Incompatible)
    ));
}

#[test]
fn ambiguous_sources_stay_separate() {
    let (fc, fb) = frame();
    let f = point(&fc, &fb);
    let mut c = fc.clone();
    c.provider = "graphics.dxgi".into();
    c.devices.clear();
    c.metrics.clear();
    let mut b = Batch {
        provider: c.provider.clone(),
        stamp: stamp(60000),
        samples: vec![],
        ..fb.clone()
    };
    for key in ["luid.7", "luid.8", "luid.9"] {
        c.devices.push(device(key, DeviceKind::Gpu));
        c.devices
            .push(device(&format!("{key}.target.42"), DeviceKind::Display));
        let original = "QueryDisplayConfig.target[42].source";
        let id = format!("{key}/{original}");
        c.metrics.push(Descriptor {
            device: key.into(),
            original_id: original.into(),
            kind: Kind::Enumeration,
            verification: Verification::Synthetic,
            ..gauge(&id, original, "dxgi")
        });
        let source = if key == "luid.9" { 2 } else { 1 };
        b.samples
            .push(reading(&id, Value::Enumeration(format!("{key}.{source}"))));
    }
    let paths = f.display_paths(&c, &b).unwrap();
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0].source_adapter, "luid.7");
    assert_eq!(paths[1].target.local_id, "luid.8.target.42");
    b.stamp = stamp(120000);
    assert!(matches!(f.display_paths(&c, &b), Err(Fault::Unavailable)));
    b.stamp = stamp(60000);
    b.generation += 1;
    assert!(f.display_paths(&c, &b).is_err());
}
