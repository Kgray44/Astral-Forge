use astral_sentinel::v1::*;
use astral_windows::{policy::*, WindowsProvider, GROUPS};
use std::process::Command;

fn open(group: &str) -> WindowsProvider {
    let mut p = WindowsProvider::production(group, "boot")
        .unwrap()
        .for_pid(std::process::id());
    assert_eq!(
        p.handle(Request::Initialize, &Cancellation::default()),
        Ok(Reply::Ready)
    );
    p
}
fn discover(p: &mut WindowsProvider) -> Catalog {
    let Reply::Catalog(c) = p
        .handle(Request::Discover, &Cancellation::default())
        .unwrap()
    else {
        panic!()
    };
    c.validate().unwrap();
    c
}
fn sample(p: &mut WindowsProvider, ids: Vec<String>, t: u64) -> Response {
    p.handle(
        Request::Sample {
            ids,
            stamp: Stamp {
                boot: "boot".into(),
                run: "run".into(),
                mono_us: t,
                utc_us: t + 1,
            },
        },
        &Cancellation::default(),
    )
}

#[test]
fn registration_matches_leaf_and_fits_host() {
    let registered: serde_json::Value =
        serde_json::from_str(include_str!("../registration.json")).unwrap();
    assert_eq!(registered, manifest());
    let mut catalog = 0;
    let mut lanes = 0;
    for group in GROUPS {
        let plan = policy(group).unwrap();
        catalog += plan.catalog;
        lanes += plan.active;
        assert!(plan.active <= plan.catalog && plan.active >= plan.defaults.len());
        assert_eq!(plan.budget().series, plan.active as u32);
        assert_eq!(
            !plan.defaults.is_empty(),
            matches!(*group, "core" | "memory" | "power")
        );
        assert_eq!(plan.budget().write_bytes, [0, 0]);
    }
    assert_eq!((catalog, lanes), (3536, 368));
    assert!(policy("unregistered").is_err());
}
#[test]
fn unchanged_catalog_preserves_sequence_and_baseline_fails_closed() {
    let mut p = open("memory");
    let plan = policy("memory").unwrap();
    let mut c = discover(&mut p);
    let ids = plan.baseline(&c).unwrap();
    assert_eq!(ids.len(), 4);
    for i in 1..=2 {
        assert_eq!(discover(&mut p), c);
        let Reply::Batch(b) = sample(&mut p, ids.clone(), i * 1_000_000).unwrap() else {
            panic!()
        };
        assert_eq!((b.sequence, b.gap), (i, i == 1));
        c.validate().unwrap().check(&c, &b).unwrap();
    }
    let m = c.metrics.iter_mut().find(|d| d.id == ids[0]).unwrap();
    m.state = Capability::Denied;
    assert_eq!(plan.baseline(&c).unwrap().len(), 3);
    assert_eq!(policy("core").unwrap().baseline(&c), Err(Fault::Invalid));
}
#[test]
fn new_thread_exits_and_its_identity_is_retired() {
    use std::sync::mpsc::channel;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    let mut p = open("thread");
    let original = discover(&mut p);
    let (tx, rx) = channel();
    let (stop, wait) = channel::<()>();
    let thread = std::thread::spawn(move || {
        tx.send(unsafe { GetCurrentThreadId() }).unwrap();
        let _ = wait.recv();
    });
    let tid = rx.recv().unwrap();
    let live = discover(&mut p);
    assert!(live.generation > original.generation);
    let d = live
        .devices
        .iter()
        .find(|d| matches!(d.anchor,Anchor::Task{id,..} if id==tid))
        .unwrap();
    let id = live
        .metrics
        .iter()
        .find(|m| m.device == d.local_id && m.name == "kernel")
        .unwrap()
        .id
        .clone();
    let Reply::Batch(b) = sample(&mut p, vec![id.clone()], 1).unwrap() else {
        panic!()
    };
    assert_eq!(b.samples[0].quality, Quality::Good);
    stop.send(()).unwrap();
    thread.join().unwrap();
    let Reply::Batch(b) = sample(&mut p, vec![id], 5_000_001).unwrap() else {
        panic!()
    };
    assert_eq!(b.samples[0].quality, Quality::Gone);
    assert_eq!(b.samples[0].value, None);
    let end = discover(&mut p);
    assert!(end.generation > live.generation);
    assert!(!end.devices.contains(d));
}
#[test]
fn production_worker_has_no_implicit_samples() {
    for command in ["catalog", "baseline"] {
        let r = Command::new(env!("CARGO_BIN_EXE_astral-windows"))
            .args([command, "memory"])
            .output()
            .unwrap();
        assert!(r.status.success(), "{:?}", r.stderr);
        let replies: Vec<_> = r
            .stdout
            .split(|v| *v == b'\n')
            .filter(|l| !l.is_empty())
            .map(|line| {
                assert!(line.len() <= RESPONSE_BYTES);
                serde_json::from_slice::<Envelope<Response>>(line)
                    .unwrap()
                    .open()
                    .unwrap()
                    .unwrap()
            })
            .collect();
        let Reply::Catalog(c) = &replies[0] else {
            panic!()
        };
        assert!(matches!(replies.last(), Some(Reply::Health(_))));
        if command == "catalog" {
            assert_eq!(replies.len(), 2);
        } else {
            assert_eq!(replies.len(), 3);
            let Reply::Batch(b) = &replies[1] else {
                panic!()
            };
            c.validate().unwrap().check(c, b).unwrap();
            let ids: Vec<_> = b.samples.iter().map(|s| s.id.clone()).collect();
            assert_eq!(ids, policy("memory").unwrap().baseline(c).unwrap());
        }
    }
}
#[test]
fn aggregate_udp_and_interface_admission() {
    let mut p = open("network");
    let c = discover(&mut p);
    assert!(c.metrics.len() <= policy("network").unwrap().catalog);
    let udp: Vec<_> = c
        .metrics
        .iter()
        .filter(|d| d.source == "GetUdpStatisticsEx")
        .collect();
    assert_eq!(udp.len(), 10);
    assert_eq!(udp.iter().filter(|d| d.kind == Kind::Gauge).count(), 2);
    assert!(policy("network").unwrap().baseline(&c).unwrap().is_empty());
    let ids = udp.iter().map(|m| m.id.clone()).collect();
    let Reply::Batch(b) = sample(&mut p, ids, 1).unwrap() else {
        panic!()
    };
    c.validate().unwrap().check(&c, &b).unwrap();
    assert_eq!(b.samples.len(), 10);
}

// Hosted Windows smoke only. Functional checks, no timing or load assertions.
#[test]
#[ignore = "run on an isolated Windows runner"]
fn production_core_smoke() {
    let mut p = WindowsProvider::production("core", "boot").unwrap();
    p.handle(Request::Initialize, &Cancellation::default())
        .unwrap();
    let c = discover(&mut p);
    assert_eq!(c.metrics.len(), 7);
    let ids = policy("core").unwrap().baseline(&c).unwrap();
    assert!(ids.iter().any(|id| id == "system.cpu_busy"));
    for i in 1..=2 {
        if i == 2 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let Reply::Batch(b) = sample(&mut p, ids.clone(), i * 1_000_000).unwrap() else {
            panic!()
        };
        c.validate().unwrap().check(&c, &b).unwrap();
        let busy = b
            .samples
            .iter()
            .find(|s| s.id == "system.cpu_busy")
            .unwrap();
        if i == 1 {
            assert_eq!(busy.quality, Quality::Reset);
        } else {
            assert!(matches!(busy.value,Some(Value::Gauge(v)) if (0.0..=100.0).contains(&v)));
        }
    }
}
#[test]
fn every_production_group_obeys_cancelled_discovery() {
    for group in GROUPS {
        let mut p = WindowsProvider::production(group, "fixture").unwrap();
        let c = Cancellation::default();
        c.cancel();
        assert_eq!(p.handle(Request::Initialize, &c), Err(Fault::Cancelled));
        assert_eq!(
            p.handle(Request::Initialize, &Cancellation::default()),
            Ok(Reply::Ready)
        );
        assert_eq!(p.handle(Request::Discover, &c), Err(Fault::Cancelled));
        assert_eq!(p.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
    }
}
