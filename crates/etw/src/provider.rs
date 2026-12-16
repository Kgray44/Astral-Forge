use super::*;
use std::collections::BTreeMap;

pub const NAME: &str = "windows.etw";
pub const EVENT: &str = "diagnostic.event";
const VERSION_ID: &str = env!("CARGO_PKG_VERSION");
const STALE: u64 = 30_000_000;

#[derive(Default, Debug, Serialize)]
pub struct Discovery {
    pub admin: Option<bool>,
    pub performance_log_user: Option<bool>,
    pub sources: BTreeMap<String, Capability>,
}

pub fn discover(profile: Profile) -> Discovery {
    #[cfg(windows)]
    {
        windows::discovery(profile)
    }
    #[cfg(not(windows))]
    {
        Discovery {
            sources: profile
                .sources()
                .iter()
                .map(|s| (format!("{:032x}", s.guid()), Capability::Unsupported))
                .collect(),
            ..Default::default()
        }
    }
}

pub(crate) fn capability(e: Fault) -> Capability {
    match e {
        Fault::Unsupported => Capability::Unsupported,
        Fault::Denied => Capability::Denied,
        Fault::Unavailable | Fault::Dependency | Fault::Cancelled => Capability::Unavailable,
        Fault::Disconnected => Capability::Gone,
        _ => Capability::Failed,
    }
}
pub(crate) fn validate_stamp(stamp: &Stamp) -> Result<(), Fault> {
    stamp.validate()?;
    if stamp.utc_us == 0 {
        return Err(Fault::Invalid);
    }
    Ok(())
}

pub(crate) type Codes = BTreeMap<String, u32>;
pub(crate) type ReadySignal = Box<dyn FnOnce() -> Result<(), Fault> + Send>;
type Record = fn(
    Config,
    &Cancellation,
    &dyn Fn() -> Stamp,
    &mut Codes,
    Option<ReadySignal>,
    Option<&mut diagnostic::FullFaults>,
) -> Result<timeline::Capture, Fault>;

/// Use on a dedicated Sentinel worker. Subscribe collects one bounded window
/// before returning. Next drains it without starting another session.
pub struct Diagnostics {
    config: Config,
    now: Box<dyn Fn() -> Stamp + Send>,
    backend: Option<Record>,
    pub(crate) signal: Option<ReadySignal>,
    pub(crate) full_faults: Option<diagnostic::FullFaults>,
    health: Health,
    generation: u64,
    sequence: u64,
    origin: Option<Stamp>,
    last: Option<Stamp>,
    discovery: Discovery,
    capture: Option<timeline::Capture>,
}
impl Diagnostics {
    /// Inventory only. A native recording requires fresh session authorization.
    pub fn new(
        config: Config,
        host_clock: impl Fn() -> Stamp + Send + 'static,
    ) -> Result<Self, Fault> {
        config.validate()?;
        Ok(Self {
            config,
            now: Box::new(host_clock),
            backend: None,
            signal: None,
            full_faults: None,
            health: Health {
                state: Capability::Unavailable,
                last_fault: None,
                diagnostics: BTreeMap::new(),
            },
            generation: 0,
            sequence: 0,
            origin: None,
            last: None,
            discovery: Discovery::default(),
            capture: None,
        })
    }
    /// Arm one attempt in a dedicated worker routing --etw-lease to run_lease.
    /// The host must admit this exact budget through T0 before Subscribe, keep
    /// the outer machine lease through cleanup, and cancel on revocation.
    pub fn for_session(
        config: Config,
        host_clock: impl Fn() -> Stamp + Send + 'static,
        conditions: &astral_sentinel::admission::Conditions,
    ) -> Result<(Self, astral_sentinel::admission::Budget), Fault> {
        let budget = config.budget()?;
        if !conditions.visible_stop
            || !conditions.watchdog
            || !budget.activities.is_subset(&conditions.approved)
        {
            return Err(Fault::Denied);
        }
        #[cfg(windows)]
        {
            let mut worker = Self::new(config, host_clock)?;
            worker.backend = Some(windows::guarded_record);
            Ok((worker, budget))
        }
        #[cfg(not(windows))]
        {
            drop(host_clock);
            Err(Fault::Unsupported)
        }
    }

    /// Numeric operation results, including failed/partially completed sessions.
    pub fn health(&self) -> &Health {
        &self.health
    }

    pub fn summary(&self) -> Option<&Summary> {
        self.capture.as_ref().map(|c| &c.summary)
    }
    pub fn discovery(&self) -> &Discovery {
        &self.discovery
    }
    fn catalog(&self, stamp: &Stamp) -> Catalog {
        let sources = self
            .config
            .profile
            .sources()
            .iter()
            .map(|s| format!("{:032x}/{:?}", s.guid(), s.filter().1))
            .collect::<Vec<_>>()
            .join(" ");
        let state = self
            .discovery
            .sources
            .values()
            .find(|s| **s != Capability::Available)
            .copied()
            .unwrap_or(Capability::Available);
        // Report verified token membership only. Provider and system logger
        // ACLs are determined on Subscribe and reflected in Health.
        let mut privileges = BTreeMap::new();
        if self.discovery.admin == Some(true) {
            privileges.insert("token.administrator".into(), Capability::Available);
        }
        if self.discovery.performance_log_user == Some(true) {
            privileges.insert("token.performance_log_user".into(), Capability::Available);
        }
        let descriptor=Descriptor{
            id: EVENT.into(), original_id: sources, device: "host".into(),
            taxonomy: "diagnostics.timeline".into(),
            semantics: "One filtered event. QPC ticks and frequency retained, host time rounded down to us. derived_* fields describe within-window associations only.".into(),
            name: format!("{:?} events", self.config.profile),
            description: "Opt-in bounded diagnostic window. A gap invalidates continuity.".into(),
            kind: Kind::Event, unit: "event".into(), original_unit: "event".into(),
            source: "Windows ETW real-time event record".into(), class: Class::OperatingSystem, state,
            cadence: Cadence{min_us:1,default_us:1,max_us:STALE,stale_us:STALE},
            verification: Verification::Unverified,
        };
        Catalog {
            provider: NAME.into(),
            provider_version: VERSION_ID.into(),
            generation: self.generation,
            modes: vec![Mode::Event],
            dependencies: self.discovery.sources.clone(),
            privileges,
            conflicts: vec![EXCLUSIVE.into()],
            devices: vec![Device {
                local_id: "host".into(),
                kind: DeviceKind::System,
                anchor: Anchor::Boot {
                    boot: stamp.boot.clone(),
                    key: "system".into(),
                },
                label: "Windows host".into(),
                state,
            }],
            metrics: vec![descriptor],
        }
    }
    fn fail(&mut self, e: Fault) -> Response {
        self.backend = None;
        self.health.last_fault = Some(e);
        self.health.state = capability(e);
        self.capture = None;
        Err(e)
    }
    fn subscribe(&mut self, cancel: &Cancellation) -> Response {
        if self.capture.is_some() {
            return Err(Fault::Conflict);
        }
        let Some(stamp) = &self.origin else {
            return Err(Fault::Unavailable);
        };
        // Authorization is consumed even on a native denial. Recover, Initialize,
        // and Unsubscribe cannot arm another session.
        self.health.diagnostics.clear();
        let Some(record) = self.backend.take() else {
            return self.fail(if cfg!(windows) {
                Fault::Denied
            } else {
                Fault::Unsupported
            });
        };
        let result = record(
            self.config,
            cancel,
            self.now.as_ref(),
            &mut self.health.diagnostics,
            self.signal.take(),
            self.full_faults.as_mut(),
        );
        match result {
            Err(e) => self.fail(e),
            Ok(c) => {
                if c.start.boot != stamp.boot
                    || c.start.run != stamp.run
                    || c.start.mono_us < stamp.mono_us
                {
                    return self.fail(Fault::Incompatible);
                }
                let s = &c.summary;
                self.health.diagnostics.extend([
                    (String::from("retained"), s.retained),
                    ("events_lost".into(), s.loss.events),
                    ("buffers_lost".into(), s.loss.realtime_buffers),
                    ("dropped".into(), s.loss.dropped),
                    ("rejected".into(), s.loss.rejected),
                    ("rotated".into(), s.loss.rotated),
                    ("clock_step".into(), s.loss.clock_step.into()),
                ]);
                self.capture = Some(c);
                Ok(Reply::Ready)
            }
        }
    }
    fn next(&mut self, stamp: Stamp) -> Response {
        validate_stamp(&stamp)?;
        let c = self.capture.as_mut().ok_or(Fault::Conflict)?;
        if stamp.boot != c.start.boot || stamp.run != c.start.run {
            return Err(Fault::Incompatible);
        }
        let Some(row) = c.rows.front() else {
            return Ok(Reply::Idle);
        };
        if self.sequence >= MAX_SAFE_INTEGER {
            return Err(Fault::Exhausted);
        }
        let age = stamp
            .mono_us
            .checked_sub(row.mono_us)
            .filter(|a| *a <= stamp.utc_us)
            .ok_or(Fault::Invalid)?;
        if self
            .last
            .as_ref()
            .is_some_and(|s| stamp.mono_us < s.mono_us)
        {
            return Err(Fault::Invalid);
        }
        let row = c.rows.pop_front().ok_or(Fault::Failed)?;
        let stale = age >= STALE;
        let discontinuity = stamp.discontinuity(&c.start);
        self.sequence += 1;
        self.last = Some(stamp.clone());
        Ok(Reply::Batch(Batch {
            provider: NAME.into(),
            provider_version: VERSION_ID.into(),
            generation: self.generation,
            sequence: self.sequence,
            stamp,
            gap: row.gap || stale || discontinuity,
            samples: vec![Sample {
                id: EVENT.into(),
                value: (!stale).then_some(Value::Event(row.fields)),
                quality: if stale { Quality::Stale } else { Quality::Good },
                age_us: age,
                interval_us: 0,
                uncertainty: None,
            }],
        }))
    }
}
impl Provider for Diagnostics {
    fn handle(&mut self, request: Request, cancel: &Cancellation) -> Response {
        match request {
            Request::Health => Ok(Reply::Health(self.health.clone())),
            Request::Shutdown => {
                self.backend = None;
                self.origin = None;
                self.capture = None;
                self.last = None;
                self.health.state = Capability::Unavailable;
                Ok(Reply::Stopped)
            }
            Request::Unsubscribe => {
                self.backend = None;
                self.capture = None;
                Ok(Reply::Ready)
            }
            _ if cancel.check().is_err() => self.fail(Fault::Cancelled),
            Request::Initialize | Request::Recover => {
                if request == Request::Recover || self.origin.is_some() {
                    self.backend = None;
                }
                if self.capture.is_some() {
                    return Err(Fault::Conflict);
                }
                if self.generation >= MAX_SAFE_INTEGER {
                    return Err(Fault::Exhausted);
                }
                let stamp = (self.now)();
                validate_stamp(&stamp)?;
                self.discovery = discover(self.config.profile);
                self.generation += 1;
                self.sequence = 0;
                self.last = None;
                self.origin = Some(stamp);
                self.health = Health {
                    state: self
                        .discovery
                        .sources
                        .values()
                        .find(|s| **s != Capability::Available)
                        .copied()
                        .unwrap_or(Capability::Available),
                    last_fault: None,
                    diagnostics: BTreeMap::new(),
                };
                Ok(Reply::Ready)
            }
            _ if self.origin.is_none() => Err(Fault::Unavailable),
            Request::Discover => Ok(Reply::Catalog(
                self.catalog(self.origin.as_ref().ok_or(Fault::Unavailable)?),
            )),
            _ if self.health.last_fault.is_some() => {
                Err(self.health.last_fault.unwrap_or(Fault::Failed))
            }
            Request::Subscribe {
                mode: Mode::Event,
                ids,
            } => {
                if ids != [EVENT] {
                    return Err(Fault::Invalid);
                }
                self.subscribe(cancel)
            }
            Request::Next { stamp } => self.next(stamp),
            _ => Err(Fault::Unsupported),
        }
    }
}
/// Entry point for the recovery child, never takes a target name or ID.
#[cfg(windows)]
pub fn run_lease(ms: u32) -> Result<(), Fault> {
    windows::monitor(ms)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
