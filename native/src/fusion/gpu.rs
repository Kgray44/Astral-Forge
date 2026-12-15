//! The opt-in profile uses only committed PnP and graphics-only DXCore frames.
//! T3's bound worker independently rechecks the power epoch around native calls.
use super::*;

pub(super) const SUMMARY: &str = "graphics.engines.summary";
pub(super) const PERIOD: u64 = 2 * SECOND;
const STATE: &str = "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState";
const TIME: &str = ".AdapterEngineRunningTimeMicroseconds";
const NODES: &str = "DXCore.PhysicalAdapterCount";
const IDENTITY: [(&str, &str); 3] = [
    ("DXCore.HardwareIDParts.vendorID", "vendor_id"),
    ("DXCore.HardwareIDParts.deviceID", "device_id"),
    ("DXCore.IsIntegrated", "integrated"),
];

#[derive(Default)]
pub(super) struct Gate {
    dx: DxState,
    require_aero_pair: bool,
    expected: Option<BTreeMap<String, String>>,
    power: Option<Batch>,
    armed: bool,
    pub(super) previous: Option<Batch>,
    pub(super) lease: Option<u64>,
    pub(super) due: u64,
}

fn good<'a>(b: &'a Batch, id: &str) -> Option<&'a Value> {
    b.samples
        .iter()
        .find(|s| s.id == id && s.quality == Quality::Good && s.age_us == 0)?
        .value
        .as_ref()
}

// Read only the cached product family for explicit Graphics selection. No
// serial number, model string or persistent host identity enters telemetry.
fn aero_or_unknown() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut name = [0u16; 128];
    let mut bytes = std::mem::size_of_val(&name) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows_sys::w!(r"HARDWARE\DESCRIPTION\System\BIOS"),
            windows_sys::w!("SystemProductName"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            name.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != 0 {
        return true;
    }
    let model = String::from_utf16_lossy(&name).to_ascii_uppercase();
    let model: String = model.chars().filter(char::is_ascii_alphanumeric).collect();
    model.contains("AEROX16")
        || matches!(
            model.as_str(),
            "" | "SYSTEMPRODUCTNAME" | "DEFAULTSTRING" | "TOBEFILLEDBYOEM"
        )
}

impl Gate {
    pub(super) fn for_profile(profile: Profile) -> Self {
        Self {
            require_aero_pair: profile == Profile::Graphics && aero_or_unknown(),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(super) fn aero_fixture() -> Self {
        Self {
            require_aero_pair: true,
            ..Self::default()
        }
    }

    // A rediscovery or sleep must never establish a smaller baseline. Pin
    // boot-local PCI keys and labels even if a complete board set is asleep.
    fn expected_displays(&mut self, cat: &Catalog) -> bool {
        let displays: BTreeMap<_, _> = cat
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Gpu)
            .map(|d| (d.local_id.clone(), d.label.clone()))
            .collect();
        if displays.is_empty() || displays.keys().any(|key| !key.starts_with("pci.")) {
            return false;
        }
        if let Some(expected) = &self.expected {
            return expected == &displays;
        }
        if self.require_aero_pair {
            // On this host the AMD driver may report only a generic Radeon label.
            let amd = displays.iter().any(|(k, label)| {
                k.starts_with("pci.4098.") && label.to_ascii_lowercase().contains("radeon")
            });
            let nvidia = displays.iter().any(|(k, label)| {
                k.starts_with("pci.4318.") && label.to_ascii_lowercase().contains("5070 laptop")
            });
            if !amd || !nvidia {
                return false;
            }
        }
        self.expected = Some(displays);
        true
    }

    pub(super) fn reset(&mut self) {
        self.power = None;
        self.armed = false;
    }

    pub(super) fn observe(&mut self, cat: &Catalog, b: &Batch) {
        let mut displays = cat.devices.iter().filter(|d| d.kind == DeviceKind::Gpu);
        if cat.provider != Source::Pnp.id() || cat.validate().and_then(|i| i.check(cat, b)).is_err()
            || !self.expected_displays(cat)
            || !displays.all(|d| {
                let key = &d.local_id;
                let id = format!("{key}/{STATE}");
                key.starts_with("pci.")
                    && matches!(&d.anchor, Anchor::Boot { boot, key: k } if boot == &b.stamp.boot && k == key)
                    && cat.metrics.iter().any(|m| m.device == *key && m.id == id && m.original_id == STATE)
                    && matches!(good(b, &id), Some(Value::Enumeration(v)) if v == "D0")
            })
        {
            self.reset();
            return;
        }
        // A first frame (including a stream-start gap) can only seed a pair.
        self.armed = self.power.as_ref().is_some_and(|old| {
            !b.stamp.discontinuity(&old.stamp)
                && spacing_us(old, b).is_some_and(|dt| (PERIOD..2 * PERIOD).contains(&dt))
        });
        self.power = Some(b.clone());
    }

    pub(super) fn fresh(&self, now: &Stamp) -> bool {
        self.armed
            && self.power.as_ref().is_some_and(|b| {
                !now.discontinuity(&b.stamp)
                    && now.elapsed(&b.stamp).is_ok_and(|dt| dt < 2 * PERIOD)
            })
    }

    // Never race the two workers in Runtime::tick_records, even after a late tick.
    pub(super) fn between_polls(&self, now: &Stamp) -> bool {
        self.fresh(now)
            && self
                .power
                .as_ref()
                .is_some_and(|b| now.mono_us - b.stamp.mono_us < PERIOD)
    }

    pub(super) fn summarize(
        &mut self,
        cat: &Catalog,
        b: &Batch,
    ) -> Result<(Catalog, Batch), Fault> {
        if !self.fresh(&b.stamp) || cat.provider != Source::Engines.id() {
            return Err(Fault::Denied);
        }
        let power = self.power.as_ref().ok_or(Fault::Denied)?;
        cat.validate()?.check(cat, b)?;
        if b.samples.iter().any(|s| s.age_us != 0) {
            return Err(Fault::Unavailable);
        }
        let activity = if let Some(old) = &self.previous {
            if spacing_us(old, b).is_none_or(|dt| !(PERIOD..3 * SECOND).contains(&dt)) {
                return Err(Fault::Unavailable);
            }
            Some(astral_gpu::activity::utilization(cat, old, b)?.1)
        } else {
            None
        };
        if cat
            .metrics
            .iter()
            .any(|d| selected(d) && d.id != format!("{}/{}", d.device, d.original_id))
        {
            return Err(Fault::Incompatible);
        }
        let mut summary = cat.clone();
        summary.provider = SUMMARY.into();
        summary.conflicts.clear(); // Pure derivation. The worker holds dxcore.engines.
        summary.modes = vec![Mode::Poll];
        summary.metrics.clear();
        let mut batch = b.clone();
        batch.provider = SUMMARY.into();
        batch.samples.clear();
        for device in &cat.devices {
            let key = &device.local_id;
            if device.kind != DeviceKind::Gpu
                || !matches!(&device.anchor, Anchor::Boot { boot, key: k } if boot == &b.stamp.boot && k == key)
                || !key
                    .strip_prefix("luid.")
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_some_and(|n| n != 0 && *key == format!("luid.{n}"))
            {
                return Err(Fault::Incompatible);
            }
            for (original, suffix) in IDENTITY {
                let id = format!("{key}/{original}");
                let mut d = cat
                    .metrics
                    .iter()
                    .find(|m| m.id == id && m.device == *key && m.original_id == original)
                    .ok_or(Fault::Incompatible)?
                    .clone();
                let mut s = b
                    .samples
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or(Fault::Unavailable)?
                    .clone();
                let v = good(b, &id).ok_or(Fault::Unavailable)?;
                if self
                    .previous
                    .as_ref()
                    .is_some_and(|old| good(old, &id) != Some(v))
                {
                    return Err(Fault::Incompatible);
                }
                match v {
                    Value::Boolean(_) if suffix == "integrated" => {}
                    Value::Gauge(n)
                        if suffix != "integrated"
                            && n.fract() == 0.
                            && (1.0..65535.).contains(n) =>
                    {
                        // Vendor presence is a sanity check, never a PCI-to-LUID join.
                        if suffix == "vendor_id" && !power.samples.iter().any(|p| {
                            p.id.starts_with(&format!("pci.{}.", *n as u32)) && p.id.ends_with(STATE)
                                && matches!(&p.value, Some(Value::Enumeration(state)) if state == "D0")
                        }) {
                            return Err(Fault::Incompatible);
                        }
                    }
                    _ => return Err(Fault::Invalid),
                }
                d.id = format!("{key}/{suffix}");
                s.id.clone_from(&d.id);
                d.source = "dxcore".into();
                d.cadence.default_us = PERIOD;
                summary.metrics.push(d);
                batch.samples.push(s);
            }
            let (busy, complete) = busiest(key, b, activity.as_ref());
            for (suffix, name, unit, kind, value) in [
                (
                    "busiest_engine_pct",
                    "Busiest observed engine",
                    "%",
                    Kind::Gauge,
                    busy.map(Value::Gauge),
                ),
                (
                    "complete",
                    "All enumerated engines measured",
                    "bool",
                    Kind::Boolean,
                    Some(Value::Boolean(complete)),
                ),
            ] {
                let id = format!("{key}/{suffix}");
                summary.metrics.push(Descriptor {
                    id: id.clone(),
                    device: key.clone(),
                    original_id: "DXCore.AdapterEngineRunningTimeMicroseconds".into(),
                    original_unit: "us".into(),
                    unit: unit.into(),
                    taxonomy: "gpu".into(),
                    name: name.into(),
                    description: "Graphics-only DXCore engine running time counters".into(),
                    semantics: format!("{name} on {key} over adjacent samples. Maximum valid running-time delta divided by elapsed time. Partial coverage may understate activity."),
                    source: "dxcore".into(),
                    class: Class::Derived,
                    kind,
                    state: Capability::Available,
                    verification: Verification::Unverified,
                    cadence: Cadence { min_us: PERIOD, default_us: PERIOD, max_us: PERIOD, stale_us: 3 * SECOND },
                });
                batch.samples.push(Sample {
                    id,
                    quality: if value.is_some() {
                        Quality::Good
                    } else {
                        Quality::Missing
                    },
                    value,
                    age_us: 0,
                    interval_us: self
                        .previous
                        .as_ref()
                        .and_then(|old| spacing_us(old, b))
                        .unwrap_or(0),
                    uncertainty: None,
                });
            }
        }
        summary.validate()?.check(&summary, &batch)?;
        self.previous = Some(b.clone());
        Ok((summary, batch))
    }
}

// Restrict the active set to identity, topology and counters. Never truncate a
// device at the 64-lane boundary or treat an absent counter as an idle engine.
fn selected(m: &Descriptor) -> bool {
    let id = m.original_id.as_str();
    id == NODES
        || id.ends_with(".AdapterEngineCount")
        || id.ends_with(TIME)
        || IDENTITY.iter().any(|(field, _)| id == *field)
}

// Only valid adjacent counters participate. Missing topology still allows a
// partial result, but cannot certify that the busiest queue was observed.
fn busiest(key: &str, b: &Batch, activity: Option<&Batch>) -> (Option<f64>, bool) {
    let Some(activity) = activity else {
        return (None, false);
    };
    let count = |id: &str| match good(b, id) {
        Some(Value::Gauge(n)) if n.fract() == 0. && (1.0..=128.).contains(n) => Some(*n as usize),
        _ => None,
    };
    let expected = count(&format!("{key}/{NODES}")).and_then(|nodes| {
        (0..nodes)
            .map(|i| count(&format!("{key}/DXCore.node[{i}].AdapterEngineCount")))
            .sum::<Option<usize>>()
    });
    let prefix = format!("{key}/DXCore.node[");
    let suffix = format!("{TIME}/busy");
    let mut maximum: Option<f64> = None;
    let mut total = 0;
    let mut valid = 0;
    for s in &activity.samples {
        if !s.id.starts_with(&prefix) || !s.id.ends_with(&suffix) {
            continue;
        }
        total += 1;
        if let (Quality::Good, Some(Value::Gauge(pct))) = (s.quality, &s.value) {
            maximum = Some(maximum.map_or(*pct, |old| old.max(*pct)));
            valid += 1;
        }
    }
    (
        maximum,
        total > 0 && total == valid && expected == Some(total),
    )
}

impl Fusion {
    pub(super) fn gpu_period(&self, src: Source) -> u64 {
        if self.selection.profile == Profile::Graphics
            && matches!(src, Source::Pnp | Source::Engines)
        {
            PERIOD
        } else {
            src.period() * SECOND
        }
    }

    pub(super) fn may_open_engines(&self) -> bool {
        self.selection.profile == Profile::Graphics
            && self.active.contains_key(&Source::Pnp)
            && self.gpu.between_polls(&self.stamp)
            && !self.adaptive.context.resource_pressure
            && !self.adaptive.context.thermal_pressure
            && self.cancel.check().is_ok()
    }

    pub(super) fn power_target(&self) -> Result<String, Fault> {
        self.power_deadline()?;
        let mut targets = self
            .gpu
            .expected
            .as_ref()
            .ok_or(Fault::Unavailable)?
            .keys()
            .filter(|key| key.starts_with("pci.4318."));
        let target = targets.next().ok_or(Fault::Unavailable)?;
        if targets.next().is_some() {
            return Err(Fault::Conflict);
        }
        astral_gpu::power::address(target)?;
        Ok(target.clone())
    }

    pub(super) fn power_deadline(&self) -> Result<u64, Fault> {
        if !self.may_open_engines() || self.trace.is_some() {
            return Err(Fault::Denied);
        }
        let deadline = self
            .gpu
            .power
            .as_ref()
            .ok_or(Fault::Unavailable)?
            .stamp
            .mono_us
            .checked_add(PERIOD)
            .ok_or(Fault::Invalid)?;
        if metrics::ticks() * 1000 >= deadline {
            return Err(Fault::Unavailable);
        }
        Ok(deadline)
    }

    pub(super) fn clear_engines(&mut self) {
        self.close_dxgi(None);
        if let Some(id) = self.gpu.lease.take() {
            self.host.release_host(id);
        }
        self.gpu.previous = None;
        self.projection.forget(SUMMARY);
    }

    pub(super) fn hold_engines(&mut self) {
        if self.active.contains_key(&Source::Engines) {
            self.retire(Source::Engines, Fault::Unavailable);
            // A power hold is lifted by fresh evidence. Keep failure backoff
            // for actual worker faults and denied T0 reservations.
            self.retry.remove(&Source::Engines);
        }
    }

    pub(super) fn screen_engines(&mut self, c: &Conditions, pressure: bool) {
        if self
            .gpu
            .dx
            .expires
            .is_some_and(|end| end <= self.stamp.mono_us + PERIOD)
        {
            self.close_dxgi(Some(Fault::Disconnected));
        }
        if !self.gpu.fresh(&self.stamp) {
            if self.gpu.armed {
                self.gpu.reset();
            }
            self.hold_engines();
        } else if self.windows_held(c, pressure)
            || self.cancel.check().is_err()
            || self
                .gpu
                .lease
                .is_some_and(|id| !self.host.host_valid(id, c))
            || (self.stamp.mono_us >= self.gpu.due && !self.gpu.between_polls(&self.stamp))
        {
            self.hold_engines();
        }
    }

    pub(super) fn commit_engines(&mut self, c: &Conditions, raw: &Record) -> Result<Record, Fault> {
        self.cancel.check()?;
        let lease = self.gpu.lease.ok_or(Fault::Denied)?;
        let (cat, b) = self.gpu.summarize(&raw.catalog, &raw.batch)?;
        let cursor = self.host.publish(lease, c, cat, b)?;
        self.gpu.due = self.stamp.mono_us + PERIOD;
        self.record(cursor)
    }

    pub(super) fn summary_state(&self) -> ProviderState {
        let mut r = row(
            SUMMARY,
            Source::Engines.id(),
            "Waiting for fresh D0 and engine counters",
        );
        r.policy_us = Some(PERIOD);
        if let Some(projected) = self.projection.current.get(SUMMARY) {
            let now = metrics::ticks() * 1000;
            if self
                .gpu
                .power
                .as_ref()
                .is_some_and(|b| now.saturating_sub(b.stamp.mono_us) < 2 * PERIOD)
                && self
                    .gpu
                    .previous
                    .as_ref()
                    .is_some_and(|b| now.saturating_sub(b.stamp.mono_us) < 3 * SECOND)
                && self.gpu.fresh(&self.stamp)
            {
                r.status = "Active".into();
                r.spacing_us = projected.spacing_us;
                r.metrics = self
                    .host
                    .hub()
                    .discover(SUMMARY)
                    .map_or(0, |c| c.metrics.len());
                r.health = self.host.hub().health(SUMMARY).ok().cloned();
            } else {
                r.status = "Stale".into();
            }
        }
        r
    }
}

// The adapter-wide DXCore gauges are distinct from DXGI's per-process budget.
// Reserve all identity, topology and duty lanes before optional fields. If
// mandatory lanes alone exceed the cap Fusion refuses the entire catalog.
pub(super) fn selected_in(cat: &Catalog, m: &Descriptor) -> bool {
    fn priority(m: &Descriptor) -> u8 {
        if selected(m) {
            0
        } else if m.original_id.contains(".AdapterMemoryUsageBytes.") {
            1
        } else if m.original_id.ends_with("FrequencyHertz") {
            2
        } else {
            3
        }
    }
    if selected(m) {
        return true;
    }
    let order = (priority(m), &m.id);
    cat.metrics
        .iter()
        .filter(|d| d.state == Capability::Available && (priority(d), &d.id) < order)
        .take(64)
        .count()
        < 64
}

const DXGI: &str = "graphics.dxgi";
const DX_PERIOD: u64 = 60 * SECOND;
const DX_TIMEOUT: u64 = 350_000;
const DX_CATALOG: usize = 1 << 20;
// Shared across profile switches, failures, disconnects and new Fusion epochs.
// Tests use a private clock slot. The controller also enforces its own floors.
static LAST_DXGI: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) fn claim(slot: &mut Option<Instant>, now: Instant) -> bool {
    if slot
        .is_some_and(|last| now.saturating_duration_since(last) < Duration::from_micros(DX_PERIOD))
    {
        return false;
    }
    *slot = Some(now);
    true
}

#[derive(Default)]
struct DxState {
    expires: Option<u64>,
    next: u64,
    fault: Option<Fault>,
    last: Option<u64>,
    // Shared only with the one bound worker. A new deadline is supplied
    // from the current committed PnP frame before each isolated snapshot.
    deadline: Arc<std::sync::atomic::AtomicU64>,
}

#[derive(Default)]
pub(super) struct Identity {
    boot: String,
    adapters: BTreeMap<String, (u32, u32)>,
    pci: std::collections::BTreeSet<String>,
}

impl Gate {
    pub(super) fn identity(&self) -> Result<Identity, Fault> {
        let b = self.previous.as_ref().ok_or(Fault::Unavailable)?;
        let mut identity = Identity {
            boot: b.stamp.boot.clone(),
            ..Default::default()
        };
        identity.pci.extend(
            self.expected
                .as_ref()
                .ok_or(Fault::Unavailable)?
                .keys()
                .cloned(),
        );
        for s in &b.samples {
            let Some(key) = s.id.strip_suffix("/DXCore.HardwareIDParts.vendorID") else {
                continue;
            };
            let number =
                |field: &str| match good(b, &format!("{key}/DXCore.HardwareIDParts.{field}")) {
                    Some(Value::Gauge(n)) if n.fract() == 0. && (1.0..65535.).contains(n) => {
                        Ok(*n as u32)
                    }
                    _ => Err(Fault::Invalid),
                };
            identity
                .adapters
                .insert(key.into(), (number("vendorID")?, number("deviceID")?));
        }
        if identity.adapters.is_empty() || identity.adapters.len() != identity.pci.len() {
            return Err(Fault::Incompatible);
        }
        Ok(identity)
    }
}

impl Identity {
    pub(super) fn catalog(&self, c: &Catalog) -> Result<(), Fault> {
        if c.provider != DXGI
            || c.metrics.len() > 256
            || !c.modes.contains(&Mode::OnDemand)
            || serde_json::to_vec(c).map_err(|_| Fault::Invalid)?.len() > DX_CATALOG
            || c.metrics
                .iter()
                .filter(|d| d.state == Capability::Available)
                .count()
                > 64
        {
            return Err(Fault::Exhausted);
        }
        c.validate()?;
        let mut seen = 0;
        for d in c.devices.iter().filter(|d| d.kind == DeviceKind::Gpu) {
            if d.state != Capability::Available
                || !self.adapters.contains_key(&d.local_id)
                || !matches!(&d.anchor, Anchor::Boot { boot, key } if *boot == self.boot && *key == d.local_id)
            {
                return Err(Fault::Incompatible);
            }
            seen += 1;
        }
        if seen != self.adapters.len()
            || c.metrics.iter().any(|d| {
                !matches!(d.kind, Kind::Boolean | Kind::Gauge | Kind::Enumeration)
                    || d.id.split_once('/').is_none_or(|(k, field)| {
                        !self.adapters.contains_key(k) || field != d.original_id
                    })
            })
        {
            return Err(Fault::Incompatible);
        }
        for key in self.adapters.keys() {
            for field in [
                "DXGI_ADAPTER_DESC1.VendorId",
                "DXGI_ADAPTER_DESC1.DeviceId",
                "KMTQAITYPE_ADAPTERADDRESS",
            ] {
                if !c.metrics.iter().any(|d| {
                    d.device == *key && d.original_id == field && d.state == Capability::Available
                }) {
                    return Err(Fault::Unavailable);
                }
            }
        }
        Ok(())
    }

    pub(super) fn verify(&self, b: &Batch) -> Result<(), Fault> {
        if b.provider != DXGI || b.stamp.boot != self.boot {
            return Err(Fault::Incompatible);
        }
        let mut unmatched = self.pci.clone();
        for (key, &(vendor, device)) in &self.adapters {
            for (field, expected) in [("VendorId", vendor), ("DeviceId", device)] {
                if good(b, &format!("{key}/DXGI_ADAPTER_DESC1.{field}"))
                    != Some(&Value::Gauge(f64::from(expected)))
                {
                    return Err(Fault::Incompatible);
                }
            }
            let Some(Value::Enumeration(bus)) =
                good(b, &format!("{key}/KMTQAITYPE_ADAPTERADDRESS"))
            else {
                return Err(Fault::Unavailable);
            };
            if !unmatched.remove(&format!("pci.{vendor}.0.{bus}")) {
                return Err(Fault::Incompatible);
            }
        }
        if !unmatched.is_empty() {
            return Err(Fault::Incompatible);
        }
        Ok(())
    }
}

// Validate cross-provider identity and rediscovery flags before T0 commits
// the reply. The inner T3 binding still checks the power epoch on both sides.
struct CheckedDxgi<P> {
    inner: P,
    identity: Identity,
    deadline: Arc<std::sync::atomic::AtomicU64>,
}
impl<P: Provider> Provider for CheckedDxgi<P> {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let reading = matches!(r, Request::Discover | Request::Sample { .. });
        let deadline = self.deadline.load(Ordering::Acquire);
        if reading && metrics::ticks() * 1000 + 2 * DX_TIMEOUT >= deadline {
            return Err(Fault::Timeout);
        }
        if reading {
            *LAST_DXGI.lock().map_err(|_| Fault::Failed)? = Some(Instant::now());
        }
        let reply = self.inner.handle(r, cancel)?;
        match &reply {
            Reply::Catalog(c) => self.identity.catalog(c)?,
            Reply::Batch(b) => {
                self.identity.verify(b)?;
                match self.inner.handle(Request::Health, cancel)? {
                    Reply::Health(h)
                        if h.state == Capability::Available
                            && h.diagnostics.get("rediscover") == Some(&0) => {}
                    _ => return Err(Fault::Incompatible),
                }
            }
            _ => {}
        }
        if reading && (cancel.check().is_err() || metrics::ticks() * 1000 >= deadline) {
            return Err(Fault::Timeout);
        }
        Ok(reply)
    }
}

impl Fusion {
    pub(super) fn dx_connected(&mut self) {
        self.gpu.dx.expires = Some(self.stamp.mono_us + TTL);
        self.gpu.dx.fault = None;
    }

    fn close_dxgi(&mut self, fault: Option<Fault>) {
        if self.gpu.dx.expires.take().is_some() {
            let _ = self.host.disconnect(DXGI);
        }
        self.gpu.dx.last = None;
        self.gpu.dx.fault = fault;
        self.projection.forget(DXGI);
    }

    // All three worker catalogs are capped at 1 MiB and 64 scalar values
    // each. Core has already been delivered. Count it and the derived stream
    // too, reserving one extra 256 KiB scalar payload per worker/summary.
    pub(super) fn dx_room(&self, extra: Option<&Catalog>) -> Result<(), Fault> {
        // Leave room for the serial PCI-bound power and temperature snapshot.
        let mut series = astral_gpu::power::FIELD_COUNT + extra.map_or(256, |c| c.metrics.len());
        let mut bytes = match extra {
            Some(c) => serde_json::to_vec(c).map_err(|_| Fault::Invalid)?.len(),
            None => DX_CATALOG,
        };
        for p in [CORE, Source::Pnp.id(), Source::Engines.id(), SUMMARY] {
            let cat = self.host.hub().discover(p)?;
            series += cat.metrics.len();
            bytes += serde_json::to_vec(cat).map_err(|_| Fault::Invalid)?.len();
        }
        if series > self.policy.series || bytes + (64 << 10) + 4 * (256 << 10) > 12 << 20 {
            return Err(Fault::Exhausted);
        }
        Ok(())
    }

    fn dx_attempt(&mut self, c: &Conditions) -> Result<Option<Record>, Fault> {
        let source = astral_gpu::Source::Graphics;
        let opening = self.gpu.dx.expires.is_none();
        let catalog = if opening {
            None
        } else {
            Some(self.host.hub().discover(DXGI)?)
        };
        self.dx_room(catalog)?;
        let identity = self.gpu.identity()?;
        if let Some(cat) = catalog {
            identity.catalog(cat)?;
        }
        let budget = source.budget(DX_PERIOD, TTL, 64)?;
        let now = self.clock.stamp(metrics::now(), metrics::ticks());
        if !self.gpu.between_polls(&now) || now.discontinuity(&self.stamp) {
            return Err(Fault::Unavailable);
        }
        let deadline = self
            .gpu
            .power
            .as_ref()
            .ok_or(Fault::Unavailable)?
            .stamp
            .mono_us
            + PERIOD;
        if now.mono_us + 2 * DX_TIMEOUT >= deadline {
            return Ok(None);
        }
        self.stamp = now;
        self.leases(c)?;
        if !self.may_open_engines()
            || !self.active.contains_key(&Source::Engines)
            || !self.gpu.lease.is_some_and(|id| self.host.host_valid(id, c))
            || self.windows_held(c, false)
            || self.trace.is_some()
            || self.active.values().any(|a| a.expires <= deadline)
            || self.gpu.dx.expires.is_some_and(|end| end <= deadline)
        {
            return Err(Fault::Denied);
        }
        if !claim(
            &mut *LAST_DXGI.lock().map_err(|_| Fault::Failed)?,
            Instant::now(),
        ) {
            return Ok(None);
        }
        self.gpu.dx.next = self.stamp.mono_us + DX_PERIOD;
        self.gpu.dx.deadline.store(deadline, Ordering::Release);
        if opening {
            let worker = Worker::start_with_args(
                &self.install.join(Source::Engines.binary()),
                &[source.name(), &self.stamp.boot],
                Duration::from_micros(DX_TIMEOUT),
            )?;
            let checked = CheckedDxgi {
                inner: self.graphics.bind_worker(source, worker),
                identity,
                deadline: self.gpu.dx.deadline.clone(),
            };
            self.host.connect(DXGI, checked, budget, c, &self.cancel)?;
            self.dx_connected();
            return Ok(None);
        }
        let ids = self
            .host
            .hub()
            .discover(DXGI)?
            .metrics
            .iter()
            .filter(|d| d.state == Capability::Available)
            .map(|d| d.id.clone())
            .collect();
        let cursor = self.host.sample_once(DXGI, ids, &self.cancel)?;
        let record = self.record(cursor)?;
        self.gpu.dx.last = Some(record.batch.stamp.mono_us);
        self.gpu.dx.fault = None;
        Ok(Some(record))
    }

    pub(super) fn dxgi_step(&mut self, c: &Conditions) -> Option<Record> {
        if !self.may_open_engines()
            || !self.active.contains_key(&Source::Engines)
            || self
                .gpu
                .previous
                .as_ref()
                .is_none_or(|b| b.gap || b.stamp != self.stamp)
        {
            self.close_dxgi(None);
            return None;
        }
        if self.stamp.mono_us < self.gpu.dx.next {
            return None;
        }
        match self.dx_attempt(c) {
            Ok(result) => result,
            Err(f) => {
                self.close_dxgi(Some(f));
                if matches!(
                    f,
                    Fault::Incompatible | Fault::Timeout | Fault::Disconnected | Fault::Failed
                ) {
                    self.gpu.reset();
                    let _ = self.graphics.invalidate();
                    self.hold_engines();
                    self.gpu.dx.fault = Some(f);
                }
                None
            }
        }
    }

    pub(super) fn dxgi_state(&self) -> ProviderState {
        let mut r = row(
            DXGI,
            Source::Engines.binary(),
            "Held for fresh display D0 and Engines",
        );
        r.policy_us = Some(DX_PERIOD);
        let dx = &self.gpu.dx;
        if dx.expires.is_some() {
            r.metrics = self
                .host
                .hub()
                .discover(DXGI)
                .map_or(0, |c| c.metrics.len());
            if dx.last.is_none() {
                r.status = "Discovered, waiting for snapshot".into();
            } else if self.summary_state().status == "Active"
                && dx
                    .last
                    .is_some_and(|t| (metrics::ticks() * 1000).saturating_sub(t) < 90 * SECOND)
            {
                r.status = "Active".into();
                r.health = self.host.hub().health(DXGI).ok().cloned();
            } else {
                r.status = "Stale".into();
            }
        } else if let Some(f) = dx.fault {
            r.status = format!("{f:?}");
        }
        r.retry_ms = Some(dx.next.saturating_sub(self.stamp.mono_us) / 1000);
        r
    }
}
