//! Single-writer registry and bounded hot history. Echo can persist the same records.
use crate::{
    v1::*,
    validate::{text, Index},
};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    sync::Arc,
};

const MAX_PROVIDERS: usize = 32;
const MAX_HISTORY: usize = 64 * 1024 * 1024;
struct Size(usize);
impl io::Write for Size {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0 += b.len();
        if self.0 > MAX_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(crate) fn size(item: &impl serde::Serialize) -> Result<usize, Fault> {
    let mut n = Size(0);
    serde_json::to_writer(&mut n, item).map_err(|_| Fault::Exhausted)?;
    Ok(n.0)
}
pub(crate) struct Entry {
    pub catalog: Arc<Catalog>,
    pub index: Index,
    pub health: Health,
    catalog_bytes: usize,
    last: Option<(Stamp, u64, bool)>,
    latest: BTreeMap<String, (u64, Sample, usize, u64)>,
    live_bytes: usize,
}
impl Entry {
    pub(crate) fn sequence(&self, id: &str) -> Result<u64, Fault> {
        self.latest
            .get(id)
            .map(|row| row.3)
            .ok_or(Fault::Unavailable)
    }
}
/// A checked observation for immediate forwarding. The catalog is shared
/// with the original registration, even across hot history eviction.
pub struct Committed {
    pub cursor: u64,
    pub catalog: Arc<Catalog>,
    pub batch: Batch,
}

struct Record {
    cursor: u64,
    catalog: Arc<Catalog>,
    batch: Batch,
    bytes: usize,
}
pub struct Hub {
    pub(crate) entries: BTreeMap<String, Entry>,
    records: VecDeque<Record>,
    cursor: u64,
    capacity: usize,
    bytes: usize,
    max_bytes: usize,
}
impl Hub {
    pub fn new(capacity: usize, max_bytes: usize) -> Result<Self, Fault> {
        if !(1..=65536).contains(&capacity) || !(1..=MAX_HISTORY).contains(&max_bytes) {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            entries: BTreeMap::new(),
            records: VecDeque::new(),
            cursor: 0,
            capacity,
            bytes: 0,
            max_bytes,
        })
    }
    pub fn retained(&self) -> (usize, usize) {
        (self.records.len(), self.bytes)
    }
    pub fn register(&mut self, c: Catalog) -> Result<(), Fault> {
        let index = c.validate()?;
        let catalog_bytes = size(&c)?;
        if let Some(old) = self.entries.get(&c.provider) {
            if *old.catalog == c {
                return Ok(());
            }
            if old.catalog.generation >= c.generation {
                return Err(Fault::Conflict);
            }
        } else if self.entries.len() >= MAX_PROVIDERS {
            return Err(Fault::Exhausted);
        }
        let state = c
            .dependencies
            .values()
            .chain(c.privileges.values())
            .find(|v| **v != Capability::Available)
            .copied()
            .unwrap_or(Capability::Available);
        self.entries.insert(
            c.provider.clone(),
            Entry {
                catalog: Arc::new(c),
                index,
                health: Health {
                    state,
                    last_fault: None,
                    diagnostics: BTreeMap::new(),
                },
                catalog_bytes,
                last: None,
                latest: BTreeMap::new(),
                live_bytes: 0,
            },
        );
        Ok(())
    }
    pub fn update_health(&mut self, provider: &str, health: Health) -> Result<(), Fault> {
        if health.diagnostics.len() > 64 || health.diagnostics.keys().any(|k| !text(k)) {
            return Err(Fault::Invalid);
        }
        let e = self.entries.get_mut(provider).ok_or(Fault::Unavailable)?;
        if health.state != Capability::Available {
            e.latest.clear();
            e.live_bytes = 0;
        }
        e.health = health;
        Ok(())
    }
    /// All active provider aliases grouped by the same physical anchor.
    pub fn devices(&self) -> BTreeMap<String, Vec<(&str, &Device)>> {
        let mut out = BTreeMap::<String, Vec<_>>::new();
        for e in self.entries.values() {
            for d in &e.catalog.devices {
                if let Ok(key) = d.canonical() {
                    out.entry(key)
                        .or_default()
                        .push((e.catalog.provider.as_str(), d));
                }
            }
        }
        out
    }
    pub fn descriptor(&self, provider: &str, id: &str) -> Result<&Descriptor, Fault> {
        let e = self.entries.get(provider).ok_or(Fault::Unavailable)?;
        e.index.metric(&e.catalog, id)
    }
    pub(crate) fn capture(&self, cursor: u64) -> Result<Committed, Fault> {
        let r = self
            .records
            .back()
            .filter(|r| r.cursor == cursor)
            .ok_or(Fault::Unavailable)?;
        Ok(Committed {
            cursor,
            catalog: r.catalog.clone(),
            batch: r.batch.clone(),
        })
    }
    pub fn evidence(&self, cursor: u64) -> Option<(&Catalog, &Batch)> {
        self.records
            .iter()
            .find(|r| r.cursor == cursor)
            .map(|r| (r.catalog.as_ref(), &r.batch))
    }
    pub fn catalog_for(&self, b: &Batch) -> Option<&Catalog> {
        self.records
            .iter()
            .find(|r| r.batch.provider == b.provider && r.batch.generation == b.generation)
            .map(|r| r.catalog.as_ref())
    }
    pub fn ingest(&mut self, mut b: Batch) -> Result<u64, Fault> {
        let e = self
            .entries
            .get_mut(&b.provider)
            .ok_or(Fault::Unavailable)?;
        e.index.check(&e.catalog, &b)?;
        if e.health.state != Capability::Available {
            return Err(e.health.last_fault.unwrap_or(Fault::Unavailable));
        }
        if let Some((prev, seq, _)) = &e.last {
            b.stamp.elapsed(prev)?;
            if b.sequence <= *seq {
                return Err(Fault::Conflict);
            }
            b.gap |= b.sequence != seq + 1 || b.stamp.discontinuity(prev);
        } else {
            b.gap = true;
        }
        let mut lengths = Vec::with_capacity(b.samples.len());
        let mut live_bytes = if b.gap { 0 } else { e.live_bytes };
        for s in &mut b.samples {
            let m = e.index.metric(&e.catalog, &s.id)?;
            if s.value.is_some() && s.age_us >= m.cadence.stale_us {
                s.expire(Quality::Stale);
            }
            if !b.gap {
                if let Some((then, _, bytes, _)) = e.latest.get(&s.id) {
                    if *then > b.stamp.mono_us - s.age_us {
                        return Err(Fault::Conflict);
                    }
                    live_bytes -= bytes;
                }
            }
            let n = size(s)?;
            lengths.push(n);
            live_bytes += n;
        }
        let payload = size(&b)?;
        if payload + 257 > MAX_FRAME {
            return Err(Fault::Exhausted);
        }
        let bytes = payload + e.catalog_bytes;
        if bytes > self.max_bytes || live_bytes > MAX_FRAME || self.cursor >= MAX_SAFE_INTEGER {
            return Err(Fault::Exhausted);
        }
        if b.gap {
            e.latest.clear()
        }
        for (s, n) in b.samples.iter().zip(lengths) {
            e.latest.insert(
                s.id.clone(),
                (b.stamp.mono_us - s.age_us, s.clone(), n, b.sequence),
            );
        }
        e.live_bytes = live_bytes;
        e.last = Some((b.stamp.clone(), b.sequence, b.gap));
        while self.records.len() >= self.capacity || self.bytes + bytes > self.max_bytes {
            if let Some(r) = self.records.pop_front() {
                self.bytes -= r.bytes;
            }
        }
        self.cursor += 1;
        self.bytes += bytes;
        self.records.push_back(Record {
            cursor: self.cursor,
            catalog: e.catalog.clone(),
            batch: b,
            bytes,
        });
        Ok(self.cursor)
    }
    fn page(
        &self,
        after: u64,
        limit: u16,
        w: Option<&Window>,
        events: bool,
    ) -> Result<Page, Fault> {
        if after > self.cursor
            || !(1..=256).contains(&limit)
            || w.is_some_and(|w| !text(&w.run) || w.through_us < w.from_us)
        {
            return Err(Fault::Invalid);
        }
        let floor = self.cursor - self.records.len() as u64;
        let mut page = Page {
            cursor: floor.max(after),
            lost: floor.saturating_sub(after),
            batches: Vec::new(),
        };
        let mut bytes = 256;
        for r in self.records.iter().filter(|r| r.cursor > after) {
            let b = &r.batch;
            if let Some(w) = w {
                if b.stamp.run != w.run
                    || w.provider.as_ref().is_some_and(|p| p != &b.provider)
                    || b.stamp.mono_us < w.from_us
                    || (!events && b.stamp.mono_us > w.through_us)
                {
                    page.cursor = r.cursor;
                    continue;
                }
            }
            let mut batch = b.clone();
            if events {
                batch.samples.retain(|s| {
                    matches!(s.value, Some(Value::Event(_)))
                        && w.is_some_and(|w| {
                            (w.from_us..=w.through_us).contains(&(b.stamp.mono_us - s.age_us))
                        })
                });
                if batch.samples.is_empty() {
                    page.cursor = r.cursor;
                    continue;
                }
                batch.samples.sort_by_key(|s| std::cmp::Reverse(s.age_us));
            }
            bytes += size(&batch)? + 1;
            if bytes > MAX_FRAME {
                if page.batches.is_empty() {
                    return Err(Fault::Exhausted);
                }
                break;
            }
            page.cursor = r.cursor;
            page.batches.push(batch);
            if page.batches.len() == usize::from(limit) {
                break;
            }
        }
        if w.is_some() {
            let first = |b: &Batch| {
                if events {
                    b.stamp.mono_us - b.samples[0].age_us
                } else {
                    b.stamp.mono_us
                }
            };
            page.batches.sort_by(|a, b| {
                (first(a), &a.provider, a.sequence).cmp(&(first(b), &b.provider, b.sequence))
            });
        }
        Ok(page)
    }
}
impl Telemetry for Hub {
    fn providers(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
    fn discover(&self, p: &str) -> Result<&Catalog, Fault> {
        self.entries
            .get(p)
            .map(|e| e.catalog.as_ref())
            .ok_or(Fault::Unavailable)
    }
    fn health(&self, p: &str) -> Result<&Health, Fault> {
        self.entries
            .get(p)
            .map(|e| &e.health)
            .ok_or(Fault::Unavailable)
    }
    fn live(&self, p: &str, now: &Stamp) -> Result<Batch, Fault> {
        let e = self.entries.get(p).ok_or(Fault::Unavailable)?;
        if e.health.state != Capability::Available {
            return Err(e.health.last_fault.unwrap_or(Fault::Unavailable));
        }
        let (stamp, sequence, gap) = e.last.as_ref().ok_or(Fault::Unavailable)?;
        now.elapsed(stamp)?;
        if e.latest.is_empty() {
            return Err(Fault::Unavailable);
        }
        let mut samples = Vec::with_capacity(e.latest.len());
        for (then, raw, _, _) in e.latest.values() {
            let mut s = raw.clone();
            s.age_us = now.mono_us - then;
            if s.value.is_some() && s.age_us >= e.index.metric(&e.catalog, &s.id)?.cadence.stale_us
            {
                s.expire(Quality::Stale)
            }
            samples.push(s);
        }
        Ok(Batch {
            provider: p.into(),
            provider_version: e.catalog.provider_version.clone(),
            generation: e.catalog.generation,
            sequence: *sequence,
            stamp: now.clone(),
            gap: *gap || now.discontinuity(stamp),
            samples,
        })
    }
    fn subscribe(&self, after: u64, limit: u16) -> Result<Page, Fault> {
        self.page(after, limit, None, false)
    }
    fn history(&self, w: &Window) -> Result<Page, Fault> {
        self.page(w.after, w.limit, Some(w), false)
    }
    fn correlate(&self, w: &Window) -> Result<Page, Fault> {
        self.page(w.after, w.limit, Some(w), true)
    }
}
