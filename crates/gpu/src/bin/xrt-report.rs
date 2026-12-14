//! Pipe a freshly acquired report into this tool. Writes a redacted, isolated
//! Sentinel recording to stdout. Timestamp is receipt, not inference execution.
use astral_gpu::xrt;
use astral_sentinel::{
    schedule::{Clock, SystemClock},
    v1::Fault,
};
use std::io::{self, Read, Write};
fn main() -> Result<(), Fault> {
    let clock = SystemClock::new("capture".into(), "report".into());
    let mut buf = Vec::new();
    io::stdin()
        .take(xrt::MAX_REPORT as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| Fault::Disconnected)?;
    let tape = xrt::import(
        std::str::from_utf8(&buf).map_err(|_| Fault::Invalid)?,
        clock.now()?,
    )?;
    io::stdout()
        .write_all(&tape.encode()?)
        .map_err(|_| Fault::Disconnected)
}
