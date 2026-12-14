//! One writer. Echo owns new epochs. Legacy SQLite is opened read-only.
use crate::{
    metrics,
    observation::CORE,
    store::{self, History, Limits, Point, Request},
};
use astral_echo::store::{Policy, SeriesPage, Store, Tier, DAY};
use astral_sentinel::v1::*;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

pub type Permit = Arc<AtomicU64>;
pub fn policy(l: Limits) -> Policy {
    let p = Policy::default();
    Policy {
        mib: l.mib,
        raw_us: l.days * DAY,
        ten_us: p.ten_us.max(l.days * DAY),
        ..p
    }
}
pub fn echo_path(path: &Path) -> PathBuf {
    path.with_extension("echo.sqlite")
}
pub struct Record {
    pub catalog: Arc<Catalog>,
    pub batch: Batch,
}
pub struct Archive {
    path: PathBuf,
    limits: Limits,
    permit: Permit,
    db: Option<Store>,
    maintenance: u64,
}
impl Archive {
    pub fn new(path: PathBuf, limits: Limits, permit: Permit) -> Self {
        Self {
            path,
            limits,
            permit,
            db: None,
            maintenance: 0,
        }
    }
    fn store(&mut self) -> Result<&mut Store, Fault> {
        if self.db.is_none() {
            let path = echo_path(&self.path);
            let permit = self.permit.clone();
            let p = policy(self.limits);
            // Hosted smoke may have no D volume. Test real ingestion in an
            // ephemeral Echo store. This code is absent from ordinary builds.
            #[cfg(feature = "smoke")]
            if std::env::var("AF_SMOKE_MEMORY").as_deref() == Ok("1") {
                self.db = Some(Store::memory(p)?);
                return self.db.as_mut().ok_or(Fault::Unavailable);
            }
            let check = move |bytes| {
                if bytes > p.reservation()
                    || metrics::ticks() * 1000 >= permit.load(Ordering::Acquire)
                {
                    return Err(Fault::Exhausted);
                }
                Ok(())
            };
            check(p.reservation())?;
            if !store::admitted(&path) {
                return Err(Fault::Exhausted);
            }
            std::fs::create_dir_all(path.parent().ok_or(Fault::Invalid)?)
                .map_err(|_| Fault::Denied)?;
            self.db = Some(Store::open(&path, p, check)?);
        }
        self.db.as_mut().ok_or(Fault::Unavailable)
    }
    pub fn append(&mut self, items: &[Record]) -> Result<(), Fault> {
        let first = items.first().ok_or(Fault::Invalid)?;
        let batches: Vec<_> = items.iter().map(|r| r.batch.clone()).collect();
        self.store()?.append(
            &first.catalog,
            &batches,
            Tier::Raw,
            &Cancellation::default(),
        )?;
        Ok(())
    }
    pub fn maintain(&mut self) -> Result<(), Fault> {
        let t = metrics::ticks();
        if t < self.maintenance || t * 1000 >= self.permit.load(Ordering::Acquire) {
            return Ok(());
        }
        self.maintenance = t + 60_000;
        if let Some(db) = &mut self.db {
            let progress = db.maintain(metrics::now() * 1000, &Cancellation::default())?;
            if progress.compacted > 0 || progress.expired > 0 {
                self.maintenance = t + 1000;
            }
        }
        Ok(())
    }
    pub fn series(&mut self, p: &str, id: &str, start: u64, end: u64) -> Result<SeriesPage, Fault> {
        self.store()?
            .series_utc(p, id, start, end, &Cancellation::default())
    }
    pub fn history(&mut self, q: &Request) -> Result<History, String> {
        q.validate()?;
        let mut out = History::default();
        let old = store::Store::legacy(&self.path, self.limits)
            .and_then(|db| db.map(|db| db.history(q)).transpose());
        match old {
            Ok(Some(h)) => out = h,
            Err(_) => out.damaged += 1,
            _ => (),
        }
        let start = q.start.checked_mul(1000).ok_or("Invalid time")?;
        let end = q.end.checked_mul(1000).ok_or("Invalid time")?;
        let page = match self.series(CORE, &q.id, start, end) {
            Ok(page) => page,
            Err(_) if !out.points.is_empty() => {
                out.truncated = true;
                return Ok(out);
            }
            Err(_) => return Err("Echo unavailable · check storage".into()),
        };
        out.truncated |= page.truncated;
        for epoch in page.epochs {
            let d = &epoch.catalog.metrics[0];
            for b in epoch.batches {
                let s = &b.samples[0];
                let run = b
                    .stamp
                    .run
                    .rsplit('.')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .ok_or("Invalid epoch")?;
                use metrics::Quality as Legacy;
                let quality = match s.quality {
                    Quality::Good if d.class == Class::Derived => Legacy::Derived,
                    Quality::Good
                        if d.description.ends_with("(legacy estimate, method unknown)") =>
                    {
                        Legacy::Estimated
                    }
                    Quality::Good => Legacy::Measured,
                    Quality::Unsupported => Legacy::Unsupported,
                    Quality::Denied => Legacy::Denied,
                    Quality::Reset => Legacy::Reset,
                    Quality::Stale => Legacy::Stale,
                    _ => Legacy::Missing,
                };
                out.points.push(Point {
                    utc: b.stamp.utc_us / 1000,
                    run,
                    seq: b.sequence,
                    gap: b.gap,
                    metric: Some(metrics::Metric {
                        name: d.name.clone(),
                        unit: d.unit.clone(),
                        source: d.source.clone(),
                        device: d.device.clone(),
                        quality,
                        value: match s.value {
                            Some(Value::Gauge(v)) => Some(v),
                            None => None,
                            _ => return Err("Invalid gauge".into()),
                        },
                    }),
                });
            }
        }
        out.points.sort_by_key(|p| p.utc);
        Ok(out)
    }
    pub fn erase(&mut self) -> Result<(), String> {
        self.db = None;
        store::erase(&echo_path(&self.path))?;
        store::erase(&self.path)
    }
}
