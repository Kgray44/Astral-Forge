use astral_sentinel::{hub::Hub, sdk::Tape, v1::*};
use std::process::Command;

#[test]
fn local_cli_emits_a_replayable_tape_only_on_success() {
    let run = |vendor: &str| {
        Command::new(env!("CARGO_BIN_EXE_astral-profiling"))
            .args([
                "--tape",
                "pcm",
                "2026.1",
                "22",
                vendor,
                "00090672",
                "-300",
                "tests/fixtures/pcm.csv",
            ])
            .output()
            .unwrap()
    };
    let good = run("GenuineIntel");
    assert!(good.status.success());
    let tape = Tape::decode(&good.stdout).unwrap();
    let mut hub = Hub::new(8, 1 << 20).unwrap();
    assert_eq!(tape.replay(&mut hub, &Cancellation::default()), Ok(2));
    let bad = run("AuthenticAMD");
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&bad.stderr).contains("fixtures"));
}

#[test]
fn cuda_cli_emits_only_versioned_catalog_batches_and_stop() {
    let result = Command::new(env!("CARGO_BIN_EXE_astral-profiling"))
        .args([
            "nsys",
            "2026.1",
            "7",
            "1700000000000000",
            "120",
            "tests/fixtures/nsys.csv",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    let replies: Vec<_> = String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            serde_json::from_str::<Envelope<Response>>(line)
                .unwrap()
                .open()
                .unwrap()
                .unwrap()
        })
        .collect();
    assert!(matches!(
        &replies[..],
        [
            Reply::Catalog(_),
            Reply::Batch(_),
            Reply::Batch(_),
            Reply::Stopped
        ]
    ));
}
