//! T6. Host-local session control. Only Sentinel v1 catalogs and batches cross the boundary.
use astral_sentinel::v1::*;

pub mod imports;
pub mod session;
#[cfg(windows)]
pub mod windows;

pub const MAX_ROWS: usize = 256;
pub const MAX_DURATION_US: u64 = 60_000_000;

/// One bounded result, including partial observations when a session was interrupted.
/// Keep the outcome alongside the benchmark. A failed session is never a completed run.
#[derive(Debug)]
pub struct Capture {
    pub catalog: Catalog,
    pub batches: Vec<Batch>,
    pub outcome: Result<(), Fault>,
}

impl Capture {
    /// Pass complete results to Echo. No persistence until the caller selects a sink.
    pub fn record(&self, sink: &mut impl Recording) -> Result<(), Fault> {
        self.outcome?;
        let id = &self.batches.first().ok_or(Fault::Unavailable)?.stamp.run;
        for batch in &self.batches {
            sink.record(id, &self.catalog, batch)?;
        }
        sink.finish(id)
    }
}

fn batch(c: &Catalog, sequence: u64, stamp: Stamp, samples: Vec<Sample>) -> Batch {
    Batch {
        provider: c.provider.clone(),
        provider_version: c.provider_version.clone(),
        generation: c.generation,
        sequence,
        stamp,
        gap: false,
        samples,
    }
}

fn sample(id: &str, value: Value, interval_us: u64) -> Sample {
    Sample {
        id: id.into(),
        quality: Quality::Good,
        value: Some(value),
        age_us: 0,
        interval_us,
        uncertainty: None,
    }
}
