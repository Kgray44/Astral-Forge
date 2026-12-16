use astral_sentinel::v1::*;
use astral_windows::WindowsProvider;

fn now(t: u64) -> Stamp {
    Stamp {
        mono_us: t,
        utc_us: 1000000 + t,
        run: "sample".into(),
        boot: "test".into(),
    }
}
fn start(p: &mut WindowsProvider) -> Catalog {
    let c = Cancellation::default();
    assert_eq!(p.handle(Request::Initialize, &c), Ok(Reply::Ready));
    let Ok(Reply::Catalog(c)) = p.handle(Request::Discover, &c) else {
        panic!("catalog")
    };
    c
}
fn request(id: &str, t: u64) -> Request {
    Request::Sample {
        ids: vec![id.into()],
        stamp: now(t),
    }
}

#[test]
fn supported_request_sequence_and_explicit_ids() {
    let mut p = WindowsProvider::new("memory", "test").unwrap();
    let c = Cancellation::default();
    assert_eq!(p.handle(Request::Discover, &c), Err(Fault::Disconnected));
    let catalog = start(&mut p);
    assert_eq!(catalog.provider, "windows.memory");
    assert!(!catalog.metrics.is_empty());
    let id = &catalog.metrics[0].id;
    for (t, gap) in [(1, true), (1_000_001, false), (8_000_001, true)] {
        let Ok(Reply::Batch(b)) = p.handle(request(id, t), &c) else {
            panic!("batch")
        };
        assert_eq!(b.samples.len(), 1);
        assert_eq!(&b.samples[0].id, id);
        assert_eq!(b.gap, gap);
        assert_eq!(b.samples[0].interval_us, if gap { 0 } else { 1_000_000 });
        assert_eq!(
            b.samples[0].quality == Quality::Good,
            b.samples[0].value.is_some()
        );
        let wire = serde_json::to_vec(&Envelope::new(&b)).unwrap();
        assert_eq!(
            serde_json::from_slice::<Envelope<Batch>>(&wire)
                .unwrap()
                .open()
                .unwrap(),
            b
        );
    }
    assert_eq!(p.handle(request(id, 3), &c), Err(Fault::Invalid));
    assert_eq!(p.handle(request("unknown", 5), &c), Err(Fault::Invalid));
    assert_eq!(
        p.handle(
            Request::Sample {
                ids: vec![id.clone(), id.clone()],
                stamp: now(100)
            },
            &c
        ),
        Err(Fault::Invalid)
    );
    assert_eq!(
        p.handle(request(id, MAX_SAFE_INTEGER + 1), &c),
        Err(Fault::Invalid)
    );
    assert_eq!(p.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
    assert_eq!(p.handle(request(id, 4), &c), Err(Fault::Disconnected));
}
#[test]
fn cancellation_shutdown_and_recovery() {
    let mut p = WindowsProvider::new("memory", "test").unwrap();
    let first = start(&mut p);
    let c = Cancellation::default();
    c.cancel();
    assert_eq!(p.handle(Request::Discover, &c), Err(Fault::Cancelled));
    assert_eq!(p.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
    let c = Cancellation::default();
    assert_eq!(p.handle(Request::Recover, &c), Ok(Reply::Ready));
    let Ok(Reply::Catalog(next)) = p.handle(Request::Discover, &c) else {
        panic!("catalog")
    };
    assert!(next.generation > first.generation);
    assert_eq!(p.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
}
#[test]
fn local_process_scope_and_birth_anchor() {
    let pid = std::process::id();
    for name in ["process", "thread"] {
        let mut p = WindowsProvider::new(name, "test").unwrap().for_pid(pid);
        let cat = start(&mut p);
        let anchor = cat
            .devices
            .iter()
            .find_map(|d| match &d.anchor {
                Anchor::Task {
                    id, creation_ticks, ..
                } => Some((*id, creation_ticks)),
                _ => None,
            })
            .unwrap();
        if name == "process" {
            assert_eq!(anchor.0, pid)
        }
        assert!(anchor.1.parse::<u64>().unwrap() > 0);
        assert!(cat.metrics.iter().all(|d| !d.original_id.contains(".exe")));
        let cpu = &cat.metrics.iter().find(|d| d.name == "cpu").unwrap().id;
        let c = Cancellation::default();
        let Ok(Reply::Batch(b)) = p.handle(request(cpu, 1), &c) else {
            panic!()
        };
        assert!(matches!(
            b.samples[0].quality,
            Quality::Reset | Quality::Gone
        ));
        assert_eq!(p.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
    }
}
#[test]
fn rejects_untrusted_inputs() {
    assert!(WindowsProvider::new("shell", "boot").is_err());
    assert!(WindowsProvider::new("power", "").is_err());
    assert!(WindowsProvider::new("memory", "a\nb").is_err());
}
