//! Rust and JSON contracts for Sentinel v1. All durations are microseconds.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub const VERSION: u16 = 1;
pub const MAX_FRAME: usize = 8 * 1024 * 1024;
pub const MAX_SERIES: usize = 8192;
pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub version: u16,
    pub body: T,
}
impl<T> Envelope<T> {
    pub fn new(body: T) -> Self {
        Self {
            version: VERSION,
            body,
        }
    }
    pub fn open(self) -> Result<T, Fault> {
        if self.version != VERSION {
            return Err(Fault::Incompatible);
        }
        Ok(self.body)
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum Fault {
    Incompatible,
    Invalid,
    Unsupported,
    Unavailable,
    Dependency,
    Denied,
    Conflict,
    Exhausted,
    Cancelled,
    Timeout,
    Disconnected,
    Failed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Poll,
    Event,
    Stream,
    OnDemand,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    Available,
    Unsupported,
    Unavailable,
    Denied,
    Failed,
    Gone,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verification {
    Unverified,
    Synthetic,
    Recorded,
    Observed,
    HardwareVerified,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Physical,
    OperatingSystem,
    DriverReport,
    FirmwareEstimate,
    Derived,
    Modeled,
    Synthetic,
    Unspecified,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    System,
    CpuPackage,
    Core,
    LogicalProcessor,
    Gpu,
    Npu,
    Memory,
    Storage,
    Volume,
    Network,
    Display,
    Battery,
    Cooling,
    Sensor,
    Process,
    Thread,
}
/// Opaque, host-local anchors. A boot-local key must include the boot epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Persistent(String),
    Boot {
        boot: String,
        key: String,
    },
    Task {
        boot: String,
        id: u32,
        creation_ticks: String,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub local_id: String,
    pub kind: DeviceKind,
    pub anchor: Anchor,
    pub label: String,
    pub state: Capability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cadence {
    pub min_us: u64,
    pub default_us: u64,
    pub max_us: u64,
    pub stale_us: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Gauge,
    Cumulative { bits: u8, wraps: bool },
    Delta,
    Histogram,
    Enumeration,
    Boolean,
    Event,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Descriptor {
    /// Stable series ID within the provider, independent of enumeration order.
    pub id: String,
    pub original_id: String,
    pub device: String,
    pub taxonomy: String,
    /// Exact physical quantity, location, aggregation and window semantics.
    pub semantics: String,
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub unit: String,
    pub original_unit: String,
    pub source: String,
    pub class: Class,
    pub state: Capability,
    pub cadence: Cadence,
    pub verification: Verification,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub provider: String,
    pub provider_version: String,
    /// Changes on reinitialization or any descriptor/device change.
    pub generation: u64,
    pub modes: Vec<Mode>,
    pub dependencies: BTreeMap<String, Capability>,
    pub privileges: BTreeMap<String, Capability>,
    pub conflicts: Vec<String>,
    pub devices: Vec<Device>,
    pub metrics: Vec<Descriptor>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub state: Capability,
    pub last_fault: Option<Fault>,
    /// Redacted diagnostic codes and counters only.
    pub diagnostics: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Gauge(f64),
    /// Unsigned decimal strings preserve 64-bit counters in JavaScript.
    Count(String),
    Histogram {
        bounds: Vec<f64>,
        counts: Vec<String>,
    },
    Enumeration(String),
    Boolean(bool),
    Event(BTreeMap<String, String>),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Good,
    Missing,
    Stale,
    Reset,
    Wrapped,
    Unsupported,
    Unavailable,
    Invalid,
    Denied,
    Failed,
    Gone,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub id: String,
    pub value: Option<Value>,
    pub quality: Quality,
    pub uncertainty: Option<f64>,
    /// Time before the batch timestamp when this observation was made.
    pub age_us: u64,
    pub interval_us: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub boot: String,
    pub run: String,
    pub mono_us: u64,
    pub utc_us: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub provider: String,
    pub provider_version: String,
    pub generation: u64,
    pub sequence: u64,
    pub stamp: Stamp,
    pub gap: bool,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Initialize,
    Discover,
    Sample {
        ids: Vec<String>,
        stamp: Stamp,
    },
    Subscribe {
        mode: Mode,
        ids: Vec<String>,
    },
    /// Drain one bounded batch, or Idle when the subscription has no data.
    Next {
        stamp: Stamp,
    },
    Unsubscribe,
    Health,
    Recover,
    Shutdown,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Ready,
    Catalog(Catalog),
    Batch(Batch),
    Idle,
    Health(Health),
    Stopped,
}
pub type Response = Result<Reply, Fault>;

#[derive(Default, Clone)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn check(&self) -> Result<(), Fault> {
        if self.0.load(Ordering::Acquire) {
            Err(Fault::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// One serialized session per provider. Blocking or native adapters run in a worker.
pub trait Provider: Send {
    fn handle(&mut self, request: Request, cancel: &Cancellation) -> Response;
}

/// Consumer ports. Cursor is a host commit index, not a provider sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub run: String,
    pub from_us: u64,
    pub through_us: u64,
    pub provider: Option<String>,
    pub after: u64,
    pub limit: u16,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub cursor: u64,
    pub lost: u64,
    pub batches: Vec<Batch>,
}
pub trait Telemetry {
    fn providers(&self) -> Vec<String>;
    fn discover(&self, provider: &str) -> Result<&Catalog, Fault>;
    fn health(&self, provider: &str) -> Result<&Health, Fault>;
    fn live(&self, provider: &str, now: &Stamp) -> Result<Batch, Fault>;
    fn history(&self, window: &Window) -> Result<Page, Fault>;
    fn subscribe(&self, after: u64, limit: u16) -> Result<Page, Fault>;
    fn correlate(&self, window: &Window) -> Result<Page, Fault>;
}
/// Host-side management only. Never expose arbitrary commands or paths to the UI.
pub trait Management {
    fn manage(&mut self, provider: &str, request: Request, cancel: &Cancellation) -> Response;
}
pub trait Recording {
    fn record(&mut self, benchmark_id: &str, catalog: &Catalog, batch: &Batch)
        -> Result<(), Fault>;
    fn finish(&mut self, benchmark_id: &str) -> Result<(), Fault>;
}
