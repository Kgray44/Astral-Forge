use astral_sentinel::{v1::*, worker::Worker};
use std::{path::Path, time::Duration};

#[test]
fn fixed_t0_workers_start_and_stop_without_discovery() {
    for path in [
        env!("CARGO_BIN_EXE_gpu-adl"),
        env!("CARGO_BIN_EXE_gpu-clients"),
        env!("CARGO_BIN_EXE_gpu-dxcore"),
        env!("CARGO_BIN_EXE_gpu-dxgi"),
        env!("CARGO_BIN_EXE_gpu-engines"),
        env!("CARGO_BIN_EXE_gpu-igcl"),
        env!("CARGO_BIN_EXE_gpu-nvapi"),
        env!("CARGO_BIN_EXE_gpu-nvml"),
        env!("CARGO_BIN_EXE_gpu-pnp"),
    ] {
        let token = Cancellation::default();
        let mut child = Worker::start(Path::new(path), Duration::from_secs(5)).unwrap();
        assert_eq!(child.handle(Request::Initialize, &token), Ok(Reply::Ready));
        let Ok(Reply::Health(h)) = child.handle(Request::Health, &token) else {
            panic!()
        };
        assert_eq!(h.diagnostics.len(), 1);
        assert_eq!(child.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
        assert!(!child.running());
    }
}
