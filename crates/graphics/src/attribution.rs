//! Join existing T0 evidence only. No polling or inferred ownership of shared engines.
use crate::{NAME, VERSION_ID};
use astral_sentinel::v1::*;
use std::collections::BTreeMap;

/// Native QPC and T0 host stamp sampled together by the collector.
pub struct ClockPair<'a> {
    pub stamp: &'a Stamp,
    pub ticks: u64,
    pub frequency: u64,
}

/// Keep the original evidence reachable without duplicating batches or task identifiers.
pub struct FramePoint<'a> {
    pub frame: &'a Batch,
    pub target: &'a Device,
    pub chain: &'a str,
    pub source: Option<u32>,
    pub event_us: u64,
}

#[derive(Debug, PartialEq)]
pub enum Role {
    Target,
    Compositor,
    OtherTask,
}

#[derive(Debug)]
pub struct Activity<'a> {
    pub metric: &'a Descriptor,
    pub task: &'a Device,
    pub adapter: &'a Device,
    pub role: Role,
    pub elapsed_us: u64,
    pub engine_us: u64,
}

#[derive(Debug)]
pub struct DisplayPath<'a> {
    pub metric: &'a Descriptor,
    pub adapter: &'a Device,
    pub source_adapter: &'a str,
    pub target: &'a Device,
}

fn enumeration(s: &Sample) -> Option<&str> {
    match (&s.quality, &s.value) {
        (Quality::Good, Some(Value::Enumeration(v))) => Some(v),
        _ => None,
    }
}

fn adapter<'a>(devices: &BTreeMap<&str, &'a Device>, id: &str, boot: &str) -> Option<&'a Device> {
    let d = *devices.get(id)?;
    id.strip_prefix("luid.")?.parse::<u64>().ok()?;
    (d.kind == DeviceKind::Gpu
        && d.state == Capability::Available
        && matches!(&d.anchor,Anchor::Boot{boot:b,key} if b==boot && key==id))
    .then_some(d)
}

impl<'a> FramePoint<'a> {
    /// Locate a present on the host clock, falling back to CPU start for v2.
    pub fn new(c: &'a Catalog, frame: &'a Batch, clock: ClockPair<'_>) -> Result<Self, Fault> {
        if c.provider != NAME
            || c.provider_version != VERSION_ID
            || frame.stamp.discontinuity(clock.stamp)
        {
            return Err(Fault::Incompatible);
        }
        c.validate()?.check(c, frame)?;
        let [target] = c.devices.as_slice() else {
            return Err(Fault::Invalid);
        };
        let Anchor::Task { id, .. } = &target.anchor else {
            return Err(Fault::Invalid);
        };
        let text = |key: &str| {
            frame
                .samples
                .iter()
                .find(|s| s.id == key)
                .and_then(enumeration)
        };
        if text("ProcessID").and_then(|s| s.parse::<u32>().ok()) != Some(*id)
            || target.kind != DeviceKind::Process
            || frame.gap
            || clock.frequency == 0
            || clock.ticks == 0
        {
            return Err(Fault::Unavailable);
        }
        let qpc = text("TimeInQPC")
            .or_else(|| text("CPUStartQPC"))
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| *n > 0)
            .ok_or(Fault::Unavailable)?;
        let offset =
            (i128::from(qpc) - i128::from(clock.ticks)) * 1_000_000 / i128::from(clock.frequency);
        let event_us =
            u64::try_from(i128::from(clock.stamp.mono_us) + offset).map_err(|_| Fault::Invalid)?;
        if event_us > frame.stamp.mono_us {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            frame,
            target,
            chain: text("SwapChainAddress").ok_or(Fault::Unavailable)?,
            source: text("VidPnSourceId").and_then(|s| s.parse().ok()),
            event_us,
        })
    }

    /// Per-engine deltas for the window containing the frame. No summing across
    /// engines or claim that every microsecond contributed to this present.
    pub fn activity<'b>(
        &self,
        c: &'b Catalog,
        before: &Batch,
        after: &Batch,
        compositor: Option<&Anchor>,
    ) -> Result<Vec<Activity<'b>>, Fault> {
        if c.provider != "graphics.clients"
            || after.stamp.discontinuity(&before.stamp)
            || self.frame.stamp.boot != after.stamp.boot
            || self.frame.stamp.run != after.stamp.run
        {
            return Err(Fault::Incompatible);
        }
        let idx = c.validate()?;
        idx.check(c, before)?;
        idx.check(c, after)?;
        if after.gap
            || after.sequence != before.sequence + 1
            || after.stamp.mono_us <= before.stamp.mono_us
        {
            return Err(Fault::Invalid);
        }
        let devices: BTreeMap<_, _> = c.devices.iter().map(|d| (d.local_id.as_str(), d)).collect();
        fn counters(b: &Batch) -> BTreeMap<&str, (u64, u64)> {
            b.samples
                .iter()
                .filter_map(|s| {
                    let (Quality::Good, Some(Value::Count(v))) = (s.quality, &s.value) else {
                        return None;
                    };
                    Some((
                        s.id.as_str(),
                        (b.stamp.mono_us.checked_sub(s.age_us)?, v.parse().ok()?),
                    ))
                })
                .collect()
        }
        let prev = counters(before);
        let next = counters(after);
        let mut out = Vec::new();
        for m in &c.metrics {
            if m.unit != "us"
                || !m.original_id.starts_with("DXCore.node[")
                || !m
                    .original_id
                    .ends_with(".AdapterEngineRunningTimeByProcessMicroseconds")
                || !matches!(
                    m.kind,
                    Kind::Cumulative {
                        bits: 64,
                        wraps: false
                    }
                )
            {
                continue;
            }
            let (Some(&(start, a)), Some(&(end, b))) =
                (prev.get(m.id.as_str()), next.get(m.id.as_str()))
            else {
                continue;
            };
            if !(start <= self.event_us && self.event_us < end)
                || end - start >= m.cadence.stale_us
                || b <= a
                || b - a > end - start
                || after.stamp.mono_us - end >= m.cadence.stale_us
            {
                continue;
            }
            let Some((key, tail)) = m.id.split_once('/') else {
                continue;
            };
            let Some(adapter) = adapter(&devices, key, &after.stamp.boot) else {
                continue;
            };
            let task = devices[m.device.as_str()];
            if task.kind != DeviceKind::Process || tail != format!("{}/{}", m.original_id, m.device)
            {
                continue;
            }
            let role = if task.anchor == self.target.anchor {
                Role::Target
            } else if compositor == Some(&task.anchor) {
                Role::Compositor
            } else {
                Role::OtherTask
            };
            out.push(Activity {
                metric: m,
                task,
                adapter,
                role,
                elapsed_us: end - start,
                engine_us: b - a,
            })
        }
        if out.is_empty() {
            return Err(Fault::Unavailable);
        }
        Ok(out)
    }

    /// Source numbers are adapter-local. Return every candidate path, including
    /// clones and collisions. A caller with independent LUID evidence can narrow it.
    pub fn display_paths<'b>(
        &self,
        c: &'b Catalog,
        display: &'b Batch,
    ) -> Result<Vec<DisplayPath<'b>>, Fault> {
        if c.provider != "graphics.dxgi"
            || display.stamp.run != self.frame.stamp.run
            || display.stamp.boot != self.frame.stamp.boot
        {
            return Err(Fault::Incompatible);
        }
        c.validate()?.check(c, display)?;
        let source = self.source.ok_or(Fault::Unavailable)?;
        let devices: BTreeMap<_, _> = c.devices.iter().map(|d| (d.local_id.as_str(), d)).collect();
        let samples: BTreeMap<_, _> = display.samples.iter().map(|s| (s.id.as_str(), s)).collect();
        let mut paths = Vec::new();
        for m in &c.metrics {
            let Some(target_id) = m
                .original_id
                .strip_prefix("QueryDisplayConfig.target[")
                .and_then(|s| s.strip_suffix("].source"))
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let Some(s) = samples.get(m.id.as_str()) else {
                continue;
            };
            let Some(age) = self.event_us.checked_sub(display.stamp.mono_us - s.age_us) else {
                continue;
            };
            if age >= m.cadence.stale_us {
                continue;
            }
            let Some((source_adapter, id)) = enumeration(s).and_then(|s| s.rsplit_once('.')) else {
                continue;
            };
            if id.parse::<u32>() != Ok(source)
                || source_adapter
                    .strip_prefix("luid.")
                    .and_then(|v| v.parse::<u64>().ok())
                    .is_none()
            {
                continue;
            }
            let Some(adapter) = adapter(&devices, &m.device, &display.stamp.boot) else {
                continue;
            };
            let key = format!("{}.target.{target_id}", m.device);
            let Some(&target) = devices.get(key.as_str()) else {
                continue;
            };
            if target.kind == DeviceKind::Display
                && target.state == Capability::Available
                && matches!(&target.anchor,Anchor::Boot{boot,key:k} if boot==&display.stamp.boot && k==&key)
            {
                paths.push(DisplayPath {
                    metric: m,
                    adapter,
                    source_adapter,
                    target,
                });
            }
        }
        if paths.is_empty() {
            return Err(Fault::Unavailable);
        }
        Ok(paths)
    }
}
