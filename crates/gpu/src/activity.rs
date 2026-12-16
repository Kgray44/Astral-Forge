//! Read-side helpers for T10. No native access, persistence or resampling.
use super::*;
use astral_sentinel::validate::counter_delta;

/// Physical is reserved for independently sourced measurements. Driver watts
/// (including the ADL ASIC field) cannot stand in for a rail or system meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Electrical {
    Measured,
    Reported,
    Estimated,
    Derived,
}
pub fn electrical(d: &Descriptor) -> Option<Electrical> {
    if !matches!(d.unit.as_str(), "mW" | "W" | "Watts") {
        return None;
    }
    if d.source == "nvml" && d.original_id != "nvmlDeviceGetPowerUsage" {
        return None;
    }
    match d.class {
        Class::Modeled | Class::FirmwareEstimate => Some(Electrical::Estimated),
        Class::DriverReport | Class::OperatingSystem => Some(Electrical::Reported),
        Class::Physical => Some(Electrical::Measured),
        Class::Derived => Some(Electrical::Derived),
        _ => None,
    }
}

/// Convert adjacent, same-epoch DXCore samples into individual engine duty
/// fractions. No addition across engines, devices or clients. Gaps break
/// continuity. A process must match the same T0 task anchor in both samples.
pub fn utilization(c: &Catalog, old: &Batch, new: &Batch) -> Result<(Catalog, Batch), Fault> {
    if !matches!(
        c.provider.as_str(),
        "graphics.engines" | "graphics.dxcore" | "graphics.clients"
    ) {
        return Err(Fault::Incompatible);
    }
    let index = c.validate()?;
    index.check(c, old)?;
    index.check(c, new)?;
    let dt = new.stamp.elapsed(&old.stamp)?;
    if dt == 0 || new.gap || new.sequence != old.sequence + 1 || new.stamp.discontinuity(&old.stamp)
    {
        return Err(Fault::Invalid);
    }
    let samples: BTreeMap<_, _> = old.samples.iter().map(|s| (&s.id, s)).collect();
    let current: BTreeMap<_, _> = new.samples.iter().map(|s| (&s.id, s)).collect();
    let mut result = c.clone();
    result.provider.push_str(".activity");
    result.metrics.clear();
    let mut batch = new.clone();
    batch.provider = result.provider.clone();
    batch.samples.clear();
    for d in &c.metrics {
        if d.unit != "us"
            || !(d
                .original_id
                .ends_with(".AdapterEngineRunningTimeMicroseconds")
                || d.original_id
                    .ends_with(".AdapterEngineRunningTimeByProcessMicroseconds"))
        {
            continue;
        }
        let mut metric = d.clone();
        metric.id.push_str("/busy");
        metric.kind = Kind::Gauge;
        metric.unit = "%".into();
        metric.class = Class::Derived;
        metric.name = format!("{} duty", d.name);
        metric.semantics = format!(
            "100 × change in {} / elapsed microseconds for this engine only",
            d.original_id
        );
        let Some(&s) = current.get(&d.id) else {
            batch.samples.push(Sample {
                id: metric.id.clone(),
                quality: Quality::Missing,
                value: None,
                interval_us: 0,
                age_us: 0,
                uncertainty: None,
            });
            result.metrics.push(metric);
            continue;
        };
        let mut out = s.clone();
        out.id = metric.id.clone();
        out.value = None;
        out.uncertainty = None;
        out.interval_us = 0;
        let ratio = || -> Result<(u64, f64), Quality> {
            if s.quality == Quality::Wrapped {
                return Err(Quality::Invalid);
            }
            if s.quality != Quality::Good {
                return Err(s.quality);
            }
            let p = samples.get(&s.id).ok_or(Quality::Missing)?;
            if p.quality != Quality::Good {
                return Err(Quality::Missing);
            }
            if p.age_us >= d.cadence.stale_us || s.age_us >= d.cadence.stale_us {
                return Err(Quality::Stale);
            }
            let interval = dt
                .checked_add(p.age_us)
                .and_then(|n| n.checked_sub(s.age_us))
                .ok_or(Quality::Invalid)?;
            if interval == 0 {
                return Err(Quality::Invalid);
            }
            if interval >= d.cadence.stale_us {
                return Err(Quality::Stale);
            }
            let count = |x: &Sample| match &x.value {
                Some(Value::Count(v)) => v.parse::<u64>().map_err(|_| Quality::Invalid),
                _ => Err(Quality::Invalid),
            };
            let delta = counter_delta(&d.kind, count(p)?, count(s)?, s.quality, false)?;
            if delta > interval {
                return Err(Quality::Invalid);
            }
            Ok((interval, 100. * delta as f64 / interval as f64))
        };
        match ratio() {
            Ok((interval, busy)) => {
                out.interval_us = interval;
                out.value = Some(Value::Gauge(busy));
            }
            Err(q) => out.expire(q),
        }
        result.metrics.push(metric);
        batch.samples.push(out);
    }
    if batch.samples.is_empty() {
        return Err(Fault::Unavailable);
    }
    result.validate()?.check(&result, &batch)?;
    Ok((result, batch))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Integrated,
    Discrete,
    Npu,
    Unknown,
}
#[derive(Debug, PartialEq)]
pub struct AdapterView {
    pub role: Role,
    /// Only a driver-named 3D queue establishes this narrower activity signal.
    pub busiest_3d_pct: Option<f64>,
    pub last_pci_power: Option<host::Power>,
    pub render_supported: Option<bool>,
    pub active_targets: Option<u32>,
    pub dedicated_capacity: Option<u64>,
    pub shared_limit: Option<u64>,
    pub busiest_engine_pct: Option<f64>,
    pub complete_engine_coverage: bool,
}

/// Join only validated boot-local identities. Use the T0 live port at a
/// common timestamp so stale DisplayConfig and memory observations expire.
pub fn adapters(
    hub: &impl Telemetry,
    now: &Stamp,
    source: Source,
) -> Result<BTreeMap<String, AdapterView>, Fault> {
    if !matches!(source, Source::Compute | Source::Engines) {
        return Err(Fault::Invalid);
    }
    let p = format!("graphics.{}", source.name());
    let c = hub.discover(&p)?;
    let live = hub.live(&p, now)?;
    c.validate()?.check(c, &live)?;
    let values: BTreeMap<_, _> = live
        .samples
        .iter()
        .map(|s| (s.id.as_str(), s.value.as_ref()))
        .collect();
    let mut views = BTreeMap::new();
    for device in &c.devices {
        let k = &device.local_id;
        let role = match (
            device.kind,
            values.get(format!("{k}/DXCore.IsIntegrated").as_str()),
        ) {
            (DeviceKind::Npu, _) => Role::Npu,
            (DeviceKind::Gpu, Some(Some(Value::Boolean(true)))) => Role::Integrated,
            (DeviceKind::Gpu, Some(Some(Value::Boolean(false)))) => Role::Discrete,
            _ => Role::Unknown,
        };
        views.insert(
            k.clone(),
            AdapterView {
                role,
                busiest_3d_pct: None,
                last_pci_power: None,
                render_supported: None,
                active_targets: None,
                dedicated_capacity: None,
                shared_limit: None,
                busiest_engine_pct: None,
                complete_engine_coverage: false,
            },
        );
    }
    let activity = format!("{p}.activity");
    if let (Ok(metrics), Ok(batch)) = (hub.discover(&activity), hub.live(&activity, now)) {
        metrics.validate()?.check(metrics, &batch)?;
        if metrics.generation == c.generation
            && batch.sequence == live.sequence
            && metrics.devices == c.devices
        {
            let measurements: BTreeMap<_, _> = batch.samples.iter().map(|s| (&s.id, s)).collect();
            let mut coverage = BTreeMap::<&str, (usize, usize)>::new();
            for d in c.metrics.iter().filter(|m| {
                m.original_id
                    .ends_with(".AdapterEngineRunningTimeMicroseconds")
            }) {
                let pair = coverage.entry(&d.device).or_default();
                pair.0 += 1;
                if let Some(Value::Gauge(g)) = measurements
                    .get(&format!("{}/busy", d.id))
                    .and_then(|s| s.value.as_ref())
                {
                    pair.1 += 1;
                    if let Some(v) = views.get_mut(&d.device) {
                        v.busiest_engine_pct =
                            Some(v.busiest_engine_pct.map_or(*g, |old| old.max(*g)));
                        if d.description
                            .strip_prefix("Cumulative engine running time ")
                            .is_some_and(|s| s.trim().eq_ignore_ascii_case("3D"))
                        {
                            v.busiest_3d_pct = Some(v.busiest_3d_pct.map_or(*g, |old| old.max(*g)));
                        }
                    }
                }
            }
            for (key, (count, valid)) in coverage {
                if let Some(v) = views.get_mut(key) {
                    let expected = |id: &str| match values.get(id) {
                        Some(Some(Value::Gauge(n)))
                            if n.fract() == 0. && (1.0..=128.).contains(n) =>
                        {
                            Some(*n as usize)
                        }
                        _ => None,
                    };
                    let total =
                        expected(&format!("{key}/DXCore.PhysicalAdapterCount")).and_then(|nodes| {
                            (0..nodes)
                                .map(|i| {
                                    expected(&format!("{key}/DXCore.node[{i}].AdapterEngineCount"))
                                })
                                .sum::<Option<usize>>()
                        });
                    v.complete_engine_coverage = count == valid && total == Some(count);
                }
            }
        }
    }
    let mut power = BTreeMap::new();
    if let (Ok(pnp), Ok(b)) = (hub.discover("graphics.pnp"), hub.live("graphics.pnp", now)) {
        pnp.validate()?.check(pnp, &b)?;
        for s in b.samples {
            let Some((key, "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState")) =
                s.id.split_once('/')
            else {
                continue;
            };
            if let Some(Value::Enumeration(state)) = s.value {
                power.insert(key.to_string(), host::Power::from_report(&state));
            }
        }
    }
    if let (Ok(dx), Ok(batch)) = (
        hub.discover("graphics.dxgi"),
        hub.live("graphics.dxgi", now),
    ) {
        dx.validate()?.check(dx, &batch)?;
        let all: BTreeMap<_, _> = batch
            .samples
            .iter()
            .map(|s| (&s.id, s.value.as_ref()))
            .collect();
        for d in dx.devices.iter().filter(|d| d.kind == DeviceKind::Gpu) {
            if !c
                .devices
                .iter()
                .any(|a| a.kind == d.kind && a.anchor == d.anchor && a.local_id == d.local_id)
            {
                continue;
            }
            let k = &d.local_id;
            let Some(view) = views.get_mut(k) else {
                continue;
            };
            let gauge = |suffix: &str| match all.get(&format!("{k}/{suffix}")) {
                Some(Some(Value::Gauge(x)))
                    if x.fract() == 0. && (0.0..=MAX_SAFE_INTEGER as f64).contains(x) =>
                {
                    Some(*x as u64)
                }
                _ => None,
            };
            // Match both hardware identifiers before crossing LUID / PCI namespaces.
            // Target hardware uses PCI segment zero. Ambiguous matches stay separate.
            let ids_match=[("vendorID","VendorId"),("deviceID","DeviceId")].iter().all(|(a,b)|{
                let left=values.get(format!("{k}/DXCore.HardwareIDParts.{a}").as_str());
                matches!(left,Some(Some(Value::Gauge(v))) if Some(*v as u64)==gauge(&format!("DXGI_ADAPTER_DESC1.{b}")))
            });
            if ids_match {
                if let (Some(vendor), Some(Some(Value::Enumeration(bus)))) = (
                    gauge("DXGI_ADAPTER_DESC1.VendorId"),
                    all.get(&format!("{k}/KMTQAITYPE_ADAPTERADDRESS")),
                ) {
                    let pci = format!("pci.{vendor}.0.{bus}");
                    view.last_pci_power = power.get(&pci).copied();
                }
            }
            view.active_targets =
                gauge("QueryDisplayConfig.activeTargets").and_then(|n| n.try_into().ok());
            view.dedicated_capacity = gauge("DXGI_ADAPTER_DESC1.DedicatedVideoMemory");
            view.shared_limit = gauge("DXGI_ADAPTER_DESC1.SharedSystemMemory");
            if let Some(Some(Value::Boolean(v))) =
                all.get(&format!("{k}/KMTQAITYPE_ADAPTERTYPE.RenderSupported"))
            {
                view.render_supported = Some(*v)
            }
        }
    }
    Ok(views)
}
