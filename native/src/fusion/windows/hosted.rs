//! Hosted Windows only. No archive writer, capture files, UI or trace session.
use super::*;

#[test]
#[ignore = "requires staged Windows workers on a disposable GitHub-hosted runner"]
fn installed_rotation() {
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("AF_HOSTED_WINDOWS_ROTATION", "1"),
        ("AF_SMOKE_MEMORY", "1"),
    ] {
        assert!(
            std::env::var(name).is_ok_and(|v| v == value),
            "hosted gate closed"
        );
    }
    assert!(
        cfg!(windows) && volatile_store(),
        "requires Windows smoke build"
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut f = Fusion::new(
        Directory::default(),
        Selection {
            profile: Profile::Gaming,
            ..Selection::default()
        },
        Permit::default(),
        32 << 20,
        Cancellation::default(),
    )
    .unwrap();
    // Cargo can put a test under deps or build/<crate>/<hash>/out.
    // Use the fixed staging directory and confirm the running binary belongs to it.
    let stage = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/debug")
        .canonicalize()
        .unwrap();
    assert!(f.install.canonicalize().unwrap().starts_with(&stage));
    f.install = stage;
    for group in GROUPS {
        assert!(f.install.join(plan(group).unwrap().worker).is_file());
    }

    // Retain one real Hub across the two paths to exercise the stricter
    // reconnect case. Ordinary profile changes may instead recreate Fusion.
    let manual_start = metrics::ticks() * 1000;
    let snapshot = f.read_once(Source::Display).unwrap();
    assert!(snapshot.batch.provider == "windows.display");
    assert!(!snapshot.batch.samples.is_empty());
    let display = GROUPS.iter().position(|g| *g == "display").unwrap();
    f.selection.profile = Profile::Windows;
    f.policy = f.selection.policy().unwrap();
    assert!(matches!(f.read_once(Source::Display), Err(Fault::Denied)));

    let process = GROUPS.iter().position(|g| *g == "process").unwrap();
    let mut counts = [0_usize; GROUPS.len()];
    let mut epochs = [0_u64; GROUPS.len()];
    epochs[display] = snapshot.batch.generation;
    let mut paired = 0;
    let mut advanced = false;
    let mut last_process = 0;
    let mut valid_cpu = 0;
    let mut ticks = 0;
    // Drive the production rotation only, using actual host time and the
    // original T0 admission path. Never start the general desktop collector.
    while Instant::now() < deadline && ticks < 60 {
        ticks += 1;
        f.stamp = f.clock.stamp(metrics::now(), metrics::ticks());
        let conditions = f.current_conditions();
        f.leases(&conditions).unwrap();
        let after = f.windows.slots[process].cursor.after;
        let mut delivered = 0;
        f.windows_step(&conditions, false, &mut |raw, record| {
            delivered += 1;
            assert!(raw.is_none());
            let c = &record.catalog;
            let b = &record.batch;
            c.validate().unwrap().check(c, b).unwrap();
            let i = GROUPS
                .iter()
                .position(|g| b.provider == format!("windows.{g}"))
                .unwrap();
            let p = plan(GROUPS[i]).unwrap();
            assert!(c.metrics.len() <= p.catalog_limit);
            assert!(!b.samples.is_empty() && b.samples.len() <= p.active_limit);
            if i == display && counts[i] == 0 {
                assert!(b.stamp.mono_us >= manual_start + 30 * SECOND);
            }
            counts[i] += 1;
            if b.sequence == 1 {
                assert!(b.generation > epochs[i], "registration did not advance");
                epochs[i] = b.generation;
            } else {
                assert!(b.sequence == 2 && b.generation == epochs[i]);
            }
            if i == process {
                let mut high = 0;
                for d in &c.devices {
                    let Anchor::Task { id, .. } = &d.anchor else {
                        panic!("expected task")
                    };
                    assert!(*id > after, "task cursor did not advance");
                    high = high.max(*id);
                }
                assert!(high > 0);
                if b.sequence == 1 {
                    if after != 0 {
                        assert!(after == last_process);
                        advanced = true;
                    }
                    last_process = high;
                } else {
                    assert!(high == last_process);
                    assert!(b.samples.iter().all(|s| s.interval_us >= 5 * SECOND));
                    let good = b
                        .samples
                        .iter()
                        .filter(|s| {
                            s.id.ends_with(".cpu")
                                && s.quality == Quality::Good
                                && s.value.is_some()
                        })
                        .count();
                    valid_cpu += good;
                    if good > 0 {
                        paired += 1;
                    }
                }
            }
        });
        assert!(delivered <= 1);
        if advanced && paired >= 2 && counts.iter().all(|n| *n > 0) && f.windows.live.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1016));
    }
    f.windows_stop();
    assert!(f.host.shutdown().is_empty());
    println!("Windows rotation counts {counts:?}, paired pages {paired}, valid CPU deltas {valid_cpu}, ticks {ticks}");
    assert!(counts.iter().all(|n| *n > 0), "missing hosted worker batch");
    assert!(epochs[display] > snapshot.batch.generation);
    assert!(advanced, "no nonzero task cursor observed");
    assert!(paired >= 2 && valid_cpu >= 2, "task rotation incomplete");
}
