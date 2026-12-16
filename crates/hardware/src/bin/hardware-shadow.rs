//! Read-only timing diagnostic. Neither mode opens a sensor or admits any work.
use astral_hardware::thermal::{Shadow, CPU};
use astral_sentinel::{hub::Hub, sdk::Tape, v1::*};
use std::io::{self, Read};

fn replay() -> Result<(), Fault> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX_FRAME as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::Invalid)?;
    let tape = Tape::decode(&bytes)?;
    let mut hub = Hub::new(4096, 32 * 1024 * 1024)?;
    let count = tape.replay(&mut hub, &Cancellation::default())?;
    let (catalog, first) = hub.evidence(1).ok_or(Fault::Invalid)?;
    let mut shadow = Shadow::bind(catalog.clone(), &first.stamp.run)?;
    for n in 1..=count {
        let (_, b) = hub.evidence(n as u64).ok_or(Fault::Invalid)?;
        // Historical tapes have no receipt timestamp. This is a lower bound.
        report(&mut shadow, b, None)?;
    }
    Ok(())
}

fn report(shadow: &mut Shadow, b: &Batch, live: Option<(&Health, u64)>) -> Result<(), Fault> {
    let (state, delay) = match live {
        Some((h, now)) => (shadow.delivered(b, h, now)?, Some(now - b.stamp.mono_us)),
        None => (shadow.update(b, b.stamp.mono_us)?, None),
    };
    let s = b
        .samples
        .iter()
        .find(|s| s.id == CPU)
        .ok_or(Fault::Invalid)?;
    println!(
        "{}",
        serde_json::json!({
            "sequence":b.sequence,"generation":b.generation,"gap":b.gap,
            "delivery_us":delay,"age_at_review_us":s.age_us+delay.unwrap_or(0),
            "shadow":format!("{state:?}")
        })
    );
    Ok(())
}

/// The admitted controller sends a catalog, then Batch/Health pairs using
/// GetTickCount64 for mono_us. An independent receiver ages the last tick even
/// when the acquisition process stops writing. EOF, faults and timeout all stop.
#[cfg(windows)]
fn watch() -> Result<(), Fault> {
    use astral_hardware::thermal::Timing;
    use std::io::BufRead;
    use std::sync::mpsc::{sync_channel, RecvTimeoutError};
    use std::time::{Duration, Instant};
    let (tx, rx) = sync_channel(1);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        for _ in 0..=128 {
            let mut bytes = Vec::new();
            if (&mut input)
                .take(MAX_FRAME as u64 + 1)
                .read_until(b'\n', &mut bytes)
                .is_err()
                || bytes.len() > MAX_FRAME
                || bytes.last() != Some(&b'\n')
            {
                break;
            }
            let Ok(env) = serde_json::from_slice::<Envelope<Response>>(&bytes) else {
                break;
            };
            let Ok(Ok(reply)) = env.open() else { break };
            if tx.send(reply).is_err() {
                break;
            }
        }
    });
    let clock =
        || unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() * 1000 };
    let start = Instant::now();
    let Ok(Reply::Catalog(c)) = rx.recv_timeout(Duration::from_secs(5)) else {
        return Err(Fault::Unavailable);
    };
    if !c
        .metrics
        .iter()
        .any(|m| m.id == CPU && m.verification == Verification::Observed)
    {
        return Err(Fault::Incompatible);
    }
    let mut shadow = Shadow::bind(c, "thermal-shadow")?;
    let mut pending = None;
    let mut packets = 0;
    let mut last = clock();
    while start.elapsed() < Duration::from_secs(60) {
        let response = rx.recv_timeout(Duration::from_millis(25));
        let now = clock();
        // Expire the old tick *before* processing a new arrival.
        if (packets > 0 && shadow.inspect(now) == Timing::Hold)
            || now.saturating_sub(last) >= 5_000_000
        {
            return Err(Fault::Timeout);
        }
        match response {
            Ok(Reply::Batch(b)) if pending.is_none() => {
                if b.samples.iter().filter(|s| s.id == CPU).count() != 1
                    || b.samples
                        .iter()
                        .any(|s| s.id == CPU && s.quality != Quality::Good)
                {
                    return Err(Fault::Unavailable);
                }
                pending = Some(b);
            }
            Ok(Reply::Health(h)) => {
                let b = pending.take().ok_or(Fault::Invalid)?;
                report(&mut shadow, &b, Some((&h, now)))?;
                if shadow.inspect(clock()) == Timing::Hold {
                    return Err(Fault::Unavailable);
                }
                last = now;
                packets += 1;
            }
            Ok(Reply::Stopped) if packets > 0 && pending.is_none() => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
            _ => return Err(Fault::Disconnected),
        }
    }
    Err(Fault::Timeout)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [mode] if mode == "--replay" => replay(),
        #[cfg(windows)]
        [mode] if mode == "--pipe" => watch(),
        _ => Err(Fault::Invalid),
    };
    if let Err(e) = result {
        eprintln!("Shadow hold {e:?}");
        std::process::exit(1)
    }
}
