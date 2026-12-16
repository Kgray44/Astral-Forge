//! Local diagnostic entry point. Summary only unless --events is supplied.
#[cfg(windows)]
mod verify;
use astral_etw::*;
use astral_sentinel::{
    admission::{Activity, Conditions, Governor},
    sdk::Tape,
    v1::*,
};
use std::{
    process::ExitCode,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
fn ctrl_c(cancel: &Cancellation) -> Result<(), Fault> {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::Console::*;
    static TOKEN: OnceLock<Cancellation> = OnceLock::new();
    unsafe extern "system" fn signal(kind: u32) -> i32 {
        if matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            if let Some(token) = TOKEN.get() {
                token.cancel();
            }
            1
        } else {
            0
        }
    }
    TOKEN.set(cancel.clone()).map_err(|_| Fault::Conflict)?;
    // A redirected worker may have no attached console.
    if unsafe { SetConsoleCtrlHandler(Some(signal), 1) } == 0 && unsafe { GetConsoleCP() } != 0 {
        return Err(Fault::Failed);
    }
    Ok(())
}
#[cfg(windows)]
fn diagnostics_plan(
    profiles: &[Profile],
    verification: bool,
    mode: verify::Mode,
) -> Result<(), Fault> {
    let supervised = mode.supervised();
    let route = mode.route(profiles, verification)?;
    let cancel = Cancellation::default();
    ctrl_c(&cancel)?;
    if supervised {
        verify::barrier(0, &cancel, 128)?;
    }
    let result = run_plan(profiles, verification, mode, route, &cancel);
    if supervised {
        // Keep the outer guard until the observer has closed its reader.
        verify::barrier(255, &Cancellation::default(), 5)?;
    }
    result
}

#[cfg(windows)]
fn run_plan(
    profiles: &[Profile],
    verification: bool,
    mode: verify::Mode,
    route: Option<diagnostic::ApprovalRoute>,
    cancel: &Cancellation,
) -> Result<(), Fault> {
    let supervised = mode.supervised();
    let full = mode == verify::Mode::FullFaultsOnce;
    if mode.route(profiles, verification)? != route {
        return Err(Fault::Denied);
    }
    let mut governor = Governor::default();
    let origin = Instant::now();
    let mut complete = true;
    let mut batch = if route.is_none() {
        Some(diagnostic::ServiceBatch::review(profiles, cancel)?)
    } else {
        None
    };
    for (i, &profile) in profiles.iter().enumerate() {
        let index = (i + 1) as u8;
        cancel.check()?;
        if supervised && i > 0 {
            // Settle only before a new prompt, with no elevated worker waiting.
            let left = std::time::Duration::from_secs(180).saturating_sub(origin.elapsed());
            verify::barrier(100 + index, cancel, left.as_secs().min(10))?;
        }
        if origin.elapsed() > std::time::Duration::from_secs(180) {
            return Err(Fault::Timeout);
        }
        if verification && permissions(profile).elevated != Some(false) {
            return Err(Fault::Denied);
        }
        let mut stimulus = None;
        let mut lease = None;
        let mut conditions = Conditions::default();
        diagnostic::authorize(&mut conditions);
        eprintln!("Requesting a single {profile:?} trace of up to 2 s. Ctrl+C cancels.");
        if verification {
            eprintln!(
                "Verification enabled. A single local functional probe will run after activation."
            );
        }
        let attempted_at = Instant::now();
        let admit = |config: Config| {
            if supervised {
                verify::barrier(index, cancel, 3)?;
            }
            let mut budget = config.budget()?;
            if origin.elapsed() > std::time::Duration::from_secs(180) {
                return Err(Fault::Timeout);
            }
            if verification {
                verify::budget(profile, &mut budget, &mut conditions)?;
            }
            lease =
                Some(governor.admit(origin.elapsed().as_micros() as u64, budget, &conditions)?);
            Ok(())
        };
        let ready = || {
            if verification {
                if supervised {
                    eprintln!("T5 active {index}");
                }
                let result = verify::trigger(profile, cancel);
                stimulus = Some(result.is_ok());
                result?;
            }
            Ok(())
        };
        let result = match (&mut batch, route) {
            (Some(b), None) => b.request(profile, cancel, admit, ready),
            (None, Some(diagnostic::ApprovalRoute::WindowsOnce)) if full => {
                diagnostic::request_full_faults(cancel, admit, ready)
            }
            (None, Some(approval)) => {
                diagnostic::request_with_route(profile, approval, cancel, admit, ready)
            }
            _ => return Err(Fault::Invalid),
        };
        if supervised {
            eprintln!("T5 end {index}");
        }
        if let Some(id) = lease {
            governor.release(id);
        }
        let report = result.map_err(|failure| {
            println!("{}", serde_json::json!({
                "profile":profile, "outcome":"NoReport", "failure":failure, "probe_completed":stimulus,
                "attempt_ms":attempted_at.elapsed().as_millis()
            }));
            failure.fault
        })?;
        println!(
            "{}",
            serde_json::json!({"outcome":report.outcome(),"report":report,"probe_completed":stimulus,
                "attempt_ms":attempted_at.elapsed().as_millis()})
        );
        let outcome = report.outcome();
        if outcome != "Observed" {
            complete = false;
        }
        eprintln!("{profile:?} · {outcome}");
        if !matches!(outcome, "Observed" | "MissingEvents" | "Incomplete")
            || stimulus == Some(false)
        {
            return Err(report.fault.unwrap_or(Fault::Failed));
        }
    }
    if complete {
        Ok(())
    } else {
        Err(Fault::Unavailable)
    }
}
fn run() -> Result<(), Fault> {
    let mut args = std::env::args().skip(1);
    let verb = args.next().unwrap_or_default();
    #[cfg(windows)]
    let _qualification = matches!(
        verb.as_str(),
        "capture" | "elevated" | "verify" | "verify-nine" | "--idle"
    )
    .then(astral_sentinel::admission::machine::QualificationLease::acquire)
    .transpose()?;
    #[cfg(windows)]
    if verb == "verify-nine" {
        let (mode, profiles) = verify::plan(args)?;
        return diagnostics_plan(&profiles, true, mode);
    }
    if verb == "--idle" && args.next().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        return Ok(());
    }
    if verb.is_empty() || verb == "--help" {
        println!("astral-etw discover PROFILE | permissions PROFILE | elevated PROFILE | verify PROFILE | verify-nine [--supervised [--service] [--only PROFILE ...]] | verify-nine --supervised --windows-once [--full-faults] --only Faults | capture PROFILE MS [--rolling US] [--events | --tape]\n{PROFILES:?}");
        return Ok(());
    }
    let profile = args
        .next()
        .and_then(|name| {
            PROFILES
                .into_iter()
                .find(|p| format!("{p:?}").eq_ignore_ascii_case(&name))
        })
        .ok_or(Fault::Invalid)?;
    if verb == "discover" && args.next().is_none() {
        println!(
            "{}",
            serde_json::json!({"profile":profile,"system_logger":profile.system(),"discovery":discover(profile)})
        );
        return Ok(());
    }
    if verb == "permissions" && args.next().is_none() {
        println!(
            "{}",
            serde_json::to_string(&permissions(profile)).map_err(|_| Fault::Failed)?
        );
        return Ok(());
    }
    #[cfg(windows)]
    if matches!(verb.as_str(), "elevated" | "verify") && args.next().is_none() {
        return diagnostics_plan(&[profile], verb == "verify", verify::Mode::Standard);
    }
    if verb != "capture" {
        return Err(Fault::Invalid);
    }
    let mut c = Config {
        profile,
        duration_ms: args
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or(Fault::Invalid)?,
        ..Config::default()
    };
    let mut events = false;
    let mut record = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--events" if !events && !record => events = true,
            "--tape" if !events && !record => record = true,
            "--rolling" if c.rolling_threshold_us.is_none() => {
                c.rolling_threshold_us = Some(
                    args.next()
                        .and_then(|s| s.parse().ok())
                        .ok_or(Fault::Invalid)?,
                )
            }
            _ => return Err(Fault::Invalid),
        }
    }
    let token = Cancellation::default();
    #[cfg(windows)]
    ctrl_c(&token)?;
    let origin = Instant::now();
    let utc = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as u64
    };
    // A CLI run has no shared boot resolver. Isolate it from every other run.
    let first = utc();
    let clock = move || Stamp {
        boot: format!("isolated-{first}"),
        run: format!("cli-{first}"),
        mono_us: origin.elapsed().as_micros() as u64,
        utc_us: utc(),
    };
    let mut governor = Governor::default();
    let conditions = Conditions {
        approved: [Activity::Etw, Activity::HighFrequency].into(),
        visible_stop: true,
        watchdog: true,
        ..Default::default()
    };
    let (mut p, budget) = Diagnostics::for_session(c, clock, &conditions)?;
    let lease = governor.admit(clock().mono_us, budget, &conditions)?;
    p.handle(Request::Initialize, &token)?;
    eprintln!(
        "Collecting {:?} for at most {} ms. Ctrl+C cancels.",
        profile, c.duration_ms
    );
    let result = p.handle(
        Request::Subscribe {
            mode: Mode::Event,
            ids: vec![EVENT.into()],
        },
        &token,
    );
    // Subscribe is synchronous. Native handles and the watchdog have been
    // closed or a cleanup fault has been recorded before releasing the lease.
    governor.release(lease);
    if let Err(fault) = result {
        eprintln!(
            "{}",
            serde_json::json!({"profile":profile,"health":p.health()})
        );
        p.handle(Request::Shutdown, &token)?;
        return Err(fault);
    }
    if !record {
        println!(
            "{}",
            serde_json::json!({"config":c,"summary":p.summary(),"discovery":p.discovery(),"health":p.health()})
        );
    }
    let Reply::Catalog(catalog) = p.handle(Request::Discover, &token)? else {
        return Err(Fault::Failed);
    };
    let index = catalog.validate()?;
    let mut tape = if record {
        Some(Tape::new("t5", catalog.clone())?)
    } else {
        None
    };
    if events {
        println!(
            "{}",
            serde_json::to_string(&Envelope::new(&catalog)).map_err(|_| Fault::Failed)?
        );
    }
    while let Reply::Batch(batch) = p.handle(Request::Next { stamp: clock() }, &token)? {
        index.check(&catalog, &batch)?;
        if let Some(t) = &mut tape {
            t.record("t5", &catalog, &batch)?;
        }
        if events {
            println!(
                "{}",
                serde_json::to_string(&Envelope::new(batch)).map_err(|_| Fault::Failed)?
            );
        }
    }
    p.handle(Request::Shutdown, &token)?;
    if let Some(mut t) = tape {
        use std::io::Write;
        t.finish("t5")?;
        std::io::stdout()
            .write_all(&t.encode()?)
            .map_err(|_| Fault::Failed)?;
    }
    Ok(())
}
fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(code) = diagnostic::worker_exit(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return ExitCode::from(code);
    }
    if let Err(e) = run() {
        eprintln!("ETW diagnostic ended: {e:?}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
