use std::{
    io::Write,
    process::{Command, Stdio},
};
#[test]
fn local_report_uses_recorded_values_and_rejects_unknown_wire_version() {
    let run = |bytes: &[u8]| {
        let mut p = Command::new(env!("CARGO_BIN_EXE_echo-report"))
            .args(["ProcessCount", "470"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        p.stdin.take().unwrap().write_all(bytes).unwrap();
        p.wait_with_output().unwrap()
    };
    let output = run(include_bytes!(
        "../../sentinel/tests/fixtures/psapi-process-count.json"
    ));
    assert!(output.status.success());
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(v["samples"], 5);
    assert_eq!(v["p95"]["Ok"]["value"], 475.);
    assert_eq!(v["episodes"][0]["condition"], "Spike");
    let cost: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(cost["echo"]["frontend"]["calls"], 1);
    assert!(!run(br#"{"version":2,"body":{}}"#).status.success());
}
