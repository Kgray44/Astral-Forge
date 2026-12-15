use super::{profile_inventory, recorded_tape};
use astral_profiling::{
    imports::{nsight, pcm, Export},
    windows::Source,
    Capture,
};
use astral_sentinel::v1::{Cancellation, Envelope, Fault, Reply, Response};

#[test]
fn timer_is_a_profile_source_without_implying_hardware_counter_access() {
    let timer = Source {
        id: 0,
        name: "Timer".into(),
        min_interval: 1221,
        max_interval: 1_000_000,
    };
    assert_eq!(
        profile_inventory(Ok(vec![timer])),
        "Windows profile sources · 1"
    );
    assert!(profile_inventory(Err(Fault::Denied)).contains("Denied"));
}

fn windows_recording() -> Capture {
    let frames = include_str!("../../../../crates/profiling/tests/fixtures/windows.jsonl");
    let mut replies = frames.lines().map(|line| {
        let response: Envelope<Response> = serde_json::from_str(line).unwrap();
        response.open().unwrap().unwrap()
    });
    let Some(Reply::Catalog(catalog)) = replies.next() else {
        panic!("missing task catalog")
    };
    let mut batches = Vec::new();
    loop {
        match replies.next() {
            Some(Reply::Batch(batch)) => batches.push(batch),
            Some(Reply::Stopped) => break,
            _ => panic!("incomplete task observation"),
        }
    }
    assert!(replies.next().is_none());
    Capture {
        catalog,
        batches,
        outcome: Ok(()),
    }
}

// The existing Windows replay job selects public_recordings by name. Reuse its
// in-memory Echo and Explorer assertions without opening a task or vendor tool.
#[test]
#[ignore = "Requires Node 24 and the public T6 fixtures"]
fn public_recordings_profiling() {
    let cancel = Cancellation::default();
    let intel = Export {
        version: "2026.1",
        capture_id: 1,
        data: include_bytes!("../../../../crates/profiling/tests/fixtures/pcm.csv"),
    };
    let cuda = Export {
        version: "2026.1",
        capture_id: 2,
        data: include_bytes!("../../../../crates/profiling/tests/fixtures/nsys.csv"),
    };
    let ipc = pcm(intel, "GenuineIntel", 0x90672, -300, &cancel).unwrap();
    let events = nsight(cuda, 1_700_000_000_000_000, 120, &cancel).unwrap();
    for (label, capture, rows) in [
        ("recorded Windows process cycles", windows_recording(), 5),
        ("synthetic Intel PCM", ipc, 2),
        ("synthetic CUDA activities", events, 2),
    ] {
        assert_eq!(capture.batches.len(), rows);
        let bytes = capture.tape().unwrap().encode().unwrap();
        recorded_tape(&bytes, false);
        eprintln!("T6 replay passed · {label} · {rows} batches");
    }
}
