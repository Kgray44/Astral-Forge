//! T6. Host-local session control. Only Sentinel v1 catalogs and batches cross the boundary.
use astral_sentinel::{sdk::Tape, v1::*};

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
    /// Reject malformed results before passing any rows to the recording sink.
    pub fn validate(&self) -> Result<(), Fault> {
        if self.batches.len() > MAX_ROWS {
            return Err(Fault::Exhausted);
        }
        let index = self.catalog.validate()?;
        let mut prev = None;
        for (i, b) in self.batches.iter().enumerate() {
            index.check(&self.catalog, b)?;
            if b.sequence != i as u64 + 1 {
                return Err(Fault::Invalid);
            }
            if let Some(previous) = prev {
                b.stamp.elapsed(previous)?;
            }
            prev = Some(&b.stamp);
        }
        if let (Some(first), Some(last)) = (self.batches.first(), self.batches.last()) {
            if last.stamp.elapsed(&first.stamp)? > MAX_DURATION_US {
                return Err(Fault::Exhausted);
            }
        } else if self.outcome.is_ok() {
            return Err(Fault::Unavailable);
        }
        Ok(())
    }

    /// A host run may contain more than one observation of the same process.
    pub fn session_id(&self) -> Result<String, Fault> {
        let stamp = &self.batches.first().ok_or(Fault::Unavailable)?.stamp;
        Ok(format!(
            "{}-{}-{}-{}",
            self.catalog.provider, stamp.run, self.catalog.generation, stamp.mono_us
        ))
    }

    /// Use the shared bounded SDK format. Replay only into an empty, separate Hub.
    pub fn tape(&self) -> Result<Tape, Fault> {
        self.outcome?;
        self.validate()?;
        let mut tape = Tape::new(&self.session_id()?, self.catalog.clone())?;
        self.record(&mut tape)?;
        Ok(tape)
    }

    /// Pass complete results to Echo. No persistence until the caller selects a sink.
    pub fn record(&self, sink: &mut impl Recording) -> Result<(), Fault> {
        self.outcome?;
        self.validate()?;
        let id = &self.session_id()?;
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
        gap: sequence == 1,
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
