//! Synthetic discovery fanout. Catalog, subscription and history limits stay independent.
use astral_echo::store::{Policy, Store, Tier};
use astral_qualification::{fixture, stamp};
use astral_sentinel::{
    admission::{Budget, Conditions},
    hub::Hub,
    runtime::Runtime,
    schedule::Scheduler,
    sdk::Session,
    v1::*,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    time::{Duration, Instant},
};

const TIERS: [usize; 5] = [8192, 20000, 32768, 65536, 100000];
const LANES: usize = 64;

#[derive(Default)]
struct Wire {
    bytes: usize,
    encode_us: u64,
    ack_us: u64,
    frames: usize,
}
fn micros(start: Instant) -> u64 {
    start.elapsed().as_micros() as u64
}

impl Wire {
    fn send(&mut self, encode: impl FnOnce() -> serde_json::Result<Vec<u8>>) -> Result<(), Fault> {
        let t = Instant::now();
        let mut line = encode().map_err(|_| Fault::Invalid)?;
        self.encode_us += micros(t);
        line.push(b'\n');
        if line.len() > MAX_FRAME || self.bytes + line.len() > 64 << 20 {
            return Err(Fault::Exhausted);
        }
        self.bytes += line.len();
        self.frames += 1;
        let t = Instant::now();
        let mut out = std::io::stdout().lock();
        out.write_all(&line)
            .and_then(|_| out.flush())
            .map_err(|_| Fault::Disconnected)?;
        let mut ack = [0u8; 1];
        let mut input = std::io::stdin().lock();
        input
            .read_exact(&mut ack)
            .map_err(|_| Fault::Disconnected)?;
        self.ack_us += micros(t);
        if ack[0] != b'r' {
            return Err(Fault::Invalid);
        }
        input
            .read_exact(&mut ack)
            .map_err(|_| Fault::Disconnected)?;
        if ack[0] != b'd' {
            return Err(Fault::Invalid);
        }
        Ok(())
    }
    fn stats(&self) -> serde_json::Value {
        json!({"bytes":self.bytes,"frames":self.frames,"encode_us":self.encode_us,"pipe_ack_us":self.ack_us})
    }
}

fn run(total: usize) -> Result<(), Fault> {
    let deadline = Instant::now() + Duration::from_secs(100);
    let cancel = Cancellation::default();
    let conditions = Conditions::default();
    let mut rt = Runtime::new(Hub::new(64, 64 << 20)?, Scheduler::new(32)?, stamp(0))?;
    let mut db = Store::memory(Policy {
        mib: 32,
        ..Default::default()
    })?;
    let providers = total.div_ceil(MAX_SERIES);
    let mut catalogs = Wire::default();
    let mut pages = Wire::default();
    let mut discover_us = 0;
    let mut configure_us = 0;
    let mut known = 0;
    let mut active = 0;
    for i in 0..providers {
        if Instant::now() > deadline {
            return Err(Fault::Timeout);
        }
        let count = (total - known).min(MAX_SERIES);
        let name = format!("lab.{i}");
        let t = Instant::now();
        let provider = fixture(&name, count)?;
        let lanes = (LANES - i).div_ceil(providers);
        let lease = Budget::observation(&provider.catalog, 500_000, lanes as u32, 5_000_000);
        rt.connect(&name, Session::new(provider), lease, &conditions, &cancel)?;
        let c = rt.hub().discover(&name)?;
        assert_eq!(c.metrics.len(), count);
        known += c.metrics.len();
        discover_us += micros(t);
        catalogs.send(|| serde_json::to_vec(&Envelope::new(c)))?;
        let t = Instant::now();
        for n in 0..lanes {
            let id = format!("test.{}", count - 1 - n);
            rt.configure(
                &name,
                &id,
                if active < LANES / 2 {
                    500_000
                } else {
                    1_000_000
                },
            )?;
            active += 1;
        }
        configure_us += micros(t);
    }
    assert_eq!((known, active), (total, LANES));
    let mut cursor = 0;
    let mut expected = BTreeMap::<String, Vec<Batch>>::new();
    let mut counts = BTreeMap::<(String, String), Vec<u64>>::new();
    let mut collector_us = 0;
    let mut subscription_us = 0;
    for tick in 0..4 {
        let t = Instant::now();
        let dispatch = rt.tick(stamp(tick * 500_000), &conditions, &cancel, None)?;
        for (_, id) in &dispatch {
            (*id)?;
        }
        collector_us += micros(t);
        let t = Instant::now();
        let page = rt.hub().subscribe(cursor, 32)?;
        subscription_us += micros(t);
        assert_eq!(page.lost, 0);
        assert_eq!(page.batches.len(), dispatch.len());
        cursor = page.cursor;
        pages.send(|| serde_json::to_vec(&Envelope::new(&page)))?;
        for batch in page.batches {
            for s in &batch.samples {
                assert_eq!(s.quality, Quality::Good);
                let at = batch.stamp.mono_us;
                counts
                    .entry((batch.provider.clone(), s.id.clone()))
                    .or_default()
                    .push(at);
            }
            expected
                .entry(batch.provider.clone())
                .or_default()
                .push(batch);
        }
    }
    assert_eq!(expected.len(), providers);
    assert_eq!(counts.len(), LANES);
    let hz2 = counts
        .values()
        .filter(|v| v.as_slice() == [0, 500000, 1000000, 1500000])
        .count();
    let hz1 = counts
        .values()
        .filter(|v| v.as_slice() == [0, 1000000])
        .count();
    assert_eq!((hz1, hz2), (32, 32));
    assert_eq!((rt.scheduler().dropped, rt.scheduler().skipped), (0, 0));
    let (retained, charged) = rt.hub().retained();
    let late = rt.hub().subscribe(0, 64)?.lost;
    assert_eq!(late + retained as u64, cursor);
    let (mut append_us, mut query_us) = (0, 0);
    for (p, rows) in expected {
        if Instant::now() > deadline {
            return Err(Fault::Timeout);
        }
        let catalog = rt.hub().discover(&p)?;
        let t = Instant::now();
        let id = db.append(catalog, &rows, Tier::Raw, &cancel)?;
        append_us += micros(t);
        let w = Window {
            provider: Some(p),
            run: "t8".into(),
            from_us: 0,
            through_us: 2_000_000,
            after: 0,
            limit: 8,
        };
        let t = Instant::now();
        let page = db.history(id, &w, &cancel)?;
        query_us += micros(t);
        assert_eq!(page.lost, 0);
        assert_eq!(page.batches, rows);
    }
    let costs = db.costs()?;
    assert_eq!(costs.committed, 192);
    assert_eq!(costs.dropped + costs.rejected, 0);
    assert!(rt.shutdown().is_empty());
    println!(
        "{}",
        json!({"series":known,"providers":providers,"active":active,"hz1":hz1,"hz2":hz2,
        "samples":costs.committed,"batches":cursor,"hot_batches":retained,"hot_bytes":charged,"late_loss":late,
        "discovery_us":discover_us,"configuration_us":configure_us,"collector_us":collector_us,
        "subscription_us":subscription_us,"catalog_ipc":catalogs.stats(),"page_ipc":pages.stats(),
        "append_us":append_us,"query_us":query_us,"db_bytes":costs.database_bytes,
        "rss":costs.resident_bytes,"peak_rss":costs.peak_resident_bytes})
    );
    Ok(())
}

fn main() -> Result<(), Fault> {
    let total = std::env::args()
        .nth(1)
        .ok_or(Fault::Invalid)?
        .parse::<usize>()
        .map_err(|_| Fault::Invalid)?;
    let hosted = std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true");
    if !(total == 128 || hosted && TIERS.contains(&total)) {
        return Err(Fault::Denied);
    }
    run(total)
}
