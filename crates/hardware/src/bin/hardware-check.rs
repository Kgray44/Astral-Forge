//! Local inspection only. Raw provider labels can contain private identifiers.
use astral_hardware::Source;
use astral_sentinel::{
    admission::Conditions, hub::Hub, runtime::Runtime, schedule::Scheduler, sdk::Tape, v1::*,
};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn stamp() -> Result<Stamp, Fault> {
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Invalid)?;
    // No durable boot identity in this one-shot process. Never join two launches.
    let token =
        SESSION.get_or_init(|| format!("check-{}-{}", std::process::id(), elapsed.as_nanos()));
    Ok(Stamp {
        boot: token.clone(),
        run: token.clone(),
        utc_us: elapsed.as_micros() as u64,
        mono_us: uptime(),
    })
}
#[cfg(windows)]
fn uptime() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() * 1000 }
}
#[cfg(not(windows))]
fn uptime() -> u64 {
    0
}

fn inspect(
    source: Source,
    details: bool,
    replay: bool,
    export_rounds: usize,
) -> Result<Option<Vec<u8>>, Fault> {
    let started = Instant::now();
    let exe = std::env::current_exe().map_err(|_| Fault::Dependency)?;
    let cancel = Cancellation::default();
    let conditions = Conditions::default();
    let p = source.id();
    let now = stamp()?;
    let mut runtime = Runtime::new(
        Hub::new(4, 32 * 1024 * 1024)?,
        Scheduler::new(4)?,
        now.clone(),
    )?;
    source.connect(
        &mut runtime,
        &now.boot,
        exe.parent().ok_or(Fault::Dependency)?,
        &conditions,
        &cancel,
    )?;
    let result = (|| {
        let cat = runtime.hub().discover(p)?.clone();
        let export = export_rounds > 0;
        let mut tape = if replay || export {
            Some(Tape::new("local", cat.clone())?)
        } else {
            None
        };
        let mut captured = Vec::new();
        for round in 0..export_rounds.max(1) {
            if round > 0 {
                std::thread::sleep(std::time::Duration::from_micros(
                    source.cadence().default_us,
                ));
            }
            let ids = cat
                .metrics
                .iter()
                .filter(|m| round == 0 || m.original_id.ends_with(".current"))
                .map(|m| m.id.clone())
                .collect();
            let time = stamp()?;
            runtime.advance(time.clone(), &conditions)?;
            let Reply::Batch(b) =
                runtime.manage(p, Request::Sample { ids, stamp: time }, &cancel)?
            else {
                return Err(Fault::Failed);
            };
            let Reply::Health(h) = runtime.manage(p, Request::Health, &cancel)? else {
                return Err(Fault::Failed);
            };
            if !export {
                println!(
                    "{} {} devices={} series={} good={} elapsed_us={} diagnostics={:?}",
                    cat.provider,
                    cat.provider_version,
                    cat.devices.len(),
                    cat.metrics.len(),
                    b.samples
                        .iter()
                        .filter(|m| m.quality == Quality::Good)
                        .count(),
                    started.elapsed().as_micros(),
                    h.diagnostics
                );
                for (m, v) in cat.metrics.iter().zip(&b.samples) {
                    if details || m.taxonomy.starts_with("cpu.temperature.") {
                        let d = cat
                            .devices
                            .iter()
                            .find(|d| d.local_id == m.device)
                            .ok_or(Fault::Invalid)?;
                        println!(
                            "  {} {} {} {:?} {:?} {} age_us={}",
                            d.label,
                            m.original_id,
                            m.name,
                            v.quality,
                            v.value,
                            m.original_unit,
                            v.age_us
                        );
                    }
                }
            }
            if let Some(tape) = &mut tape {
                tape.record("local", &cat, &b)?;
                captured.push(b);
            }
        }
        if let Some(mut tape) = tape {
            tape.finish("local")?;
            let bytes = tape.encode()?;
            let mut hub = Hub::new(captured.len() + 1, 32 * 1024 * 1024)?;
            let n = Tape::decode(&bytes)?.replay(&mut hub, &cancel)?;
            if n != captured.len()
                || captured
                    .iter()
                    .enumerate()
                    .any(|(i, b)| hub.evidence(i as u64 + 1).map(|(_, batch)| batch) != Some(b))
            {
                return Err(Fault::Invalid);
            }
            if export {
                return Ok(Some(bytes));
            }
            println!(
                "  replay ok bytes={} utc_us={}",
                bytes.len(),
                captured[0].stamp.utc_us
            );
        }
        Ok(None)
    })();
    if !runtime.shutdown().is_empty() {
        return Err(Fault::Disconnected);
    }
    result
}
/// Reattempt discovery after loss. Never launch a sensor engine or change sharing.
fn watch_cpu() -> Result<(), Fault> {
    use std::time::Duration;
    let exe = std::env::current_exe().map_err(|_| Fault::Dependency)?;
    let install = exe.parent().ok_or(Fault::Dependency)?;
    let start = Instant::now();
    let source = Source::Hwinfo;
    let p = source.id();
    let conditions = Conditions::default();
    let cancel = Cancellation::default();
    let mut runtime = Runtime::new(Hub::new(4, 32 * 1024 * 1024)?, Scheduler::new(4)?, stamp()?)?;
    let mut connected = false;
    let mut rediscover = false;
    let mut previous = String::new();
    while start.elapsed() < Duration::from_secs(60) {
        let mut attempt = || -> Result<String, Fault> {
            let now = stamp()?;
            runtime.advance(now.clone(), &conditions)?;
            if !connected {
                astral_hardware::shared_memory_available()?;
                source.connect(&mut runtime, &now.boot, install, &conditions, &cancel)?;
                connected = true;
                rediscover = false;
            }
            if rediscover {
                // Keep the same reader and its invalidated poll watermark while
                // sharing is off. Only a rediscovered catalog can restore it.
                match runtime.manage(p, Request::Discover, &cancel) {
                    Ok(Reply::Catalog(_)) => rediscover = false,
                    Err(Fault::Unavailable | Fault::Disconnected) => {
                        return Ok("HWiNFO SM2 gone. No current CPU temperature.".into());
                    }
                    Err(e) => return Err(e),
                    _ => return Err(Fault::Invalid),
                }
            }
            let cat = runtime.hub().discover(p)?;
            let mut labels = std::collections::BTreeMap::new();
            for m in &cat.metrics {
                if m.taxonomy.starts_with("cpu.temperature.") && m.original_id.ends_with(".current")
                {
                    labels.insert(m.id.clone(), format!("{} {} {}", m.device, m.name, m.unit));
                }
            }
            if labels.is_empty() {
                runtime.manage(p, Request::Discover, &cancel)?;
                return Ok("No identified CPU thermal reports".into());
            }
            let now = stamp()?;
            runtime.advance(now.clone(), &conditions)?;
            let ids = labels.keys().cloned().collect();
            let Reply::Batch(b) =
                runtime.manage(p, Request::Sample { ids, stamp: now }, &cancel)?
            else {
                return Err(Fault::Invalid);
            };
            let mut lines = vec![];
            for sample in b.samples {
                if sample.quality == Quality::Gone {
                    rediscover = true;
                    return Ok("HWiNFO SM2 gone. No current CPU temperature.".into());
                }
                if matches!(sample.quality, Quality::Failed | Quality::Denied) {
                    return Err(Fault::Disconnected);
                }
                lines.push(format!(
                    "{} {:?} {:?} age={} ms",
                    labels[&sample.id],
                    sample.quality,
                    sample.value,
                    sample.age_us / 1000
                ));
            }
            Ok(lines.join("\n"))
        };
        let status = match attempt() {
            Ok(status) => status,
            Err(e) => {
                if connected {
                    runtime.disconnect(p)?;
                    connected = false;
                }
                format!("HWiNFO SM2 {e:?}. No current CPU temperature.")
            }
        };
        if status != previous {
            println!("{}s {status}", start.elapsed().as_secs());
            previous = status;
        }
        std::thread::sleep(
            Duration::from_secs(2).min(Duration::from_secs(60).saturating_sub(start.elapsed())),
        );
    }
    if !runtime.shutdown().is_empty() {
        return Err(Fault::Disconnected);
    }
    Ok(())
}
fn main() {
    use std::io::Write;
    let args: Vec<_> = std::env::args().skip(1).collect();
    // Reject mixed modes and typos before any device can be opened.
    if args.len() == 1
        && matches!(
            args[0].as_str(),
            "--sm2-tape" | "--sm2-series" | "--platform-tape"
        )
    {
        let source = if args[0] != "--platform-tape" {
            Source::Hwinfo
        } else {
            Source::Platform
        };
        let result = inspect(
            source,
            false,
            true,
            if args[0] == "--sm2-series" { 6 } else { 1 },
        )
        .and_then(|data| {
            std::io::stdout()
                .lock()
                .write_all(&data.ok_or(Fault::Failed)?)
                .map_err(|_| Fault::Failed)
        });
        if let Err(e) = result {
            eprintln!("{e:?}");
            std::process::exit(1)
        }
        return;
    }
    if args.len() == 1 && args[0] == "--watch-cpu" {
        if let Err(e) = watch_cpu() {
            eprintln!("{e:?}");
            std::process::exit(1)
        }
        return;
    }
    if args
        .iter()
        .any(|a| !matches!(a.as_str(), "--details" | "--replay-check"))
    {
        eprintln!("Use --sm2-tape, --sm2-series, --platform-tape, --watch-cpu or [--details] [--replay-check]");
        std::process::exit(2)
    }
    let details = args.iter().any(|a| a == "--details");
    let replay = std::env::args().any(|a| a == "--replay-check");
    let mut failed = false;
    for source in [Source::Hwinfo, Source::Platform, Source::Storage] {
        if let Err(e) = inspect(source, details, replay, 0) {
            println!("{} {e:?}", source.id());
            failed |= !matches!(
                e,
                Fault::Unavailable | Fault::Denied | Fault::Unsupported | Fault::Conflict
            );
        }
    }
    println!("hardware.libre inactive (exclusive admission required)");
    if failed {
        std::process::exit(1)
    }
}
