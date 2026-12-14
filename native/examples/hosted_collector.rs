//! Short hosted measurement of the normal sampler and bounded writer, without Tauri.
use astral_forge::{metrics::ticks, runtime::Engine};
use std::{env, thread, time::Duration};

fn main() {
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(
        env::var("ASTRAL_RUNNER_KIND").as_deref(),
        Ok("github-hosted")
    );
    let path = env::temp_dir().join(format!("af-ci-{}-{}.sqlite", std::process::id(), ticks()));
    assert!(!path.exists());
    let engine = Engine::start(path);
    thread::sleep(Duration::from_secs(27));
    engine.shutdown();
    let report = engine.snapshot();
    assert_eq!(report.faults, 0);
    assert!(report.latest.is_some_and(|b| b.seq >= 20));
    // Report reserve suspension explicitly. Never relax it on a smaller runner.
    if report.dropped > 0 {
        assert_eq!(report.storage, "Reserve · writes suspended");
    }
    println!(
        "Hosted engine saved={} dropped={}",
        report.saved, report.dropped
    );
}
