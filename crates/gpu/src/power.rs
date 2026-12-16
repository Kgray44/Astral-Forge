//! One-shot PCI-bound power and optional GPU temperature leaf. Static discovery never loads a vendor DLL.
//! The owner supplies the committed PnP identity and grants the T0 lease.
use super::*;

const SOURCE: Source = Source::NvmlPower;
const PROVIDER: &str = "graphics.nvml-power";
/// Size of the fixed snapshot, including both nullable temperature fields.
pub const FIELD_COUNT: usize = 7;
const FIELDS: [(&str, &str, &str); FIELD_COUNT] = [
    ("nvmlDeviceGetPowerUsage", "mW", "Device power reported by the driver. Averaging is architecture dependent. Upstream sample age is unknown."),
    ("nvmlDeviceGetPciInfo_v3.busId", "enum", "Canonical PCI address returned by the driver"),
    ("nvmlDeviceGetPciInfo_v3.pciDeviceId", "id", "Packed PCI device and vendor identifiers"),
    ("nvmlSystemGetDriverVersion", "enum", "Driver version for this observation"),
    ("power.observed_utc_us", "us", "UTC microseconds since Unix epoch at power query return, not the underlying sensor timestamp"),
    ("nvmlDeviceGetTemperature[0]", "C", "NVIDIA driver GPU temperature in degrees Celsius. Upstream sample age is unknown. Display only."),
    ("temperature.observed_utc_us", "us", "UTC microseconds since Unix epoch at GPU temperature query return, not the underlying sensor timestamp"),
];

/// PnP on this host supplies segment zero and decimal components.
pub fn address(key: &str) -> Result<[u8; 3], Fault> {
    let mut parts = key
        .strip_prefix("pci.4318.0.")
        .ok_or(Fault::Invalid)?
        .split('.');
    let mut next = || {
        let s = parts.next().ok_or(Fault::Invalid)?;
        let n: u8 = s.parse().map_err(|_| Fault::Invalid)?;
        if s != n.to_string() {
            return Err(Fault::Invalid);
        }
        Ok(n)
    };
    let result = [next()?, next()?, next()?];
    if result[1] > 31 || result[2] > 7 || parts.next().is_some() {
        return Err(Fault::Invalid);
    }
    Ok(result)
}

pub(crate) fn check_ids(key: &str, ids: &[String]) -> Result<(), Fault> {
    if ids.len() != FIELDS.len()
        || FIELDS
            .iter()
            .any(|(field, _, _)| !ids.contains(&format!("{key}/{field}")))
    {
        return Err(Fault::Invalid);
    }
    Ok(())
}

fn catalog(boot: &str, key: &str) -> Result<Catalog, Fault> {
    address(key)?;
    let metrics = FIELDS
        .iter()
        .map(|&(field, unit, note)| Descriptor {
            id: format!("{key}/{field}"),
            device: key.into(),
            original_id: field.into(),
            original_unit: unit.into(),
            unit: unit.into(),
            taxonomy: "gpu".into(),
            name: field.into(),
            semantics: note.into(),
            description: note.into(),
            source: SOURCE.name().into(),
            class: if field.ends_with(".observed_utc_us") {
                Class::OperatingSystem
            } else {
                Class::DriverReport
            },
            kind: if unit == "enum" {
                Kind::Enumeration
            } else {
                Kind::Gauge
            },
            state: Capability::Available,
            verification: Verification::Unverified,
            cadence: SOURCE.cadence(),
        })
        .collect();
    let cat = Catalog {
        provider: PROVIDER.into(),
        provider_version: env!("CARGO_PKG_VERSION").into(),
        generation: 1,
        modes: vec![Mode::OnDemand],
        dependencies: [(SOURCE.dependency().into(), Capability::Available)].into(),
        privileges: BTreeMap::new(),
        conflicts: SOURCE.conflicts(),
        devices: vec![Device {
            local_id: key.into(),
            label: "NVIDIA GPU".into(),
            kind: DeviceKind::Gpu,
            anchor: Anchor::Boot {
                boot: boot.into(),
                key: key.into(),
            },
            state: Capability::Available,
        }],
        metrics,
    };
    cat.validate()?;
    Ok(cat)
}

#[repr(C)]
struct Reading {
    packed: u32,
    mw: u32,
    driver: [u8; 128],
    observed: u64,
    temperature: u32,
    temperature_state: i32,
    temperature_observed: u64,
}
const _: () = {
    assert!(std::mem::size_of::<Reading>() == 160);
    assert!(std::mem::offset_of!(Reading, observed) == 136);
    assert!(std::mem::offset_of!(Reading, temperature) == 144);
    assert!(std::mem::offset_of!(Reading, temperature_state) == 148);
    assert!(std::mem::offset_of!(Reading, temperature_observed) == 152);
};

impl Reading {
    fn temperature_pair(&self) -> Result<[(Quality, Option<Value>); 2], Fault> {
        let quality = match self.temperature_state {
            0 => {
                if !(self.observed..=MAX_SAFE_INTEGER).contains(&self.temperature_observed) {
                    return Err(Fault::Invalid);
                }
                // Display sanity check only. This is not a thermal admission limit.
                if (1..=150).contains(&self.temperature) {
                    return Ok([
                        (
                            Quality::Good,
                            Some(Value::Gauge(f64::from(self.temperature))),
                        ),
                        (
                            Quality::Good,
                            Some(Value::Gauge(self.temperature_observed as f64)),
                        ),
                    ]);
                }
                Quality::Invalid
            }
            1 => Quality::Unsupported,
            3 => Quality::Denied,
            _ => return Err(Fault::Invalid),
        };
        Ok([(quality, None), (quality, None)])
    }
}

fn batch(c: &Catalog, stamp: Stamp, data: Reading) -> Result<Batch, Fault> {
    let [bus, slot, function] = address(&c.devices[0].local_id)?;
    if data.packed & 0xffff != 0x10de
        || matches!(data.packed >> 16, 0 | 0xffff)
        || matches!(data.mw, 0 | u32::MAX)
        || !(1..=MAX_SAFE_INTEGER).contains(&data.observed)
    {
        return Err(Fault::Invalid);
    }
    let end = data
        .driver
        .iter()
        .position(|&v| v == 0)
        .ok_or(Fault::Invalid)?;
    let driver = std::str::from_utf8(&data.driver[..end]).map_err(|_| Fault::Invalid)?;
    if !valid(driver) {
        return Err(Fault::Invalid);
    }
    let values = [
        Value::Gauge(f64::from(data.mw)),
        Value::Enumeration(format!("00000000:{bus:02X}:{slot:02X}.{function:X}")),
        Value::Gauge(f64::from(data.packed)),
        Value::Enumeration(driver.into()),
        Value::Gauge(data.observed as f64),
    ]
    .into_iter()
    .map(|value| (Quality::Good, Some(value)))
    .chain(data.temperature_pair()?);
    let b = Batch {
        provider: c.provider.clone(),
        provider_version: c.provider_version.clone(),
        generation: c.generation,
        sequence: 1,
        stamp,
        gap: true,
        samples: c
            .metrics
            .iter()
            .zip(values)
            .map(|(d, (quality, value))| Sample {
                id: d.id.clone(),
                quality,
                value,
                interval_us: 0,
                age_us: 0,
                uncertainty: None,
            })
            .collect(),
    };
    c.validate()?.check(c, &b)?;
    Ok(b)
}

const EXTERNAL: u32 = 0;
const OPEN: u32 = 1;
const CHECK: u32 = 2;
const CLOSE: u32 = 3;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod platform {
    use super::*;
    extern "C" {
        fn power_guard(operation: u32) -> i32;
        fn read_nvml_power(bus: u32, slot: u32, function: u32, value: *mut Reading) -> i32;
    }
    fn result(code: i32) -> Result<(), Fault> {
        match code {
            0 => Ok(()),
            1 => Err(Fault::Unsupported),
            2 => Err(Fault::Unavailable),
            3 => Err(Fault::Denied),
            5 => Err(Fault::Disconnected),
            6 => Err(Fault::Invalid),
            7 => Err(Fault::Exhausted),
            8 => Err(Fault::Cancelled),
            9 => Err(Fault::Conflict),
            _ => Err(Fault::Failed),
        }
    }
    pub(super) fn guard(operation: u32) -> Result<(), Fault> {
        // SAFETY: the stdio leaf runs OPEN through CLOSE on a single thread.
        result(unsafe { power_guard(operation) })
    }
    pub(super) fn read(addr: [u8; 3]) -> Result<Reading, Fault> {
        let [bus, slot, function] = addr.map(u32::from);
        let mut value = Reading {
            packed: 0,
            mw: 0,
            driver: [0; 128],
            observed: 0,
            temperature: 0,
            temperature_state: -1,
            temperature_observed: 0,
        };
        // SAFETY: synchronous C ABI with a checked, fixed-size output. No pointer survives.
        result(unsafe { read_nvml_power(bus, slot, function, &mut value) })?;
        Ok(value)
    }
}
#[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
mod platform {
    use super::*;
    pub(super) fn guard(_: u32) -> Result<(), Fault> {
        Err(Fault::Unsupported)
    }
    pub(super) fn read(_: [u8; 3]) -> Result<Reading, Fault> {
        Err(Fault::Unsupported)
    }
}

/// Check known OS sensor owners only. This does not grant permission, acquire
/// the low-level lease, or initialize a GPU library.
pub fn external_clear() -> Result<(), Fault> {
    platform::guard(EXTERNAL)
}

struct Leaf {
    catalog: Catalog,
    opened: bool,
    discovered: bool,
    attempted: bool,
    guard: fn(u32) -> Result<(), Fault>,
    read: fn([u8; 3]) -> Result<Reading, Fault>,
}
impl Leaf {
    fn close(&mut self) -> Result<(), Fault> {
        if std::mem::take(&mut self.opened) {
            (self.guard)(CLOSE)?;
        }
        Ok(())
    }
    fn request(&mut self, request: Request, cancel: &Cancellation) -> Response {
        if request == Request::Shutdown {
            self.close()?;
            return Ok(Reply::Stopped);
        }
        cancel.check()?;
        if request == Request::Initialize && !self.opened && !self.attempted {
            (self.guard)(OPEN)?;
            self.opened = true;
            return Ok(Reply::Ready);
        }
        if !self.opened {
            return Err(Fault::Denied);
        }
        (self.guard)(CHECK)?;
        match request {
            Request::Discover if !self.discovered => {
                self.discovered = true;
                Ok(Reply::Catalog(self.catalog.clone()))
            }
            Request::Health => Ok(Reply::Health(Health {
                state: Capability::Available,
                last_fault: None,
                diagnostics: [("rediscover".into(), 0)].into(),
            })),
            Request::Sample { ids, stamp } if self.discovered && !self.attempted => {
                self.attempted = true;
                stamp.validate()?;
                let d = &self.catalog.devices[0];
                if !matches!(&d.anchor, Anchor::Boot { boot, .. } if boot == &stamp.boot) {
                    return Err(Fault::Incompatible);
                }
                check_ids(&d.local_id, &ids)?;
                cancel.check()?;
                let reading = (self.read)(address(&d.local_id)?)?;
                let b = batch(&self.catalog, stamp, reading)?;
                (self.guard)(CHECK)?;
                cancel.check()?;
                Ok(Reply::Batch(b))
            }
            _ => Err(Fault::Denied),
        }
    }
}
impl Provider for Leaf {
    fn handle(&mut self, request: Request, cancel: &Cancellation) -> Response {
        let result = self.request(request, cancel);
        if result.is_err() {
            self.attempted = true;
            self.close()?;
        }
        result
    }
}
impl Drop for Leaf {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

pub fn serve(boot: String, key: String) -> Result<(), Fault> {
    astral_sentinel::worker::serve(Leaf {
        catalog: catalog(&boot, &key)?,
        opened: false,
        discovered: false,
        attempted: false,
        guard: platform::guard,
        read: platform::read,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use astral_sentinel::admission::{Conditions, Governor};
    use std::cell::Cell;

    const KEY: &str = "pci.4318.0.10.1.0";
    thread_local! {
        static HELD: Cell<bool> = const { Cell::new(false) };
        static READS: Cell<u32> = const { Cell::new(0) };
        static REJECT_LATE: Cell<bool> = const { Cell::new(false) };
    }

    fn guard(op: u32) -> Result<(), Fault> {
        match op {
            OPEN => assert!(!HELD.replace(true)),
            CHECK => {
                assert!(HELD.get());
                if REJECT_LATE.get() && READS.get() > 0 {
                    return Err(Fault::Conflict);
                }
            }
            CLOSE => assert!(HELD.replace(false)),
            _ => unreachable!(),
        }
        Ok(())
    }

    fn simulated(addr: [u8; 3]) -> Result<Reading, Fault> {
        assert_eq!(addr, [10, 1, 0]);
        assert!(HELD.get());
        READS.set(READS.get() + 1);
        let mut driver = [0; 128];
        driver[..3].copy_from_slice(b"123");
        Ok(Reading {
            packed: 0x123410de,
            mw: 12500,
            driver,
            observed: 8_001_000,
            temperature: 64,
            temperature_state: 0,
            temperature_observed: 8_001_250,
        })
    }

    fn fixture() -> (Leaf, Request) {
        READS.set(0);
        REJECT_LATE.set(false);
        let catalog = catalog("boot", KEY).unwrap();
        let request = Request::Sample {
            ids: catalog.metrics.iter().map(|m| m.id.clone()).collect(),
            stamp: Stamp {
                boot: "boot".into(),
                run: "run".into(),
                mono_us: 6_000_000,
                utc_us: 8_000_000,
            },
        };
        let mut leaf = Leaf {
            catalog,
            opened: false,
            discovered: false,
            attempted: false,
            guard,
            read: simulated,
        };
        let cancel = Cancellation::default();
        leaf.handle(Request::Initialize, &cancel).unwrap();
        let Reply::Catalog(c) = leaf.handle(Request::Discover, &cancel).unwrap() else {
            panic!()
        };
        assert_eq!(c.metrics.len(), FIELD_COUNT);
        assert_eq!(c.modes, [Mode::OnDemand]);
        assert_eq!(READS.get(), 0);
        (leaf, request)
    }

    #[test]
    fn exact_target_and_low_level_budget() {
        for bad in [
            "pci.4098.0.1.0.0",
            "pci.4318.1.1.0.0",
            "pci.4318.0.01.0.0",
            "pci.4318.0.256.0.0",
            "pci.4318.0.0.32.0",
            "pci.4318.0.0.1.8",
            "pci.4318.0.0.1.0.extra",
        ] {
            assert_eq!(address(bad), Err(Fault::Invalid));
        }
        assert!(SOURCE
            .budget(4_999_999, 10_000_000, FIELD_COUNT as u32)
            .is_err());
        let budget = SOURCE
            .budget(5_000_000, 10_000_000, FIELD_COUNT as u32)
            .unwrap();
        assert_eq!(
            budget.exclusive,
            ["sensor.low-level", "phase1.nvml", "nvidia.driver"]
        );
        let mut c = Conditions::default();
        let mut g = Governor::default();
        assert_eq!(g.admit(0, budget.clone(), &c), Err(Fault::Denied));
        c.approved.insert(Activity::LowLevel);
        assert_eq!(g.admit(0, budget.clone(), &c), Err(Fault::Denied));
        c.external_sensor_clear = true;
        let id = g.admit(0, budget.clone(), &c).unwrap();
        assert_eq!(g.admit(0, budget, &c), Err(Fault::Conflict));
        c.external_sensor_clear = false;
        assert!(g.revoked(1, &c).contains(&id));
    }

    #[test]
    fn one_power_sample_static_discovery_and_cleanup() {
        let (mut leaf, request) = fixture();
        let token = Cancellation::default();
        let Reply::Batch(b) = leaf.handle(request.clone(), &token).unwrap() else {
            panic!()
        };
        assert_eq!(b.samples[0].value, Some(Value::Gauge(12500.)));
        assert_eq!(
            b.samples[1].value,
            Some(Value::Enumeration("00000000:0A:01.0".into()))
        );
        assert_eq!(b.samples[4].value, Some(Value::Gauge(8_001_000.)));
        assert_eq!(b.samples[5].value, Some(Value::Gauge(64.)));
        assert_eq!(b.samples[6].value, Some(Value::Gauge(8_001_250.)));
        assert_eq!(leaf.catalog.metrics[5].unit, "C");
        assert_eq!(leaf.catalog.metrics[5].class, Class::DriverReport);
        assert_eq!(leaf.catalog.metrics[6].class, Class::OperatingSystem);
        assert_eq!(
            activity::electrical(&leaf.catalog.metrics[0]),
            Some(activity::Electrical::Reported)
        );
        assert!(HELD.get());
        assert_eq!(leaf.handle(request, &token), Err(Fault::Denied));
        assert_eq!(READS.get(), 1);
        assert!(!HELD.get());
        assert_eq!(leaf.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
    }

    #[test]
    fn temperature_null_pair_preserves_power_and_rejects_unknown_status_or_bad_time() {
        let (leaf, request) = fixture();
        let Request::Sample { stamp, .. } = request else {
            panic!()
        };
        for (state, degrees, quality) in [
            (1, 0, Quality::Unsupported),
            (3, 0, Quality::Denied),
            (0, 0, Quality::Invalid),
            (0, 151, Quality::Invalid),
            (0, u32::MAX, Quality::Invalid),
        ] {
            let mut data = simulated([10, 1, 0]).unwrap();
            data.temperature_state = state;
            data.temperature = degrees;
            let b = batch(&leaf.catalog, stamp.clone(), data).unwrap();
            assert_eq!(b.samples[0].value, Some(Value::Gauge(12500.)));
            assert!(b.samples[5..]
                .iter()
                .all(|s| s.quality == quality && s.value.is_none()));
        }
        for state in [-1, 2, 4, 5, 6, 7, 8, 9] {
            let mut data = simulated([10, 1, 0]).unwrap();
            data.temperature_state = state;
            assert_eq!(data.temperature_pair(), Err(Fault::Invalid));
        }
        let mut data = simulated([10, 1, 0]).unwrap();
        data.temperature_observed = data.observed - 1;
        assert_eq!(data.temperature_pair(), Err(Fault::Invalid));
    }

    #[test]
    fn no_partial_cancelled_or_contended_publication() {
        let token = Cancellation::default();
        let (mut leaf, mut request) = fixture();
        if let Request::Sample { ids, .. } = &mut request {
            ids.pop();
        }
        assert_eq!(leaf.handle(request, &token), Err(Fault::Invalid));
        assert!(!HELD.get());
        assert_eq!(READS.get(), 0);
        let (mut leaf, request) = fixture();
        REJECT_LATE.set(true);
        assert_eq!(leaf.handle(request, &token), Err(Fault::Conflict));
        assert_eq!(READS.get(), 1);
        assert!(!HELD.get());
        let (mut leaf, request) = fixture();
        token.cancel();
        assert_eq!(leaf.handle(request, &token), Err(Fault::Cancelled));
        assert_eq!(READS.get(), 0);
        assert!(!HELD.get());
    }

    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn mapping_or_mutex_alone_blocks_and_owner_names_match() {
        extern "C" {
            fn power_guard_fixture() -> i32;
        }
        // SAFETY: private local test names and fixed synthetic strings only.
        assert_eq!(unsafe { power_guard_fixture() }, 0);
    }
}
