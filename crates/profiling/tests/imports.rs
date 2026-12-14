use astral_profiling::{imports::*, Capture, MAX_ROWS};
use astral_sentinel::v1::*;

const PCM: &str = include_str!("fixtures/pcm.csv");
const GPU: &str = include_str!("fixtures/nsys.csv");

fn source(s: &str) -> Export<'_> {
    Export {
        version: "2026.1",
        capture_id: 123,
        data: s.as_bytes(),
    }
}

fn cpu(s: &str) -> Result<Capture, Fault> {
    pcm(
        source(s),
        "GenuineIntel",
        0x90672,
        -300,
        &Cancellation::default(),
    )
}

fn gpu(s: &str) -> Result<Capture, Fault> {
    nsight(source(s), 1000, 120, &Cancellation::default())
}

#[test]
fn intel_system_scope_and_dates() {
    let c = cpu(PCM).unwrap();
    let m = &c.catalog.metrics[0];
    assert_eq!(m.original_id, "System/IPC");
    assert_eq!(m.verification, Verification::Recorded);
    assert_eq!(m.class, Class::Derived);
    assert!(m.source.contains("00090672"));
    assert_eq!(c.batches.len(), 2);
    assert_eq!(c.batches[0].samples[0].value, Some(Value::Gauge(1.25)));
    assert_eq!(c.batches[0].stamp.utc_us, 1_709_269_199_500_000);
    assert_eq!(c.batches[1].stamp.mono_us, 1_000_000);
    assert_eq!(c.batches[1].samples[0].interval_us, 0);
}

#[test]
fn unsupported_cpu_ambiguous_ipc_and_invalid_time() {
    for (id, sig) in [("AuthenticAMD", 0x90672), ("GenuineIntel", 0)] {
        assert_eq!(
            pcm(source(PCM), id, sig, 0, &Cancellation::default()).unwrap_err(),
            Fault::Unsupported
        );
    }
    for (a, b) in [
        ("Core 0", "System"),
        ("System,System", "S0,S0"),
        ("IPC", "CPI"),
        ("2024-02-29", "2023-02-29"),
        ("23:59", "24:59"),
        ("2024-03-01", "2024-02-29"),
        ("1.25", "NaN"),
        ("1.25", "-1"),
        ("1.25", "inf"),
        ("1.25", "1,25"),
    ] {
        assert!(cpu(&PCM.replace(a, b)).is_err(), "{b}");
    }
}

#[test]
fn overlapping_activities_keep_raw_precision_but_no_pid_or_names() {
    let c = gpu(GPU).unwrap();
    assert_eq!(c.catalog.metrics.len(), 2);
    for (b, expected) in c.batches.iter().zip(["5901", "1300"]) {
        assert_eq!(b.stamp.utc_us, 1001);
        assert_eq!(b.stamp.mono_us, 1);
        let Some(Value::Event(e)) = &b.samples[0].value else {
            panic!()
        };
        assert_eq!(e["duration_ns"], expected);
        assert!(!e.contains_key("globalPid"));
        if expected == "1300" {
            assert_eq!(e["bytes"], "4096");
            assert_eq!(e["copyKind"], "1");
        }
    }
}

#[test]
fn mixed_scopes_bad_order_or_unknown_fields_reject_whole_file() {
    for (a, b) in [
        ("25,176", "25,177"),
        ("1,2,4", "1,3,4"),
        ("1,2,4", "2,2,4"),
        ("1500", "1100"),
        ("7012", "1111"),
        ("7012", "60000000001"),
        ("7012", "-1"),
        ("7012", "1e9"),
        ("bytes", "commandLine"),
        ("kernel", "path"),
        ("4096", ""),
        ("memcpy", "unknown"),
        ("4096", "18446744073709551615"),
    ] {
        assert!(gpu(&GPU.replace(a, b)).is_err(), "{b}");
    }
    assert!(nsight(source(GPU), MAX_SAFE_INTEGER, 120, &Cancellation::default()).is_err());
}

#[test]
fn import_size_row_limits_and_cancellation() {
    let head = GPU.lines().next().unwrap();
    let row = GPU.lines().nth(1).unwrap();
    let mut data = format!("{head}\n{}", format!("{row}\n").repeat(MAX_ROWS));
    assert_eq!(gpu(&data).unwrap().batches.len(), MAX_ROWS);
    data.push_str(row);
    assert_eq!(gpu(&data).unwrap_err(), Fault::Exhausted);
    assert_eq!(
        cpu(&"x".repeat(MAX_INPUT + 1)).unwrap_err(),
        Fault::Exhausted
    );
    let token = Cancellation::default();
    token.cancel();
    assert_eq!(
        nsight(source(GPU), 1, 120, &token).unwrap_err(),
        Fault::Cancelled
    );
    assert_eq!(
        pcm(source(PCM), "GenuineIntel", 0x90672, 0, &token).unwrap_err(),
        Fault::Cancelled
    );
    let bad = Export {
        version: "private/path",
        ..source(GPU)
    };
    assert_eq!(
        nsight(bad, 1, 120, &Cancellation::default()).unwrap_err(),
        Fault::Invalid
    );
}

struct Sink {
    rows: usize,
    finished: bool,
    fail: bool,
}

impl Recording for Sink {
    fn record(&mut self, run: &str, catalog: &Catalog, b: &Batch) -> Result<(), Fault> {
        assert!(run.contains(&b.stamp.run));
        assert_eq!(catalog.provider, b.provider);
        assert_eq!(catalog.provider_version, b.provider_version);
        assert_eq!(catalog.generation, b.generation);
        assert_eq!(b.sequence, self.rows as u64 + 1);
        let bytes = serde_json::to_vec(&Envelope::new(Reply::Batch(b.clone()))).unwrap();
        assert!(bytes.len() < MAX_FRAME);
        let decoded: Envelope<Reply> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded.open().unwrap(), Reply::Batch(b.clone()));
        if self.fail {
            return Err(Fault::Exhausted);
        }
        self.rows += 1;
        Ok(())
    }
    fn finish(&mut self, _: &str) -> Result<(), Fault> {
        self.finished = true;
        Ok(())
    }
}

#[test]
fn v1_echo_recording_stops_on_storage_error_or_incomplete_capture() {
    for mut c in [cpu(PCM).unwrap(), gpu(GPU).unwrap()] {
        let mut sink = Sink {
            rows: 0,
            finished: false,
            fail: true,
        };
        assert_eq!(c.record(&mut sink), Err(Fault::Exhausted));
        assert!(!sink.finished);
        sink.fail = false;
        c.record(&mut sink).unwrap();
        assert!(sink.finished);
        assert_eq!(sink.rows, 2);
        c.outcome = Err(Fault::Cancelled);
        assert_eq!(c.record(&mut sink), Err(Fault::Cancelled));
        assert_eq!(sink.rows, 2);
    }
}
#[test]
fn vendor_exports_roundtrip_the_shared_sdk_and_reject_corruption_before_recording() {
    use astral_sentinel::{hub::Hub, sdk::Tape};
    for mut c in [cpu(PCM).unwrap(), gpu(GPU).unwrap()] {
        let bytes = c.tape().unwrap().encode().unwrap();
        let tape = Tape::decode(&bytes).unwrap();
        let mut hub = Hub::new(10, 1024 * 1024).unwrap();
        let cancel = Cancellation::default();
        assert_eq!(tape.replay(&mut hub, &cancel), Ok(2));
        assert_eq!(hub.evidence(2).unwrap().1, &c.batches[1]);
        assert_eq!(tape.replay(&mut hub, &cancel), Err(Fault::Conflict));
        c.batches[1].generation += 1;
        let mut sink = Sink {
            rows: 0,
            finished: false,
            fail: false,
        };
        assert_eq!(c.record(&mut sink), Err(Fault::Incompatible));
        assert_eq!(sink.rows, 0);
    }
}
