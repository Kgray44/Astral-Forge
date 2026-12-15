//! Bounded local inspection. Only summary is suitable for a sanitized receipt.
use astral_sentinel::v1::*;
use astral_sentinel::worker::{serve, Worker};
use astral_sentinel::{
    admission::{Activity, Budget, Conditions},
    hub::Hub,
    runtime::Runtime,
    schedule::Scheduler,
};
use astral_windows::{
    explore,
    policy::{manifest, policy},
    WindowsProvider, GROUPS,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{ProcessStatus::*, Threading::*},
};

fn resources() -> Option<(u64, usize)> {
    let [mut a, mut b, mut k, mut u] = [FILETIME::default(); 4];
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    unsafe {
        let h = GetCurrentProcess();
        if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u) == 0
            || K32GetProcessMemoryInfo(h, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) == 0
        {
            return None;
        }
    }
    Some(((ticks(k) + ticks(u)) / 10, m.PeakWorkingSetSize))
}
fn utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64
}
fn rotation_args(group: &str, args: &[String]) -> Result<WindowsProvider, Fault> {
    let [mode, boot, after, skip] = args else {
        return Err(Fault::Invalid);
    };
    if mode != "rotate"
        || !matches!(group, "process" | "thread")
        || !boot
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || [after, skip]
            .iter()
            .any(|s| s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(Fault::Invalid);
    }
    WindowsProvider::production(group, boot)?.rotate_tasks(
        after.parse().map_err(|_| Fault::Invalid)?,
        skip.parse().map_err(|_| Fault::Invalid)?,
    )
}

#[cfg(test)]
#[test]
fn fixed_task_worker_arguments_are_bounded() {
    let mut args = ["rotate", "phase1.1", "4294967295", "512"].map(str::to_owned);
    assert!(rotation_args("process", &args).is_ok());
    assert!(rotation_args("thread", &args).is_ok());
    assert!(rotation_args("gpu", &args).is_err());
    assert!(rotation_args("thread", &args[..3]).is_err());
    for (index, invalid) in [
        (0, "capture"),
        (1, "x/y"),
        (2, "4294967296"),
        (2, "-1"),
        (3, "1"),
        (3, "65536"),
    ] {
        let original = std::mem::replace(&mut args[index], invalid.into());
        assert!(rotation_args("thread", &args).is_err());
        args[index] = original;
    }
}

fn main() -> Result<(), Fault> {
    let image = env::current_exe().map_err(|_| Fault::Dependency)?;
    if let Some(group) = image
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("astral-windows-"))
        .and_then(|s| s.strip_suffix(".exe"))
    {
        if env::args_os().len() != 1 {
            let args = env::args_os()
                .skip(1)
                .take(5)
                .map(|s| s.into_string().map_err(|_| Fault::Invalid))
                .collect::<Result<Vec<_>, _>>()?;
            return serve(rotation_args(group, &args)?);
        }
        let boot = env::var("ASTRAL_WINDOWS_BOOT").map_err(|_| Fault::Invalid)?;
        return serve(WindowsProvider::production(group, &boot)?);
    }
    let mut args = env::args().skip(1);
    let action = args.next().unwrap_or_default();
    if action.is_empty() || action == "serve" {
        let group = args
            .next()
            .or_else(|| env::var("ASTRAL_WINDOWS_GROUP").ok())
            .ok_or(Fault::Invalid)?;
        let boot = args
            .next()
            .or_else(|| env::var("ASTRAL_WINDOWS_BOOT").ok())
            .ok_or(Fault::Invalid)?;
        let mut leaf = if env::var("ASTRAL_WINDOWS_DIAGNOSTIC").as_ref() == Ok(&boot) {
            WindowsProvider::new(&group, &boot)?
        } else {
            WindowsProvider::production(&group, &boot)?
        };
        if let Ok(s) = env::var("ASTRAL_WINDOWS_PID") {
            leaf = leaf.for_pid(s.parse().map_err(|_| Fault::Invalid)?);
        }
        return serve(leaf);
    }
    if action == "manifest" {
        println!(
            "{}",
            serde_json::to_string_pretty(&manifest()).map_err(|_| Fault::Invalid)?
        );
        return Ok(());
    }
    let cancel = Cancellation::default();
    if action == "explore" {
        println!("{}", explore(&cancel)?);
        return Ok(());
    }
    let group = args.next().unwrap_or_default();
    let production = matches!(action.as_str(), "catalog" | "baseline");
    if !GROUPS.contains(&group.as_str())
        || (!production && !matches!(action.as_str(), "summary" | "capture"))
    {
        eprintln!(
            "catalog|baseline GROUP, manifest, summary|capture GROUP [samples [period_ms [pid]]] or explore. Groups: {GROUPS:?}"
        );
        return Err(Fault::Invalid);
    }
    let policy = policy(&group)?;
    if production && args.len() != 0 {
        return Err(Fault::Invalid);
    }
    let number = |s: String| s.parse::<u32>().map_err(|_| Fault::Invalid);
    let n = args.next().map(number).transpose()?.unwrap_or(1);
    let ms = args.next().map(number).transpose()?;
    let pid = args.next().map(number).transpose()?;
    if !(1..=60).contains(&n) || args.next().is_some() {
        return Err(Fault::Invalid);
    }
    let run = format!("inspection-{}-{}", std::process::id(), utc());
    // No durable boot assertion across CLI invocations. The host supplies its
    // own shared boot epoch to the worker in integrated sessions.
    let capture = production || action == "capture";
    let start = Instant::now();
    let init = resources();
    let provider = format!("windows.{group}");
    let conditions = Conditions::default();
    let mut host = None;
    let mut leaf = WindowsProvider::new(&group, &run)?;
    if let Some(id) = pid {
        leaf = leaf.for_pid(id)
    }
    let c = if capture {
        // T0 starts a fixed leaf without arguments. The single-purpose CLI sets
        // its private child environment once, before starting any threads.
        env::set_var("ASTRAL_WINDOWS_GROUP", &group);
        env::set_var("ASTRAL_WINDOWS_BOOT", &run);
        env::remove_var("ASTRAL_WINDOWS_PID");
        if production {
            env::remove_var("ASTRAL_WINDOWS_DIAGNOSTIC");
        } else {
            env::set_var("ASTRAL_WINDOWS_DIAGNOSTIC", &run);
        }
        if let Some(id) = pid {
            env::set_var("ASTRAL_WINDOWS_PID", id.to_string())
        }
        let worker = Worker::start(
            &env::current_exe().map_err(|_| Fault::Dependency)?,
            Duration::from_secs(15),
        )?;
        let mut runtime = Runtime::new(
            Hub::new(2, 32 * 1024 * 1024)?,
            Scheduler::new(1)?,
            Stamp {
                run: run.clone(),
                boot: run.clone(),
                mono_us: 0,
                utc_us: utc(),
            },
        )?;
        runtime.connect(
            &provider,
            worker,
            if production {
                policy.budget()
            } else {
                Budget {
                    activities: [Activity::Background].into(),
                    duration_us: 180_000_000,
                    period_us: 1_000_000,
                    series: MAX_SERIES as u32,
                    write_bytes: [0; 2],
                    exclusive: vec![format!("pdh.{provider}")],
                }
            },
            &conditions,
            &cancel,
        )?;
        let c = runtime.hub().discover(&provider)?.clone();
        host = Some(runtime);
        c
    } else {
        leaf.handle(Request::Initialize, &cancel)?;
        let Reply::Catalog(c) = leaf.handle(Request::Discover, &cancel)? else {
            return Err(Fault::Failed);
        };
        c
    };
    let discover_us = start.elapsed().as_micros();
    let initial = resources();
    let ids: Vec<_> = match action.as_str() {
        "catalog" => vec![],
        "baseline" => policy.baseline(&c)?,
        _ => c.metrics.iter().map(|d| d.id.clone()).collect(),
    };
    let cadence = c.metrics.first().map(|d| d.cadence);
    let period = ms
        .map(|m| u64::from(m) * 1000)
        .unwrap_or_else(|| cadence.map_or(1_000_000, |a| a.default_us));
    if cadence.is_some_and(|a| period < a.min_us || period > a.max_us)
        || period.saturating_mul((n - 1).into()) > 120_000_000
    {
        return Err(Fault::Invalid);
    }
    let index = c.validate()?;
    let output = |r: Reply| -> Result<(), Fault> {
        let data = if production {
            serde_json::to_string(&Envelope::new(Ok::<_, Fault>(r)))
        } else {
            serde_json::to_string(&Envelope::new(r))
        }
        .map_err(|_| Fault::Invalid)?;
        if data.len() > MAX_FRAME {
            return Err(Fault::Exhausted);
        }
        println!("{data}");
        Ok(())
    };
    if capture {
        output(Reply::Catalog(c.clone()))?
    }
    let mut quality = BTreeMap::new();
    let mut durations = Vec::new();
    let timer = Instant::now();
    if !ids.is_empty() {
        for i in 0..n {
            if i > 0 {
                std::thread::sleep(Duration::from_micros(period))
            }
            let stamp = Stamp {
                run: run.clone(),
                boot: run.clone(),
                mono_us: start.elapsed().as_micros() as u64,
                utc_us: utc(),
            };
            let t = Instant::now();
            let request = Request::Sample {
                ids: ids.clone(),
                stamp: stamp.clone(),
            };
            let response = if let Some(runtime) = host.as_mut() {
                if !runtime.advance(stamp, &conditions)?.is_empty() {
                    return Err(Fault::Timeout);
                }
                runtime.manage(&provider, request, &cancel)
            } else {
                leaf.handle(request, &cancel)
            };
            let Reply::Batch(b) = response? else {
                return Err(Fault::Failed);
            };
            durations.push(t.elapsed().as_micros());
            index.check(&c, &b)?;
            quality.clear();
            for sample in &b.samples {
                *quality
                    .entry(format!("{:?}", sample.quality))
                    .or_insert(0u32) += 1
            }
            if capture {
                output(Reply::Batch(b))?
            }
        }
    }
    let elapsed = timer.elapsed().as_micros();
    let end = resources();
    let response = if let Some(runtime) = host.as_mut() {
        let r = runtime.manage(&provider, Request::Health, &cancel);
        runtime.disconnect(&provider)?;
        r
    } else {
        let r = leaf.handle(Request::Health, &cancel);
        leaf.handle(Request::Shutdown, &cancel)?;
        r
    };
    let Reply::Health(health) = response? else {
        return Err(Fault::Failed);
    };
    if capture {
        output(Reply::Health(health))?
    } else {
        println!(
            "{}",
            json!({"provider":c.provider,"devices":c.devices.len(),"metrics":ids.len(),
          "final_quality":quality,"diagnostics":health.diagnostics,"discovery_us":discover_us,
          "discovery_cpu_us":initial.zip(init).map(|(b,a)|b.0-a.0),"sample_us":durations,
          "elapsed_us":elapsed,"cpu_us":end.zip(initial).map(|(b,a)|b.0-a.0),
          "peak_working_set_bytes":end.map(|a|a.1)})
        )
    }
    Ok(())
}
