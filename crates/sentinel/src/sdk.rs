//! Adapter helpers for serialized request sessions, conformance tests and replay.
use crate::{
    hub::{size, Hub},
    v1::*,
    validate::text,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub trait Source: Send {
    fn describe(&mut self) -> Result<Catalog, Fault>;
    fn read(
        &mut self,
        ids: &[String],
        stamp: &Stamp,
        mode: Mode,
        cancel: &Cancellation,
    ) -> Result<Vec<Sample>, Fault>;
    fn stop(&mut self) -> Result<(), Fault> {
        Ok(())
    }
    fn listen(&mut self, _mode: Mode, _ids: &[String]) -> Result<(), Fault> {
        Err(Fault::Unsupported)
    }
    fn unsubscribe(&mut self) -> Result<(), Fault> {
        Ok(())
    }
    fn diagnostics(&self) -> BTreeMap<String, u32> {
        BTreeMap::new()
    }
}
pub struct Session<S> {
    source: S,
    catalog: Option<Catalog>,
    index: Option<crate::validate::Index>,
    sequence: u64,
    generation: u64,
    subscription: Option<(Mode, Vec<String>)>,
    fault: Option<Fault>,
}
impl<S: Source> Session<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            catalog: None,
            index: None,
            sequence: 0,
            generation: 0,
            subscription: None,
            fault: None,
        }
    }
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }
    fn close(&mut self) -> Response {
        let unsubscribe = if self.subscription.take().is_some() {
            self.source.unsubscribe()
        } else {
            Ok(())
        };
        self.index = None;
        let stop = if self.catalog.take().is_some() {
            self.source.stop()
        } else {
            Ok(())
        };
        unsubscribe?;
        stop?;
        Ok(Reply::Stopped)
    }
    fn refresh(&mut self) -> Result<(), Fault> {
        let mut c = self.source.describe()?;
        c.generation = self.generation;
        if self.catalog.as_ref() != Some(&c) {
            c.generation = self.generation.checked_add(1).ok_or(Fault::Exhausted)?;
            let index = c.validate()?;
            size(&c)?;
            if self.subscription.take().is_some() {
                self.source.unsubscribe()?;
            }
            self.sequence = 0;
            self.generation = c.generation;
            self.catalog = Some(c);
            self.index = Some(index);
        }
        Ok(())
    }
    fn process(&mut self, r: Request, cancel: &Cancellation) -> Response {
        if r == Request::Shutdown {
            return self.close();
        }
        cancel.check()?;
        if matches!(r, Request::Initialize | Request::Recover) {
            if r == Request::Recover {
                self.close()?;
            }
            if self.catalog.is_none() {
                self.refresh()?;
            }
            return Ok(Reply::Ready);
        }
        if r == Request::Health {
            return Ok(Reply::Health(Health {
                state: if self.catalog.is_none() {
                    Capability::Unavailable
                } else {
                    self.fault.map(fault_state).unwrap_or(Capability::Available)
                },
                last_fault: self.fault,
                diagnostics: self.source.diagnostics(),
            }));
        }
        if self.catalog.is_none() {
            return Err(Fault::Unavailable);
        }
        if r == Request::Discover {
            self.refresh()?;
            return self
                .catalog
                .clone()
                .map(Reply::Catalog)
                .ok_or(Fault::Unavailable);
        }
        let c = self.catalog.as_ref().ok_or(Fault::Unavailable)?;
        let index = self.index.as_ref().ok_or(Fault::Unavailable)?;
        let validate_ids = |ids: &[String]| -> Result<(), Fault> {
            if ids.is_empty() || ids.len() > MAX_SERIES {
                return Err(Fault::Invalid);
            }
            let requested = ids.iter().collect::<BTreeSet<_>>();
            if requested.len() != ids.len() {
                return Err(Fault::Invalid);
            }
            for id in ids {
                index.metric(c, id)?;
            }
            Ok(())
        };
        let (mode, ids, stamp) = match r {
            Request::Sample { ids, stamp } => {
                validate_ids(&ids)?;
                let mode = if c.modes.contains(&Mode::Poll) {
                    Mode::Poll
                } else if c.modes.contains(&Mode::OnDemand) {
                    Mode::OnDemand
                } else {
                    return Err(Fault::Unsupported);
                };
                (mode, ids, stamp)
            }
            Request::Subscribe { mode, ids } => {
                if self.subscription.is_some() {
                    return Err(Fault::Conflict);
                }
                if !matches!(mode, Mode::Event | Mode::Stream) || !c.modes.contains(&mode) {
                    return Err(Fault::Unsupported);
                }
                validate_ids(&ids)?;
                self.source.listen(mode, &ids)?;
                self.subscription = Some((mode, ids));
                return Ok(Reply::Ready);
            }
            Request::Next { stamp } => {
                let (mode, ids) = self.subscription.clone().ok_or(Fault::Unavailable)?;
                (mode, ids, stamp)
            }
            Request::Unsubscribe => {
                if self.subscription.take().is_some() {
                    self.source.unsubscribe()?;
                }
                return Ok(Reply::Ready);
            }
            _ => return Err(Fault::Invalid),
        };
        stamp.validate()?;
        let samples = self.source.read(&ids, &stamp, mode, cancel)?;
        cancel.check()?;
        if samples.is_empty() && matches!(mode, Mode::Stream | Mode::Event) {
            return Ok(Reply::Idle);
        }
        let requested = ids.iter().collect::<BTreeSet<_>>();
        if samples.iter().any(|s| !requested.contains(&s.id))
            || (matches!(mode, Mode::Poll | Mode::OnDemand) && samples.len() != ids.len())
        {
            return Err(Fault::Invalid);
        }
        let b = Batch {
            provider: c.provider.clone(),
            provider_version: c.provider_version.clone(),
            generation: c.generation,
            sequence: self.sequence + 1,
            stamp,
            gap: self.sequence == 0,
            samples,
        };
        index.check(c, &b)?;
        self.sequence = b.sequence;
        Ok(Reply::Batch(b))
    }
}
impl<S: Source> Provider for Session<S> {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let health = r == Request::Health;
        let result = self.process(r, cancel);
        if !health {
            self.fault = result.as_ref().err().copied()
        }
        result
    }
}
pub(crate) fn fault_state(f: Fault) -> Capability {
    match f {
        Fault::Denied => Capability::Denied,
        Fault::Unsupported => Capability::Unsupported,
        Fault::Unavailable | Fault::Dependency | Fault::Disconnected => Capability::Unavailable,
        _ => Capability::Failed,
    }
}
pub(crate) fn system_catalog(name: &str, metrics: Vec<Descriptor>) -> Catalog {
    Catalog {
        provider: name.into(),
        provider_version: env!("CARGO_PKG_VERSION").into(),
        generation: 1,
        modes: vec![Mode::Poll, Mode::OnDemand],
        dependencies: BTreeMap::new(),
        privileges: BTreeMap::new(),
        conflicts: vec![],
        devices: vec![Device {
            local_id: "system".into(),
            kind: DeviceKind::System,
            anchor: Anchor::Persistent("local-system".into()),
            label: "Local system".into(),
            state: Capability::Available,
        }],
        metrics,
    }
}
pub fn gauge(id: &str, name: &str, source: &str) -> Descriptor {
    Descriptor {
        id: id.into(),
        original_id: id.into(),
        name: name.into(),
        description: name.into(),
        device: "system".into(),
        taxonomy: "system".into(),
        semantics: id.into(),
        kind: Kind::Gauge,
        unit: "count".into(),
        original_unit: "count".into(),
        source: source.into(),
        class: Class::Unspecified,
        state: Capability::Available,
        cadence: Cadence {
            min_us: 100_000,
            default_us: 1_000_000,
            max_us: 60_000_000,
            stale_us: 3_100_000,
        },
        verification: Verification::Unverified,
    }
}
pub fn reading(id: &str, value: Value) -> Sample {
    Sample {
        id: id.into(),
        value: Some(value),
        quality: Quality::Good,
        uncertainty: None,
        age_us: 0,
        interval_us: 0,
    }
}
pub struct Synthetic {
    pub catalog: Catalog,
    pub fail_next: Option<Fault>,
    pub idle: bool,
    pub stopped: bool,
}
impl Synthetic {
    pub fn new(count: usize) -> Result<Self, Fault> {
        if !(1..=MAX_SERIES).contains(&count) {
            return Err(Fault::Invalid);
        }
        let mut metrics = Vec::with_capacity(count);
        for n in 0..count {
            let mut m = gauge(
                &format!("test.{n}"),
                "Synthetic signal",
                "deterministic fixture",
            );
            m.verification = Verification::Synthetic;
            m.class = Class::Synthetic;
            metrics.push(m)
        }
        let mut catalog = system_catalog("synthetic", metrics);
        catalog.modes.extend([Mode::Event, Mode::Stream]);
        Ok(Self {
            catalog,
            fail_next: None,
            idle: false,
            stopped: false,
        })
    }
}
impl Source for Synthetic {
    fn describe(&mut self) -> Result<Catalog, Fault> {
        self.stopped = false;
        Ok(self.catalog.clone())
    }
    fn read(
        &mut self,
        ids: &[String],
        stamp: &Stamp,
        _: Mode,
        cancel: &Cancellation,
    ) -> Result<Vec<Sample>, Fault> {
        if let Some(f) = self.fail_next.take() {
            return Err(f);
        }
        if self.idle {
            return Ok(Vec::new());
        }
        ids.iter()
            .map(|id| {
                cancel.check()?;
                let n = id
                    .strip_prefix("test.")
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or(Fault::Invalid)?;
                let m = self.catalog.metrics.get(n).ok_or(Fault::Unsupported)?;
                let value = match m.kind {
                    Kind::Event => {
                        Value::Event(BTreeMap::from([("code".into(), "fixture".into())]))
                    }
                    Kind::Gauge => Value::Gauge(((stamp.mono_us / 1000 + n as u64) % 101) as f64),
                    _ => return Err(Fault::Unsupported),
                };
                let mut s = reading(id, value);
                if let Some(q) = match m.state {
                    Capability::Unsupported => Some(Quality::Unsupported),
                    Capability::Denied => Some(Quality::Denied),
                    Capability::Unavailable => Some(Quality::Unavailable),
                    Capability::Failed => Some(Quality::Failed),
                    Capability::Gone => Some(Quality::Gone),
                    Capability::Available => None,
                } {
                    s.expire(q)
                }
                Ok(s)
            })
            .collect()
    }
    fn listen(&mut self, _: Mode, _: &[String]) -> Result<(), Fault> {
        Ok(())
    }
    fn stop(&mut self) -> Result<(), Fault> {
        self.stopped = true;
        Ok(())
    }
}

/// Small portable recordings for conformance. The production durable sink is Echo.
#[derive(Debug, Serialize, Deserialize)]
pub struct Tape {
    id: String,
    catalog: Catalog,
    batches: Vec<Batch>,
    closed: bool,
    #[serde(skip)]
    bytes: usize,
}
impl Tape {
    pub fn new(id: &str, catalog: Catalog) -> Result<Self, Fault> {
        if !text(id) {
            return Err(Fault::Invalid);
        }
        catalog.validate()?;
        let bytes = size(&catalog)? + size(&id)? + 128;
        Ok(Self {
            id: id.into(),
            catalog,
            batches: Vec::new(),
            closed: false,
            bytes,
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, Fault> {
        if !self.closed {
            return Err(Fault::Invalid);
        }
        let e = Envelope::new(self);
        size(&e)?;
        serde_json::to_vec(&e).map_err(|_| Fault::Invalid)
    }
    pub fn decode(raw: &[u8]) -> Result<Self, Fault> {
        if raw.len() > MAX_FRAME {
            return Err(Fault::Exhausted);
        }
        let t = serde_json::from_slice::<Envelope<Self>>(raw)
            .map_err(|_| Fault::Invalid)?
            .open()?;
        if !t.closed || t.batches.is_empty() || t.batches.len() > 4096 || !text(&t.id) {
            return Err(Fault::Invalid);
        }
        let index = t.catalog.validate()?;
        for b in &t.batches {
            index.check(&t.catalog, b)?;
        }
        for pair in t.batches.windows(2) {
            pair[1].stamp.elapsed(&pair[0].stamp)?;
            if pair[1].sequence <= pair[0].sequence {
                return Err(Fault::Invalid);
            }
        }
        Ok(t)
    }
    /// Replay in a dedicated hub. Never send recorded observations to live acquisition.
    pub fn replay(&self, hub: &mut Hub, cancel: &Cancellation) -> Result<usize, Fault> {
        if !self.closed {
            return Err(Fault::Invalid);
        }
        cancel.check()?;
        if !hub.providers().is_empty() {
            return Err(Fault::Conflict);
        }
        let mut c = self.catalog.clone();
        for m in &mut c.metrics {
            m.verification = Verification::Recorded;
        }
        hub.register(c)?;
        for b in &self.batches {
            cancel.check()?;
            hub.ingest(b.clone())?;
        }
        Ok(self.batches.len())
    }
}
impl Recording for Tape {
    fn record(&mut self, id: &str, c: &Catalog, b: &Batch) -> Result<(), Fault> {
        if self.closed || id != self.id || c != &self.catalog {
            return Err(Fault::Conflict);
        }
        c.validate()?.check(c, b)?;
        if let Some(prev) = self.batches.last() {
            b.stamp.elapsed(&prev.stamp)?;
            if b.sequence <= prev.sequence {
                return Err(Fault::Conflict);
            }
        }
        let n = size(b)? + 1;
        if self.bytes + n > MAX_FRAME || self.batches.len() >= 4096 {
            return Err(Fault::Exhausted);
        }
        self.batches.push(b.clone());
        self.bytes += n;
        Ok(())
    }
    fn finish(&mut self, id: &str) -> Result<(), Fault> {
        if self.closed || id != self.id || self.batches.is_empty() {
            return Err(Fault::Invalid);
        }
        self.closed = true;
        Ok(())
    }
}
