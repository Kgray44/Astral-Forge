//! Runs under ../sentinel/examples/overhead.ps1 from the profiling crate.
//! A sleeping process observes only itself. No persistent state or stress workload.
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> Result<(), astral_sentinel::v1::Fault> {
    #[cfg(windows)]
    let _qualification = astral_sentinel::admission::machine::QualificationLease::acquire()?;
    use astral_profiling::{
        session::{Plan, Scope},
        windows::{identify, observe_task},
    };
    use astral_sentinel::{
        hub::Hub,
        sdk::Tape,
        v1::{Cancellation, Fault},
    };
    use std::{
        io::Write,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::{
        Threading::{GetCurrentProcess, GetProcessHandleCount},
        WindowsProgramming::QueryProcessCycleTime,
    };

    fn snapshot() -> Result<(u64, u32), Fault> {
        let mut cycles = 0;
        let mut handles = 0;
        // SAFETY: current process pseudo handle, each output points to one local variable.
        unsafe {
            if GetProcessHandleCount(GetCurrentProcess(), &mut handles) == 0
                || QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) == 0
            {
                return Err(Fault::Failed);
            }
        }
        Ok((cycles, handles))
    }

    let mode = std::env::args().nth(1).ok_or(Fault::Invalid)?;
    let token = Cancellation::default();
    let (start_cycles, start_handles) = snapshot()?;
    let start = Instant::now();
    let capture = match mode.as_str() {
        "--idle" => {
            std::thread::sleep(Duration::from_secs(4));
            None
        }
        "--sample" => {
            let target = identify(Scope::Process, std::process::id())?;
            let capture = observe_task(
                target,
                Plan {
                    duration_us: 5_000_000,
                    period_us: 1_000_000,
                },
                &token,
            )?;
            capture.outcome?;
            Some(capture)
        }
        _ => return Err(Fault::Invalid),
    };
    let elapsed = start.elapsed().as_micros();
    let (cycles, handles) = snapshot()?;
    let delta = cycles.checked_sub(start_cycles).ok_or(Fault::Invalid)?;
    let added = i64::from(handles) - i64::from(start_handles);
    eprintln!("window_us={elapsed} process_cycles={delta} handle_change={added}");
    if let Some(capture) = capture {
        let bytes = capture.tape()?.encode()?;
        let mut hub = Hub::new(8, 1 << 20)?;
        let replayed = Tape::decode(&bytes)?.replay(&mut hub, &token)?;
        if replayed != 5 || capture.batches.iter().skip(1).any(|b| b.gap) {
            return Err(Fault::Failed);
        }
        eprintln!("replayed={replayed} tape_bytes={}", bytes.len());
        std::io::stdout()
            .write_all(&bytes)
            .map_err(|_| Fault::Failed)?;
    }
    Ok(())
}
