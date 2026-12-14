//! Offline Sentinel v1 tape analysis. Read bounded input, emit one local JSON report.
use astral_echo::{
    derived::Statistic,
    diagnostic::{detect, Threshold},
    store::{Policy, Store, Tier},
    v1::*,
};
use astral_sentinel::{hub::Hub, sdk::Tape};
use serde_json::json;
use std::io::{Read, Write};

fn run() -> Result<(), Fault> {
    let mut args = std::env::args().skip(1);
    let selected = args.next();
    let threshold = args
        .next()
        .map(|s| s.parse::<f64>().map_err(|_| Fault::Invalid))
        .transpose()?;
    if args.next().is_some() {
        return Err(Fault::Invalid);
    }
    let mut input = Vec::new();
    std::io::stdin()
        .take((MAX_FRAME + 1) as u64)
        .read_to_end(&mut input)
        .map_err(|_| Fault::Failed)?;
    let stop = Cancellation::default();
    let mut hub = Hub::new(4096, 64 << 20)?;
    let n = Tape::decode(&input)?.replay(&mut hub, &stop)?;
    if hub.retained().0 != n {
        return Err(Fault::Exhausted);
    }
    let (catalog, first) = hub.evidence(1).ok_or(Fault::Unavailable)?;
    let mut db = Store::memory(Policy {
        mib: 32,
        ..Policy::default()
    })?;
    let mut stream = 0;
    for start in (1..=n).step_by(64) {
        let group = (start..=n.min(start + 63))
            .map(|i| {
                hub.evidence(i as u64)
                    .map(|(_, b)| b.clone())
                    .ok_or(Fault::Unavailable)
            })
            .collect::<Result<Vec<_>, _>>()?;
        stream = db.append(catalog, &group, Tier::Raw, &stop)?;
    }
    let mut report = json!({"mode":"offline recording","frames":n,"provider":catalog.provider,"generation":catalog.generation});
    if let Some(id) = selected {
        let w = Window {
            run: first.stamp.run.clone(),
            from_us: 0,
            through_us: MAX_SAFE_INTEGER,
            provider: Some(catalog.provider.clone()),
            after: 0,
            limit: 256,
        };
        let t = db.track(stream, &id, &w, Default::default(), &stop)?;
        let count = t.points().len();
        report["source"] = json!(t.source());
        report["samples"] = json!(count);
        report["gaps_after_first"] = json!(t.points().iter().skip(1).filter(|p| p.gap).count());
        let mut quality = std::collections::BTreeMap::new();
        for p in t.points() {
            *quality
                .entry(format!("{:?}", p.sample.quality))
                .or_insert(0) += 1;
        }
        report["quality"] = json!(quality);
        if t.source().descriptor.kind == Kind::Gauge {
            for (key, stat) in [
                ("minimum", Statistic::Minimum),
                ("maximum", Statistic::Maximum),
                ("mean", Statistic::Mean),
                ("p95", Statistic::Percentile(0.95)),
            ] {
                report[key] = json!(t.rolling(count - 1, count, stat));
            }
        }
        if let Some(above) = threshold {
            let rule = Threshold {
                above,
                minimum_samples: 3,
                minimum_duration_us: 0,
            };
            report["episodes"] = json!(detect(&t, rule, &[])?);
        }
    } else {
        report["metrics"] = json!(catalog
            .metrics
            .iter()
            .map(|m| (&m.id, &m.unit, m.state))
            .collect::<Vec<_>>());
    }
    let bytes = serde_json::to_vec(&report).map_err(|_| Fault::Invalid)?;
    if bytes.len() > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    db.time_delivery(|| std::io::stdout().lock().write_all(&bytes))
        .map_err(|_| Fault::Disconnected)?;
    eprintln!("{}", json!({"echo":db.costs()?}));
    Ok(())
}
fn main() -> Result<(), Fault> {
    run()
}
