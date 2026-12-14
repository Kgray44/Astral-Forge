use super::*;
use std::{
    cell::Cell,
    sync::atomic::{AtomicU32, Ordering},
};

fn target() -> Target {
    Target {
        scope: Scope::Thread,
        id: 17,
        creation_ticks: 123,
    }
}

struct Script(Cell<u32>);

impl Counter for Script {
    fn read(&self) -> Result<u64, Fault> {
        let step = self.0.get();
        self.0.set(step + 1);
        match step {
            0 => Ok(2),
            1 => Ok(u64::MAX),
            2 => Ok(5),
            _ => Err(Fault::Disconnected),
        }
    }
}

fn scripted() -> Cycles {
    Cycles::new(target(), "b".into(), |_| Ok(Box::new(Script(Cell::new(0))))).unwrap()
}

fn get(us: u64) -> Request {
    Request::Sample {
        ids: vec!["windows.thread.cycles".into()],
        stamp: Stamp {
            boot: "b".into(),
            run: "r".into(),
            mono_us: us,
            utc_us: us + 1,
        },
    }
}

#[test]
fn plan_bounds_apply_before_open() {
    for (duration_us, period_us) in [
        (0, 0),
        (200_000, 99_999),
        (60_000_001, 1_000_000),
        (60_000_000, 100_000),
        (1, u64::MAX),
    ] {
        let plan = Plan {
            duration_us,
            period_us,
        };
        let unopened =
            Cycles::new(target(), "b".into(), |_| panic!("invalid plan opened")).unwrap();
        assert!(matches!(
            observe(unopened, plan, &Cancellation::default()),
            Err(Fault::Invalid | Fault::Exhausted)
        ));
    }
    assert_eq!(
        Plan {
            duration_us: 25_600_000,
            period_us: 100_000
        }
        .rows(),
        Ok(256)
    );
}

#[test]
fn loss_reset_recover_and_shutdown_with_cancelled_token() {
    let mut p = scripted();
    let cancel = Cancellation::default();
    assert_eq!(p.handle(Request::Initialize, &cancel), Ok(Reply::Ready));
    let Ok(Reply::Batch(first)) = p.handle(get(0), &cancel) else {
        panic!()
    };
    assert_eq!(
        first.samples[0].value,
        Some(Value::Count(u64::MAX.to_string()))
    );
    let Ok(Reply::Batch(second)) = p.handle(get(100_000), &cancel) else {
        panic!()
    };
    assert!(second.gap);
    assert_eq!(second.samples[0].quality, Quality::Reset);
    assert!(second.samples[0].value.is_none());
    assert_eq!(p.handle(get(200_000), &cancel), Err(Fault::Disconnected));
    assert_eq!(p.health.state, Capability::Gone);
    assert!(p.counter.is_none());
    assert_eq!(p.handle(Request::Recover, &cancel), Ok(Reply::Ready));
    let Ok(Reply::Batch(b)) = p.handle(get(0), &cancel) else {
        panic!()
    };
    assert_eq!((b.generation, b.sequence), (2, 1));
    cancel.cancel();
    assert_eq!(p.handle(get(300_000), &cancel), Err(Fault::Cancelled));
    assert_eq!(p.handle(Request::Shutdown, &cancel), Ok(Reply::Stopped));
    assert!(p.counter.is_none());
}

#[test]
fn clock_identity_and_frequency_are_checked_before_reading() {
    let mut p = scripted();
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    p.handle(get(100_000), &token).unwrap();
    assert_eq!(p.handle(get(99_999), &token), Err(Fault::Invalid));
    assert_eq!(p.handle(get(100_001), &token), Err(Fault::Exhausted));
    let Request::Sample { ids, mut stamp } = get(200_000) else {
        panic!()
    };
    stamp.boot = "a".into();
    assert_eq!(
        p.handle(Request::Sample { ids, stamp }, &token),
        Err(Fault::Invalid)
    );
    assert_eq!(
        p.handle(
            Request::Next {
                stamp: Stamp {
                    boot: "b".into(),
                    run: "r".into(),
                    mono_us: 0,
                    utc_us: 1
                }
            },
            &token
        ),
        Err(Fault::Unsupported)
    );
}

#[test]
fn denied_and_panicking_adapters_leave_no_resource() {
    for (open, err, state) in [
        (
            (|_| Err(Fault::Denied)) as Open,
            Fault::Denied,
            Capability::Denied,
        ),
        (
            (|_| panic!("provider error")) as Open,
            Fault::Failed,
            Capability::Failed,
        ),
    ] {
        let mut p = Cycles::new(target(), "b".into(), open).unwrap();
        assert_eq!(
            p.handle(Request::Initialize, &Cancellation::default()),
            Err(err)
        );
        assert_eq!(p.health.state, state);
        assert!(p.counter.is_none());
    }
}

struct Stable;
static DROPS: AtomicU32 = AtomicU32::new(0);
impl Counter for Stable {
    fn read(&self) -> Result<u64, Fault> {
        Ok(42)
    }
}
impl Drop for Stable {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn stale_and_clock_discontinuities_break_continuity() {
    let mut p = Cycles::new(target(), "b".into(), |_| Ok(Box::new(Stable))).unwrap();
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    p.handle(get(0), &token).unwrap();
    let Ok(Reply::Batch(stale)) = p.handle(get(11_000_000), &token) else {
        panic!()
    };
    assert!(stale.gap);
    let mut r = get(11_100_000);
    if let Request::Sample { stamp, .. } = &mut r {
        stamp.utc_us += 600_000;
    }
    let Ok(Reply::Batch(jump)) = p.handle(r, &token) else {
        panic!()
    };
    assert!(jump.gap);
}

#[test]
fn cancellation_while_waiting_is_bounded_and_drops_the_handle() {
    let p = Cycles::new(target(), "b".into(), |_| Ok(Box::new(Stable))).unwrap();
    let before = DROPS.load(Ordering::Relaxed);
    let token = Cancellation::default();
    let stop = token.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        stop.cancel();
    });
    let result = observe(
        p,
        Plan {
            duration_us: 4_000_000,
            period_us: 1_000_000,
        },
        &token,
    )
    .unwrap();
    t.join().unwrap();
    assert_eq!(result.outcome, Err(Fault::Cancelled));
    assert_eq!(result.batches.len(), 1);
    assert!(DROPS.load(Ordering::Relaxed) > before);
}
