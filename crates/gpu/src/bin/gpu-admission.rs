//! Private, hardware-free admission bridge for cost.py. The Python controller
//! holds the machine lease and keeps this process alive through child cleanup.
use astral_gpu::{Source, SOURCES};
use astral_sentinel::{
    admission::{Activity, Conditions, Governor},
    v1::{Fault, MAX_SERIES},
};
use std::{
    io::{self, BufRead, Read, Write},
    time::Instant,
};

const SESSION_US: u64 = 40_000_000;
const PERIOD_US: u64 = 1_000_000;
const CAPTURE_C: u64 = 64 << 20;

#[derive(Default)]
struct Session {
    governor: Governor,
    reference: Option<u64>,
    candidate: Option<u64>,
}

impl Session {
    fn dispatch(&mut self, now: u64, cmd: &str, c: &Conditions) -> Result<(), Fault> {
        if !c.ac
            || !c.quiet
            || !c.external_sensor_clear
            || now >= SESSION_US
            || !self.governor.revoked(now, c).is_empty()
        {
            return Err(Fault::Denied);
        }
        match cmd {
            "pnp" if self.reference.is_none() => {
                let mut budget =
                    Source::Power.budget(PERIOD_US, SESSION_US - now, MAX_SERIES as u32)?;
                budget.activities.insert(Activity::Storage);
                // Reserve the bounded C: receipt allowance once across the session.
                budget.write_bytes[0] = CAPTURE_C;
                self.reference = Some(self.governor.admit(now, budget, c)?);
            }
            _ if self.reference.is_none() => return Err(Fault::Invalid),
            "check" => {}
            "release" => {
                let id = self.candidate.take().ok_or(Fault::Invalid)?;
                if !self.governor.release(id) {
                    return Err(Fault::Failed);
                }
            }
            "done" if self.candidate.is_none() => {
                if !self
                    .governor
                    .release(self.reference.take().ok_or(Fault::Invalid)?)
                {
                    return Err(Fault::Failed);
                }
            }
            _ => {
                if self.candidate.is_some() {
                    return Err(Fault::Conflict);
                }
                let source = SOURCES
                    .into_iter()
                    .find(|s| s.name() == cmd && !matches!(s, Source::Power | Source::NvmlPower))
                    .ok_or(Fault::Invalid)?;
                let b = source.budget(PERIOD_US, SESSION_US - now, MAX_SERIES as u32)?;
                self.candidate = Some(self.governor.admit(now, b, c)?);
            }
        }
        Ok(())
    }
}

fn run() -> Result<(), Fault> {
    let start = Instant::now();
    let mut session = Session::default();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = String::new();
        input
            .by_ref()
            .take(512)
            .read_line(&mut line)
            .map_err(|_| Fault::Disconnected)?;
        if !line.ends_with('\n') {
            return Err(Fault::Disconnected);
        }
        // Local supervisor control only. No device or telemetry transport.
        let (op, ac, quiet, clear, low, storage, free): (
            String,
            bool,
            bool,
            bool,
            bool,
            bool,
            [u64; 2],
        ) = serde_json::from_str(&line).map_err(|_| Fault::Invalid)?;
        let mut c = Conditions {
            ac,
            quiet,
            external_sensor_clear: clear,
            free: Some(free),
            ..Default::default()
        };
        if storage {
            c.approved.insert(Activity::Storage);
        }
        if low {
            c.approved.insert(Activity::LowLevel);
        }
        let result = session.dispatch(start.elapsed().as_micros() as u64, &op, &c);
        writeln!(
            output,
            "{}",
            match result {
                Ok(()) => "ok".to_string(),
                Err(f) => format!("{f:?}"),
            }
        )
        .and_then(|_| output.flush())
        .map_err(|_| Fault::Disconnected)?;
        result?;
        if op == "done" {
            return Ok(());
        }
    }
}
fn main() -> Result<(), Fault> {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use astral_sentinel::admission::RESERVE;
    fn env() -> Conditions {
        Conditions {
            approved: [Activity::Storage].into(),
            ac: true,
            quiet: true,
            external_sensor_clear: true,
            free: Some([RESERVE + CAPTURE_C + 1, RESERVE + 1]),
            ..Default::default()
        }
    }
    #[test]
    fn same_governor_across_reference_and_sequential_readers() {
        let mut s = Session::default();
        let mut c = env();
        assert_eq!(s.dispatch(0, "nvml", &c), Err(Fault::Invalid));
        s.dispatch(1, "pnp", &c).unwrap();
        assert_eq!(s.dispatch(2, "nvml", &c), Err(Fault::Denied));
        c.approved.insert(Activity::LowLevel);
        s.dispatch(3, "nvml", &c).unwrap();
        assert_eq!(s.dispatch(4, "adl", &c), Err(Fault::Conflict));
        c.approved.remove(&Activity::LowLevel);
        assert_eq!(s.dispatch(5, "check", &c), Err(Fault::Denied));
        c.approved.insert(Activity::LowLevel);
        s.dispatch(6, "release", &c).unwrap();
        s.dispatch(7, "engines", &c).unwrap();
        s.dispatch(8, "release", &c).unwrap();
        s.dispatch(9, "done", &c).unwrap();
    }
    #[test]
    fn expiry_pressure_pause_and_sensor_conflict_abort() {
        let mut s = Session::default();
        s.dispatch(0, "pnp", &env()).unwrap();
        for conditions in [
            Conditions {
                quiet: false,
                ..env()
            },
            Conditions { ac: false, ..env() },
            Conditions {
                external_sensor_clear: false,
                ..env()
            },
            Conditions {
                free: Some([RESERVE + CAPTURE_C, RESERVE + 1]),
                ..env()
            },
            Conditions {
                free: Some([RESERVE + CAPTURE_C + 1, RESERVE]),
                ..env()
            },
        ] {
            assert_eq!(s.dispatch(10, "check", &conditions), Err(Fault::Denied));
        }
        assert_eq!(s.dispatch(SESSION_US, "check", &env()), Err(Fault::Denied));
    }
}
