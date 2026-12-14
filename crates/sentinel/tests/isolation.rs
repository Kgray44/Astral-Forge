//! A separate harness-free test process doubles as a disposable faulting leaf.
//! The production reference binary has no failure switches.
use astral_sentinel::{
    v1::*,
    worker::{serve, Worker},
};
use std::{
    env, thread,
    time::{Duration, Instant},
};

struct Leaf;
impl Provider for Leaf {
    fn handle(&mut self, r: Request, _: &Cancellation) -> Response {
        match r {
            Request::Discover => std::process::exit(42),
            Request::Health => {
                thread::sleep(Duration::from_secs(10));
                Err(Fault::Failed)
            }
            Request::Initialize => Ok(Reply::Ready),
            Request::Shutdown => Ok(Reply::Stopped),
            _ => Err(Fault::Unsupported),
        }
    }
}
fn main() {
    const CHILD: &str = "ASTRAL_SENTINEL_ISOLATION_TEST_CHILD";
    if env::var_os(CHILD).is_some() {
        let _ = serve(Leaf);
        return;
    }
    // This test is its own process and no threads have started yet.
    env::set_var(CHILD, "1");
    let path = env::current_exe().unwrap();
    let token = Cancellation::default();
    for (r, expected) in [
        (Request::Discover, Fault::Disconnected),
        (Request::Health, Fault::Timeout),
    ] {
        let mut leaf = Worker::start(&path, Duration::from_millis(1500)).unwrap();
        assert_eq!(leaf.handle(Request::Initialize, &token), Ok(Reply::Ready));
        let start = Instant::now();
        assert_eq!(leaf.handle(r, &token), Err(expected));
        assert!(start.elapsed() < Duration::from_secs(6));
        assert!(!leaf.running());
    }
    let mut leaf = Worker::start(&path, Duration::from_secs(3)).unwrap();
    assert_eq!(leaf.handle(Request::Initialize, &token), Ok(Reply::Ready));
    let cancelled = token.clone();
    let stop = thread::spawn(move || {
        thread::sleep(Duration::from_millis(40));
        cancelled.cancel()
    });
    assert_eq!(leaf.handle(Request::Health, &token), Err(Fault::Cancelled));
    stop.join().unwrap();
    assert!(!leaf.running());
    println!("leaf exit, deadline, fresh worker and mid-call cancellation passed");
}
