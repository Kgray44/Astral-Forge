//! Private worker. Read the owned console pipe or a bounded Sentinel recording.
use astral_graphics::recording::{io_fault, line, replay, CAP, MAX_RECORD};
use astral_graphics::{analysis::Analysis, *};
#[cfg(test)]
use astral_sentinel::sdk::Tape;
use astral_sentinel::v1::*;
use serde::Serialize;
use std::{
    env,
    fs::File,
    io::{self, BufRead, BufWriter, Write},
    time::{SystemTime, UNIX_EPOCH},
};

struct Capture {
    file: BufWriter<File>,
    bytes: usize,
    run: String,
}
impl Capture {
    fn append(&mut self, event: impl Serialize) -> Result<(), Fault> {
        let mut data = serde_json::to_vec(&Envelope::new(event)).map_err(|_| Fault::Invalid)?;
        data.push(b'\n');
        if data.len() > MAX_RECORD || self.bytes + data.len() > CAP {
            return Err(Fault::Exhausted);
        }
        self.file.write_all(&data).map_err(io_fault)?;
        self.bytes += data.len();
        Ok(())
    }
}
impl Recording for Capture {
    fn record(&mut self, id: &str, cat: &Catalog, b: &Batch) -> Result<(), Fault> {
        if self.run != id || b.stamp.run != id || cat.generation != b.generation {
            return Err(Fault::Conflict);
        }
        if self.bytes == 0 {
            self.append(cat)?
        }
        self.append(b)
    }
    fn finish(&mut self, id: &str) -> Result<(), Fault> {
        if self.run != id || self.bytes == 0 {
            return Err(Fault::Unavailable);
        }
        self.file.flush().map_err(io_fault)?;
        self.file.get_ref().sync_all().map_err(io_fault)
    }
}

#[cfg(windows)]
fn now(frequency: u64) -> Result<u64, Fault> {
    let mut ticks = 0;
    // SAFETY: the writable i64 lives throughout this synchronous Win32 call.
    if unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut ticks) } == 0
        || ticks < 0
    {
        return Err(Fault::Failed);
    }
    u64::try_from(ticks as u128 * 1_000_000 / frequency as u128).map_err(|_| Fault::Invalid)
}
#[cfg(not(windows))]
fn now(_: u64) -> Result<u64, Fault> {
    Err(Fault::Unsupported)
}

fn record(
    args: &[String],
    stats: &mut Analysis,
    freq: u64,
    evidence: Verification,
) -> Result<(), Fault> {
    let [path, boot, run, pid, ticks] = args else {
        return Err(Fault::Invalid);
    };
    let mut input = io::stdin().lock();
    let header = line(&mut input, MAX_LINE)?.ok_or(Fault::Unavailable)?;
    let mut provider = PresentMon::new(
        Anchor::Task {
            boot: boot.clone(),
            id: pid.parse().map_err(|_| Fault::Invalid)?,
            creation_ticks: ticks.clone(),
        },
        &header,
        evidence,
    )?;
    let cancel = Cancellation::default();
    provider.handle(Request::Initialize, &cancel)?;
    let Reply::Catalog(cat) = provider.handle(Request::Discover, &cancel)? else {
        return Err(Fault::Failed);
    };
    let index = cat.validate()?;
    let ids = cat
        .metrics
        .iter()
        .filter(|d| d.state == Capability::Available)
        .map(|d| d.id.clone())
        .collect();
    provider.handle(
        Request::Subscribe {
            mode: Mode::Event,
            ids,
        },
        &cancel,
    )?;
    let mut capture = Capture {
        file: BufWriter::new(File::create_new(path).map_err(io_fault)?),
        bytes: 0,
        run: run.clone(),
    };
    let mut progress = 0;
    while let Some(row) = line(&mut input, MAX_LINE)? {
        let mono_us = now(freq)?;
        let utc_us = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Fault::Failed)?
            .as_micros() as u64;
        let stamp = Stamp {
            boot: boot.clone(),
            run: run.clone(),
            mono_us,
            utc_us,
        };
        provider.ingest(&row, mono_us)?;
        let Reply::Batch(batch) = provider.handle(Request::Next { stamp }, &cancel)? else {
            return Err(Fault::Failed);
        };
        index.check(&cat, &batch)?;
        stats.push(&batch)?;
        capture.record(run, &cat, &batch)?;
        if mono_us >= progress {
            eprintln!("frames={} bytes={}", batch.sequence, capture.bytes);
            progress = mono_us + 1_000_000;
        }
    }
    provider.handle(Request::Shutdown, &cancel)?;
    capture.finish(run)
}

// Private standalone functional controller only. No hardware or console access.
// In T10 the desktop Runtime owns this reservation instead.
fn watch_budget(
    seconds: u32,
    repeats: u64,
    drive: usize,
    mut input: impl BufRead,
    mut reply: impl Write,
    elapsed: impl Fn() -> u64,
) -> Result<(), Fault> {
    use astral_sentinel::admission::{Activity, Conditions, Governor};
    if !(2..=4).contains(&seconds) || !(1..=2).contains(&repeats) {
        return Err(Fault::Invalid);
    }
    let mut budget = capture_budget(seconds, drive)?;
    budget.duration_us *= repeats;
    budget.write_bytes[drive] *= repeats;
    let mut governor = Governor::default();
    let mut lease = None;
    let mut previous = 0;
    // Only a fresh First Light pass in the owning watchdog sends a pulse.
    // No benchmark, low-level, or performance qualification grant.
    while let Some(msg) = line(&mut input, 64)? {
        let free: [u64; 2] = serde_json::from_str(&msg).map_err(|_| Fault::Invalid)?;
        let conditions = Conditions {
            approved: [Activity::HighFrequency, Activity::Etw, Activity::Storage].into(),
            free: Some(free),
            ..Conditions::default()
        };
        let now = elapsed();
        if now < previous {
            return Err(Fault::Invalid);
        }
        previous = now;
        if let Some(id) = lease {
            if governor.revoked(now, &conditions).contains(&id) {
                return Err(Fault::Denied);
            }
        } else {
            lease = Some(governor.admit(now, budget.clone(), &conditions)?);
        }
        reply
            .write_all(b"ok\n")
            .and_then(|_| reply.flush())
            .map_err(io_fault)?;
    }
    if let Some(id) = lease {
        governor.release(id);
    }
    Ok(())
}

fn run() -> Result<(), Fault> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [mode, marker] = args.as_slice() {
        if mode == "pacing" {
            let report = sequence::pacing::compare(std::path::Path::new(marker))?;
            return serde_json::to_writer(io::stdout().lock(), &report).map_err(|_| Fault::Failed);
        }
    }
    if let [mode, marker, run] = args.as_slice() {
        if mode == "sequence-tape" {
            let tapes = sequence::open_sequence(std::path::Path::new(marker))?;
            let item = tapes.iter().find(|t| t.run == *run).ok_or(Fault::Invalid)?;
            return io::stdout().lock().write_all(&item.bytes).map_err(io_fault);
        }
    }
    if let [mode, seconds, repeats, drive] = args.as_slice() {
        if mode == "functional-budget" {
            let start = std::time::Instant::now();
            return watch_budget(
                seconds.parse().map_err(|_| Fault::Invalid)?,
                repeats.parse().map_err(|_| Fault::Invalid)?,
                drive.parse().map_err(|_| Fault::Invalid)?,
                io::stdin().lock(),
                io::stdout().lock(),
                || start.elapsed().as_micros() as u64,
            );
        }
    }
    let [mode, frequency, hz, rest @ ..] = args.as_slice() else {
        return Err(Fault::Invalid);
    };
    let freq = frequency.parse().map_err(|_| Fault::Invalid)?;
    let hz = if hz == "-" {
        None
    } else {
        Some(hz.parse().map_err(|_| Fault::Invalid)?)
    };
    let mut stats = Analysis::new(hz, freq)?;
    match mode.as_str() {
        "record" => record(rest, &mut stats, freq, Verification::Observed)?,
        "recorded-fixture" => record(rest, &mut stats, freq, Verification::Recorded)?,
        "replay" if rest.len() == 1 => {
            replay(&rest[0], &mut stats, None)?;
        }
        "tape" if rest.len() == 2 => {
            let bytes = replay(&rest[0], &mut stats, Some(&rest[1]))?.ok_or(Fault::Invalid)?;
            stats.finish()?;
            return io::stdout().lock().write_all(&bytes).map_err(io_fault);
        }
        _ => return Err(Fault::Invalid),
    }
    serde_json::to_writer(io::stdout().lock(), &stats.finish()?).map_err(|_| Fault::Failed)
}
fn main() {
    if let Err(fault) = run() {
        eprintln!("graphics: {fault:?}");
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn functional_reservation_cannot_renew_or_cross_either_floor() {
        use astral_sentinel::admission::RESERVE;
        let free = RESERVE + (192 << 20) + 1;
        let pulse = format!("[{free},{free}]\n");
        for (c, d) in [(free - 1, free), (free, RESERVE)] {
            let input = format!("{pulse}[{c},{d}]\n");
            let mut out = Vec::new();
            assert_eq!(
                watch_budget(2, 2, 0, input.as_bytes(), &mut out, || 0),
                Err(Fault::Denied)
            );
            assert_eq!(out, b"ok\n");
        }
        let ticks = std::cell::Cell::new(0);
        let mut out = Vec::new();
        assert_eq!(
            watch_budget(2, 2, 0, pulse.repeat(3).as_bytes(), &mut out, || {
                let t = ticks.get();
                ticks.set(t + 10_000_000);
                t
            }),
            Err(Fault::Denied)
        );
        assert_eq!(out, b"ok\nok\n");
        assert_eq!(
            watch_budget(2, 1, 1, pulse.as_bytes(), Vec::new(), || 0),
            Ok(())
        );
        assert_eq!(
            watch_budget(2, 3, 0, pulse.as_bytes(), Vec::new(), || 0),
            Err(Fault::Invalid)
        );
    }

    #[test]
    fn capture_replay_and_corruption() {
        let file = env::temp_dir().join(format!(
            "astral-graphics-{}-{}.jsonl",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = file.to_str().unwrap();
        let mut csv = include_str!("../fixtures/default.csv").lines();
        let mut source = PresentMon::new(
            Anchor::Task {
                boot: "test".into(),
                id: 42,
                creation_ticks: "123".into(),
            },
            csv.next().unwrap(),
            Verification::Synthetic,
        )
        .unwrap();
        let cancel = Cancellation::default();
        source.handle(Request::Initialize, &cancel).unwrap();
        let Reply::Catalog(cat) = source.handle(Request::Discover, &cancel).unwrap() else {
            panic!()
        };
        let ids = cat
            .metrics
            .iter()
            .filter(|d| d.state == Capability::Available)
            .map(|d| d.id.clone())
            .collect();
        source
            .handle(
                Request::Subscribe {
                    mode: Mode::Event,
                    ids,
                },
                &cancel,
            )
            .unwrap();
        let mut live = Analysis::new(None, 1_000_000).unwrap();
        let mut cap = Capture {
            run: "test".into(),
            bytes: 0,
            file: BufWriter::new(File::create_new(&file).unwrap()),
        };
        let mut hub = astral_sentinel::hub::Hub::new(32, 8 << 20).unwrap();
        hub.register(cat.clone()).unwrap();
        for (i, row) in csv.enumerate() {
            let stamp = Stamp {
                run: "test".into(),
                boot: "test".into(),
                mono_us: i as u64,
                utc_us: 1000 + i as u64,
            };
            source.ingest(row, stamp.mono_us).unwrap();
            let Reply::Batch(b) = source.handle(Request::Next { stamp }, &cancel).unwrap() else {
                panic!()
            };
            live.push(&b).unwrap();
            cap.record("test", &cat, &b).unwrap();
            hub.ingest(b).unwrap();
        }
        cap.finish("test").unwrap();
        println!("five batches and catalog: {} bytes", cap.bytes);
        assert!(cap.bytes < 65536);
        cap.bytes = CAP;
        assert_eq!(cap.append(&cat), Err(Fault::Exhausted));
        drop(cap);
        let mut stats = Analysis::new(None, 1_000_000).unwrap();
        let tape = replay(path, &mut stats, Some("test")).unwrap().unwrap();
        let mut offline = astral_sentinel::hub::Hub::new(32, 8 << 20).unwrap();
        assert_eq!(
            Tape::decode(&tape)
                .unwrap()
                .replay(&mut offline, &cancel)
                .unwrap(),
            5
        );
        assert_eq!(
            replay(
                path,
                &mut Analysis::new(None, 1_000_000).unwrap(),
                Some("wrong")
            ),
            Err(Fault::Conflict)
        );
        assert_eq!(
            serde_json::to_value(live.finish().unwrap()).unwrap(),
            serde_json::to_value(stats.finish().unwrap()).unwrap()
        );
        let mut bytes = std::fs::read(&file).unwrap();
        bytes.pop();
        std::fs::write(&file, &bytes).unwrap();
        assert_eq!(
            replay(path, &mut Analysis::new(None, 1).unwrap(), None),
            Err(Fault::Disconnected)
        );
        std::fs::remove_file(file).unwrap();
    }
}
