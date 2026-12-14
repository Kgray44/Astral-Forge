//! Fixed-size synthetic microbenchmark. No hardware providers or disk traffic.
use astral_echo::{store::*, v1::*};
use astral_sentinel::{
    hub::Hub,
    sdk::{Source, Synthetic},
};
use serde_json::json;
use std::time::{Duration, Instant};

const SERIES: usize = 2048;
const FRAMES: usize = 24;
const BATCH: usize = 8;

fn main() -> Result<(), Fault> {
    let cancel = Cancellation::default();
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut source = Synthetic::new(SERIES)?;
    let catalog = source.describe()?;
    let ids: Vec<_> = catalog.metrics.iter().map(|m| m.id.clone()).collect();
    let mut frames = Vec::new();
    let mut meter = Store::memory(Policy::default())?;
    for i in 1..=FRAMES as u64 {
        let stamp = Stamp {
            boot: "fixture".into(),
            run: "scale".into(),
            mono_us: i * SECOND,
            utc_us: DAY + i * SECOND,
        };
        let samples = meter.time_provider(|| source.read(&ids, &stamp, Mode::Poll, &cancel))?;
        frames.push(Batch {
            provider: catalog.provider.clone(),
            provider_version: catalog.provider_version.clone(),
            generation: catalog.generation,
            sequence: i,
            stamp,
            gap: i == 1,
            samples,
        });
    }
    let w = Window {
        run: "scale".into(),
        from_us: 10 * SECOND,
        through_us: 12 * SECOND,
        provider: None,
        after: 0,
        limit: 8,
    };
    let size = serde_json::to_vec(&frames)
        .map_err(|_| Fault::Invalid)?
        .len();
    println!(
        "{}",
        json!({"series":SERIES,"frames":FRAMES,"batch":BATCH,"json_bytes":size,"sqlite":rusqlite::version(),"provider":meter.costs()?.provider})
    );
    for rep in 0..3 {
        for mode in [[0, 1, 2], [2, 0, 1], [1, 2, 0]][rep] {
            if Instant::now() > deadline {
                return Err(Fault::Timeout);
            }
            let mut db = Store::memory(Policy {
                codec: if mode == 1 { Codec::Plain } else { Codec::Zlib },
                ..Default::default()
            })?;
            let mut hub = Hub::new(64, 64 << 20)?;
            let mut stream = 0;
            let start = Instant::now();
            if mode == 0 {
                hub.register(catalog.clone())?;
                for b in &frames {
                    hub.ingest(b.clone())?;
                }
            } else {
                for group in frames.chunks(BATCH) {
                    stream = db.append(&catalog, group, Tier::Raw, &cancel)?;
                }
            }
            let elapsed = start.elapsed();
            let bytes = if mode == 0 {
                hub.retained().1 as u64
            } else {
                db.costs()?.database_bytes
            };
            let mut latencies = Vec::new();
            for _ in 0..5 {
                let q = Instant::now();
                let page = if mode == 0 {
                    hub.history(&w)?
                } else {
                    db.history(stream, &w, &cancel)?
                };
                latencies.push(q.elapsed().as_micros() as u64);
                assert_eq!(page.batches, frames[9..12]);
                meter
                    .time_delivery(|| serde_json::to_vec(&page))
                    .map_err(|_| Fault::Invalid)?;
            }
            let costs = db.costs()?;
            let label = ["hot hub", "plain SQLite", "zlib SQLite"][mode];
            println!(
                "{}",
                json!({"rep":rep,"mode":label,"bytes":bytes,"samples_s":(FRAMES as f64*SERIES as f64/elapsed.as_secs_f64()).round() as u64,
                "elapsed_us":elapsed.as_micros() as u64,"queries_us":latencies,"rss":costs.resident_bytes,"peak":costs.peak_resident_bytes})
            );
        }
    }
    println!("{}", json!({"serialization":meter.costs()?.frontend}));
    Ok(())
}
