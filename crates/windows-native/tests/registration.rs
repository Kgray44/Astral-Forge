//! One test in this executable so the launch environment is private.
use astral_sentinel::{
    admission::Conditions, hub::Hub, runtime::Runtime, schedule::Scheduler, v1::*,
};
use astral_windows::policy::*;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        for group in ["memory", "process"] {
            let _ = fs::remove_file(self.0.join(worker_name(group).unwrap()));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn fixed_worker_registration_discovery_and_refresh() {
    let image = Path::new(env!("CARGO_BIN_EXE_astral-windows"));
    let path = image
        .parent()
        .unwrap()
        .join(format!("registration-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let root = Fixture(path);
    for group in ["memory", "process"] {
        fs::hard_link(image, root.0.join(worker_name(group).unwrap())).unwrap();
    }
    // Fixed workers must ignore unrelated diagnostic configuration.
    env::set_var("ASTRAL_WINDOWS_BOOT", "fixture");
    env::set_var("ASTRAL_WINDOWS_GROUP", "wrong");
    env::set_var("ASTRAL_WINDOWS_DIAGNOSTIC", "fixture");
    let stamp = |mono_us| Stamp {
        boot: "fixture".into(),
        run: "run".into(),
        mono_us,
        utc_us: mono_us + 1,
    };
    let cancel = Cancellation::default();
    let conditions = Conditions::default();
    let mut host = Runtime::new(
        Hub::new(4, 16 * 1024 * 1024).unwrap(),
        Scheduler::new(2).unwrap(),
        stamp(0),
    )
    .unwrap();
    for group in ["memory", "process"] {
        connect(&mut host, &root.0, group, &conditions, &cancel).unwrap();
    }
    let proc = host.hub().discover("windows.process").unwrap();
    assert!(proc.metrics.len() <= policy("process").unwrap().catalog);
    assert!(proc.metrics.len().is_multiple_of(20));
    assert!(host
        .tick(stamp(1), &conditions, &cancel, None)
        .unwrap()
        .is_empty());
    let provider = "windows.memory";
    let plan = policy("memory").unwrap();
    let cat = host.hub().discover(provider).unwrap().clone();
    for id in plan.baseline(&cat).unwrap() {
        host.configure(provider, &id, plan.budget().period_us)
            .unwrap();
    }
    for n in 1..=2 {
        let results = host
            .tick(stamp(n * 1_000_000), &conditions, &cancel, None)
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, provider);
        let index = results[0].1.as_ref().unwrap();
        let b = host.hub().evidence(*index).unwrap().1;
        assert_eq!((b.sequence, b.samples.len()), (n, 4));
        assert_eq!(
            host.manage(provider, Request::Discover, &cancel),
            Ok(Reply::Catalog(cat.clone()))
        );
    }
    host.manage(provider, Request::Recover, &cancel).unwrap();
    assert!(host
        .tick(stamp(3_000_000), &conditions, &cancel, None)
        .unwrap()
        .is_empty());
    assert!(host.shutdown().is_empty());
}
