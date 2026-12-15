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
type Plan = BTreeMap<(String, String), u64>;

fn history(hub: &Hub, cursor: u64) -> Result<serde_json::Value, Fault> {
    let (depth, bytes) = hub.retained();
    let page = hub.subscribe(0, 96)?;
    assert_eq!(page.lost + depth as u64, cursor);
    assert_eq!(page.cursor, cursor);
    assert_eq!(page.batches.len(), depth);
    let first = page.batches.first().ok_or(Fault::Failed)?.stamp.mono_us;
    let last = page.batches.last().ok_or(Fault::Failed)?.stamp.mono_us;
    let samples: usize = page.batches.iter().map(|b| b.samples.len()).sum();
    Ok(
        json!({"samples":samples,"batches":depth,"charged_bytes":bytes,
        "first_us":first,"last_us":last,"span_us":last-first,"lost":page.lost}),
    )
}

// Exercise the pinned Fusion bounds with the real Sentinel runtime. A caller
// retrieving evidence immediately after tick can still encounter an evicted cursor.
// Count every such cursor, even after the first one would interrupt record().
fn pressure(
    mut rt: Runtime,
    total: usize,
    plan: Plan,
    jobs: usize,
    mib: usize,
    deadline: Instant,
) -> Result<(), Fault> {
    let cancel = Cancellation::default();
    let mut ticks = Vec::new();
    let mut after = 0;
    let mut delivered = BTreeMap::new();
    let mut captured = BTreeMap::<String, Vec<Batch>>::new();
    let mut occurrences = BTreeMap::new();
    let mut previous_drops = 0;
    for at in [0u64, 500_000, 1_000_000, 1_500_000] {
        if Instant::now() > deadline {
            return Err(Fault::Timeout);
        }
        let mut due = BTreeMap::new();
        for ((provider, _), &period) in &plan {
            if at.is_multiple_of(period) {
                *due.entry(provider.as_str()).or_insert(0usize) += 1;
            }
        }
        let requested: usize = due.values().sum();
        let dispatch = rt.tick_records(stamp(at), &Conditions::default(), &cancel, None)?;
        assert_eq!(dispatch.len(), due.len().min(jobs));
        let page = rt.hub().subscribe(after, 16)?;
        let mut visible = page.batches.iter();
        let mut missing = 0;
        let mut read = 0;
        let mut evicted = 0;
        for (p, result) in dispatch {
            after += 1;
            let record = result?;
            assert_eq!(record.cursor, after);
            assert_eq!(record.catalog.as_ref(), rt.hub().discover(&p)?);
            let count = due.remove(p.as_str()).ok_or(Fault::Invalid)?;
            let committed = &record.batch;
            assert_eq!(committed.provider, p);
            assert_eq!(committed.generation, record.catalog.generation);
            assert_eq!(committed.provider_version, record.catalog.provider_version);
            assert_eq!(committed.stamp.mono_us, at);
            assert_eq!(committed.samples.len(), count);
            let mut ids = std::collections::BTreeSet::new();
            for sample in &committed.samples {
                assert!(ids.insert(&sample.id));
                let key = (p.clone(), sample.id.clone());
                assert_eq!(at % plan[&key], 0);
                assert_eq!((sample.quality, sample.age_us), (Quality::Good, 0));
                *occurrences.entry(key).or_insert(0u64) += 1;
            }
            let rows = captured.entry(p.clone()).or_default();
            if rows.is_empty() {
                assert!(committed.gap);
            }
            rows.push(record.batch);
            let Some((_, batch)) = rt.hub().evidence(after) else {
                assert_eq!(read, 0);
                missing += 1;
                evicted += count;
                continue;
            };
            assert_eq!(visible.next(), Some(batch));
            assert_eq!(rows.last(), Some(batch));
            assert_eq!(batch.provider, p);
            assert_eq!(batch.stamp.mono_us, at);
            assert_eq!(batch.samples.len(), count);
            for s in &batch.samples {
                let key = (p.clone(), s.id.clone());
                assert_eq!(at % plan[&key], 0);
                assert_eq!((s.quality, s.age_us), (Quality::Good, 0));
                *delivered.entry(key).or_insert(0u64) += 1;
                read += 1;
            }
        }
        let dropped = rt.scheduler().dropped - previous_drops;
        previous_drops += dropped;
        assert_eq!(dropped as usize, due.values().sum::<usize>());
        assert_eq!(requested, dropped as usize + evicted + read);
        assert_eq!(rt.scheduler().skipped, 0);
        assert_eq!((page.cursor, page.lost), (after, missing));
        assert!(visible.next().is_none());
        ticks.push(json!({"at_us":at,"requested":requested,"dropped":dropped,
            "evicted_batches":missing,"evicted_ids":evicted,"read":read}));
    }
    let complete = plan
        .iter()
        .filter(|(id, period)| delivered.get(*id).copied() == Some(2_000_000 / **period))
        .count();
    let retained = history(rt.hub(), after)?;
    // Test the writer input after the live page has already lost records.
    // No desktop writer queue, filesystem, additional polling or wider hot ring.
    let mut db = Store::memory(Policy {
        mib: 32,
        ..Default::default()
    })?;
    let mut read_back = 0;
    for (provider, rows) in captured {
        if Instant::now() > deadline {
            return Err(Fault::Timeout);
        }
        let id = db.append(rt.hub().discover(&provider)?, &rows, Tier::Raw, &cancel)?;
        let window = Window {
            provider: Some(provider),
            run: "t8".into(),
            from_us: 0,
            through_us: 2_000_000,
            after: 0,
            limit: 8,
        };
        let saved = db.history(id, &window, &cancel)?;
        assert_eq!(saved.lost, 0);
        assert_eq!(saved.batches, rows);
        read_back += saved.batches.len();
    }
    let costs = db.costs()?;
    assert_eq!(read_back as u64, after);
    assert_eq!(costs.dropped + costs.rejected, 0);
    assert_eq!(costs.committed, occurrences.values().sum::<u64>());
    let full = plan
        .iter()
        .filter(|(id, period)| occurrences.get(*id).copied() == Some(2_000_000 / **period))
        .count();
    assert!(rt.shutdown().is_empty());
    println!(
        "{}",
        json!({"series":total,"jobs":jobs,"mib":mib,"capacity":96,"active":plan.len(),
        "delivered_ids":delivered.len(),"complete_ids":complete,"committed_batches":after,
        "ticks":ticks,"history":retained,
        "capture":{"batches":read_back,"samples":costs.committed,
        "ids":occurrences.len(),"complete_ids":full}})
    );
    Ok(())
}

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

fn run(total: usize, width: usize, limits: Option<(usize, usize)>) -> Result<(), Fault> {
    let deadline = Instant::now() + Duration::from_secs(100);
    let cancel = Cancellation::default();
    let conditions = Conditions::default();
    let (jobs, mib) = limits.unwrap_or((32, 64));
    let capacity = if limits.is_some() { 96 } else { 64 };
    let mut rt = Runtime::new(
        Hub::new(capacity, mib << 20)?,
        Scheduler::new(jobs)?,
        stamp(0),
    )?;
    let mut plan = Plan::new();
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
        let lanes = (width - i).div_ceil(providers);
        let lease = Budget::observation(&provider.catalog, 500_000, lanes as u32, 5_000_000);
        rt.connect(&name, Session::new(provider), lease, &conditions, &cancel)?;
        let c = rt.hub().discover(&name)?;
        assert_eq!(c.metrics.len(), count);
        known += c.metrics.len();
        discover_us += micros(t);
        if limits.is_none() {
            catalogs.send(|| serde_json::to_vec(&Envelope::new(c)))?;
        }
        let t = Instant::now();
        for n in 0..lanes {
            let id = format!("test.{}", count - 1 - n);
            let period = if active < width / 2 {
                500_000
            } else {
                1_000_000
            };
            rt.configure(&name, &id, period)?;
            assert!(plan.insert((name.clone(), id), period).is_none());
            active += 1;
        }
        configure_us += micros(t);
    }
    assert_eq!((known, active), (total, width));
    if limits.is_some() {
        return pressure(rt, total, plan, jobs, mib, deadline);
    }
    let mut db = Store::memory(Policy {
        mib: 32,
        ..Default::default()
    })?;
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
    assert_eq!(counts.len(), width);
    for (key, period) in plan {
        let times = (0..2_000_000).step_by(period as usize).collect::<Vec<_>>();
        assert_eq!(counts[&key], times);
    }
    let hz2 = counts
        .values()
        .filter(|v| v.as_slice() == [0, 500000, 1000000, 1500000])
        .count();
    let hz1 = counts
        .values()
        .filter(|v| v.as_slice() == [0, 1000000])
        .count();
    assert_eq!((hz1, hz2), (width / 2, width / 2));
    assert_eq!((rt.scheduler().dropped, rt.scheduler().skipped), (0, 0));
    let (retained, charged) = rt.hub().retained();
    let retained_history = history(rt.hub(), cursor)?;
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
    assert_eq!(costs.committed as usize, 3 * width);
    assert_eq!(costs.dropped + costs.rejected, 0);
    assert!(rt.shutdown().is_empty());
    println!(
        "{}",
        json!({"series":known,"providers":providers,"active":active,"hz1":hz1,"hz2":hz2,
        "samples":costs.committed,"batches":cursor,"hot_batches":retained,"hot_bytes":charged,"late_loss":retained_history["lost"],
        "history":retained_history,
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
    let mut args = std::env::args().skip(2);
    let width = match args.next().as_deref() {
        Some("16") => 16,
        Some("64") | None => 64,
        Some("256") if hosted && TIERS.contains(&total) => 256,
        _ => return Err(Fault::Denied),
    };
    let limits = match args.next().as_deref() {
        None => None,
        Some("fusion") => Some((8, 12)),
        Some("jobs") => Some((8, 64)),
        Some("bytes") => Some((32, 12)),
        Some("control") => Some((32, 64)),
        _ => return Err(Fault::Invalid),
    };
    if args.next().is_some() {
        return Err(Fault::Invalid);
    }
    run(total, width, limits)
}
