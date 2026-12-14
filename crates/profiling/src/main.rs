//! Standalone native diagnostic. The standalone process is disposable, the target is not.
use astral_profiling::{imports::*, Capture};
use astral_sentinel::v1::*;
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
    sync::{mpsc, OnceLock},
    time::Duration,
};

static STOP: OnceLock<Cancellation> = OnceLock::new();

#[cfg(windows)]
unsafe extern "system" fn stop(signal: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if matches!(signal, CTRL_BREAK_EVENT | CTRL_C_EVENT) {
        if let Some(token) = STOP.get() {
            token.cancel();
            return 1;
        }
    }
    0
}

fn number<T: std::str::FromStr>(s: &str) -> Result<T, Fault> {
    s.parse().map_err(|_| Fault::Invalid)
}

fn frame(response: Response) -> Result<(), Fault> {
    let mut bytes = serde_json::to_vec(&Envelope::new(response)).map_err(|_| Fault::Failed)?;
    if bytes.len() >= MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    bytes.push(b'\n');
    io::stdout()
        .lock()
        .write_all(&bytes)
        .map_err(|_| Fault::Disconnected)
}

fn emit(capture: Capture, tape: bool) -> Result<(), Fault> {
    if tape {
        let bytes = capture.tape()?.encode()?;
        return io::stdout()
            .lock()
            .write_all(&bytes)
            .map_err(|_| Fault::Disconnected);
    }
    capture.validate()?;
    frame(Ok(Reply::Catalog(capture.catalog)))?;
    for b in capture.batches {
        frame(Ok(Reply::Batch(b)))?;
    }
    capture.outcome?;
    frame(Ok(Reply::Stopped))
}

fn load(path: &str) -> Result<Vec<u8>, Fault> {
    let f = File::open(path).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => Fault::Denied,
        io::ErrorKind::NotFound => Fault::Unavailable,
        _ => Fault::Failed,
    })?;
    let info = f.metadata().map_err(|_| Fault::Failed)?;
    if !info.is_file() || info.len() > MAX_INPUT as u64 {
        return Err(Fault::Exhausted);
    }
    let mut bytes = Vec::with_capacity(MAX_INPUT + 1);
    f.take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::Failed)?;
    Ok(bytes)
}

// The watchdog can end only this CLI. There is no vendor child, privileged lease or disk writer.
fn bounded(limit: Duration, f: impl FnOnce() -> Result<(), Fault>) -> Result<(), Fault> {
    let (tx, rx) = mpsc::channel();
    let watchdog = std::thread::Builder::new()
        .name("t6-deadline".into())
        .spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(limit) {
                std::process::exit(124);
            }
        })
        .map_err(|_| Fault::Exhausted)?;
    let result = f();
    let _ = tx.send(());
    watchdog.join().map_err(|_| Fault::Failed)?;
    result
}

#[cfg(windows)]
fn scope(s: &str) -> Result<astral_profiling::session::Scope, Fault> {
    use astral_profiling::session::Scope;
    match s {
        "process" => Ok(Scope::Process),
        "thread" => Ok(Scope::Thread),
        _ => Err(Fault::Invalid),
    }
}

#[cfg(windows)]
fn live(args: &[&str], tape: bool, cancel: &Cancellation) -> Result<(), Fault> {
    use astral_profiling::{session::*, windows::*};
    match args {
        ["sources"] if !tape => {
            for src in sources()? {
                writeln!(
                    io::stdout().lock(),
                    "{}\t{}\t{}\t{}",
                    src.id,
                    src.name,
                    src.min_interval,
                    src.max_interval
                )
                .map_err(|_| Fault::Disconnected)?;
            }
            Ok(())
        }
        ["identify", kind, id] if !tape => {
            let task = identify(scope(kind)?, number(id)?)?;
            writeln!(
                io::stdout().lock(),
                "{} {} {}",
                kind,
                task.id,
                task.creation_ticks
            )
            .map_err(|_| Fault::Disconnected)
        }
        ["observe", "self", ms, period] => live(
            &["observe", "self", "process", "-", ms, period],
            tape,
            cancel,
        ),
        ["observe", kind, id, ticks, ms, period] => {
            let plan = Plan {
                duration_us: u64::from(number::<u32>(ms)?) * 1000,
                period_us: u64::from(number::<u32>(period)?) * 1000,
            };
            plan.rows()?;
            let target = if *kind == "self" && *id == "process" && *ticks == "-" {
                identify(Scope::Process, std::process::id())?
            } else {
                Target {
                    scope: scope(kind)?,
                    id: number(id)?,
                    creation_ticks: number(ticks)?,
                }
            };
            eprintln!(
                "Observing {:?} for at most {ms} ms every {period} ms. Ctrl+C stops.",
                target.scope
            );
            let t = std::time::Instant::now();
            let capture = observe_task(target, plan, cancel)?;
            eprintln!(
                "{} reads in {} us. Outcome {:?}",
                capture.batches.len(),
                t.elapsed().as_micros(),
                capture.outcome
            );
            emit(capture, tape)
        }
        _ => Err(Fault::Invalid),
    }
}

fn run(args: &[&str], tape: bool, cancel: &Cancellation) -> Result<(), Fault> {
    match args {
        ["pcm", version, capture, vendor, signature, offset, file] => {
            let data = load(file)?;
            let source = Export {
                version,
                capture_id: number(capture)?,
                data: &data,
            };
            let cpuid = u32::from_str_radix(signature, 16).map_err(|_| Fault::Invalid)?;
            emit(pcm(source, vendor, cpuid, number(offset)?, cancel)?, tape)
        }
        ["nsys", version, capture, zero, sm, file] => {
            let data = load(file)?;
            let source = Export {
                version,
                capture_id: number(capture)?,
                data: &data,
            };
            emit(nsight(source, number(zero)?, number(sm)?, cancel)?, tape)
        }
        ["--help"] | [] => {
            eprintln!("astral-profiling [--tape]\n  sources\n  identify process|thread ID\n  observe process|thread ID CREATION_TICKS LIMIT_MS PERIOD_MS\n  observe self LIMIT_MS PERIOD_MS\n  pcm VERSION CAPTURE_ID GenuineIntel CPUID_HEX UTC_OFFSET_MIN CSV\n  nsys VERSION CAPTURE_ID ZERO_UTC_US SM CSV");
            Ok(())
        }
        #[cfg(windows)]
        _ => {
            let _qualification = (args.first() == Some(&"observe"))
                .then(astral_sentinel::admission::machine::QualificationLease::acquire)
                .transpose()?;
            live(args, tape, cancel)
        }
        #[cfg(not(windows))]
        _ => Err(Fault::Unsupported),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).take(9).collect();
    let args: Vec<_> = args.iter().map(|s| s.to_str().unwrap_or("")).collect();
    let (tape, args) = match args.as_slice() {
        ["--tape", rest @ ..] => (true, rest),
        other => (false, other),
    };
    let cancel = STOP.get_or_init(Cancellation::default);
    #[cfg(windows)]
    // SAFETY: static callback with process lifetime. Only touches an initialized atomic flag.
    if args.first() == Some(&"observe")
        && unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(stop), 1) } == 0
    {
        eprintln!("Unavailable console stop handler");
        return ExitCode::FAILURE;
    }
    let limit = match args {
        ["observe", _, _, _, ms, _] | ["observe", "self", ms, _] => {
            Duration::from_millis(ms.parse::<u64>().unwrap_or(0).min(60_000) + 1000)
        }
        _ => Duration::from_secs(3),
    };
    match bounded(limit, || run(args, tape, cancel)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            if tape {
                eprintln!("{f:?}")
            } else {
                let _ = frame(Err(f));
            }
            ExitCode::FAILURE
        }
    }
}
