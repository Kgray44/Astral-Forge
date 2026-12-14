//! Explicit diagnostic hypotheses. No generic temperature, utilization or timing
//! threshold is a hardware safety limit, and no role is inferred from a label.
use crate::{
    derived::Input,
    track::{Interval, TimingModel, Track, POINTS},
    v1::*,
};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    Transition,
    Spike,
    Sustained,
    Missing,
    ProviderFailure,
    Discontinuity,
    CounterReset,
}
#[derive(Debug, Serialize, Clone, Copy)]
pub struct Threshold {
    pub above: f64,
    pub minimum_samples: usize,
    pub minimum_duration_us: u64,
}
#[derive(Debug, Serialize)]
pub struct Episode {
    pub condition: Condition,
    pub interval: Interval,
    pub input: Input,
    pub observations: usize,
    pub quality: Quality,
    pub peak: Option<f64>,
    pub threshold: Threshold,
    first: usize,
    last: usize,
}
fn fault(q: Quality) -> Condition {
    match q {
        Quality::Reset => Condition::CounterReset,
        Quality::Failed
        | Quality::Gone
        | Quality::Denied
        | Quality::Unsupported
        | Quality::Unavailable => Condition::ProviderFailure,
        _ => Condition::Missing,
    }
}
fn observed(t: &Track, i: usize) -> Result<f64, Fault> {
    let p = &t.points[i];
    match p.sample.value {
        Some(Value::Boolean(b)) => Ok(u8::from(b).into()),
        _ => p.gauge(),
    }
}
/// Transition windows come from observed workload changes in this host run.
/// Only excursions fully contained in such a window receive that explanation.
pub fn detect(
    t: &Track,
    threshold: Threshold,
    transitions: &[Interval],
) -> Result<Vec<Episode>, Fault> {
    if !threshold.above.is_finite()
        || !(2..=POINTS).contains(&threshold.minimum_samples)
        || transitions.len() > 256
        || transitions.iter().any(|w| w.from_us > w.through_us)
    {
        return Err(Fault::Invalid);
    }
    if !matches!(t.source.descriptor.kind, Kind::Gauge | Kind::Boolean) {
        return Err(Fault::Incompatible);
    }
    let mut out = Vec::new();
    let points = &t.points;
    let mut i = 0;
    while i < points.len() {
        let p = &points[i];
        if i > 0 && p.gap {
            out.push(Episode {
                condition: Condition::Discontinuity,
                interval: Interval {
                    from_us: points[i - 1].at_us,
                    through_us: p.at_us,
                },
                input: Input::at(t, &points[i - 1], p),
                observations: 0,
                quality: Quality::Missing,
                peak: None,
                threshold,
                first: i - 1,
                last: i,
            });
        }
        let first = i;
        let quality = p.sample.quality;
        let mut peak = observed(t, i).ok();
        if peak.is_some_and(|v| v <= threshold.above) {
            i += 1;
            continue;
        }
        while i + 1 < points.len() {
            let next = &points[i + 1];
            if next.gap || next.sample.quality != quality || next.at_us <= points[i].at_us {
                break;
            }
            if let Some(v) = peak {
                let value = observed(t, i + 1)?;
                if value <= threshold.above {
                    break;
                }
                peak = Some(v.max(value));
            }
            i += 1;
        }
        let interval = Interval {
            from_us: p.at_us,
            through_us: points[i].at_us,
        };
        let observations = i - first + 1;
        let condition = if peak.is_none() {
            fault(quality)
        } else if transitions
            .iter()
            .any(|w| w.from_us <= interval.from_us && w.through_us >= interval.through_us)
        {
            Condition::Transition
        } else if observations >= threshold.minimum_samples
            && interval.through_us - interval.from_us >= threshold.minimum_duration_us
        {
            Condition::Sustained
        } else {
            Condition::Spike
        };
        out.push(Episode {
            condition,
            interval,
            input: Input::at(t, p, &points[i]),
            observations,
            quality,
            peak,
            threshold,
            first,
            last: i,
        });
        i += 1;
    }
    Ok(out)
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
pub enum Suspect {
    Cpu,
    Gpu,
    ThermalThrottle,
    PowerLimit,
    Memory,
    Vram,
    Storage,
    Scheduling,
    InterruptDpc,
    FramePacing,
}
struct Rule {
    trigger: &'static str,
    unit: &'static str,
    alternative: &'static str,
    follow: &'static str,
}
impl Suspect {
    fn rule(self) -> Rule {
        use Suspect::*;
        let (trigger,unit,alternative,follow)=match self{
            Cpu=>("CPU busy","%","background work or a short compilation burst","measure per-thread ready time and foreground work rate"),
            Gpu=>("GPU engine busy","%","queued rendering or a frame cap","measure adapter-specific GPU execution and present intervals"),
            ThermalThrottle=>("reported thermal throttle flag","bool","a simultaneous platform power constraint","verify the device limit reason and effective clock trace"),
            PowerLimit=>("reported power limit flag","bool","normal boost policy or an AC transition","measure supported power-limit reasons and useful throughput under matched AC state"),
            Memory=>("commit pressure","%","reserved but untouched address space","measure hard faults and working-set trims"),
            Vram=>("local VRAM budget pressure","%","reusable allocations or shared-memory accounting","measure per-adapter residency and evictions"),
            Storage=>("storage service latency","ms","background I/O or cache flushes","align per-device queue depth with process I/O"),
            Scheduling=>("thread ready delay","ms","priority policy or a competing task","measure ready-to-running intervals on the affected threads"),
            InterruptDpc=>("ISR or DPC duration","ms","a short device activity burst","measure interrupt and DPC duration by module in an approved trace"),
            FramePacing=>("present interval","ms","VSync, a frame cap or a loading transition","compare displayed and submitted frames against the target cadence"),
        };
        Rule {
            trigger,
            unit,
            alternative,
            follow,
        }
    }
}
/// The caller explicitly binds each role to a reviewed descriptor and a workload target.
/// A thermal zone or a power number cannot substitute for a hardware limit flag.
pub struct Binding<'a> {
    pub track: &'a Track,
    pub threshold: Threshold,
}
#[derive(Debug, Serialize)]
pub struct Evidence {
    pub input: Input,
    pub original_id: String,
    pub unit: String,
    pub source: String,
    pub provider: String,
    pub generation: u64,
    pub class: Class,
    pub verification: Verification,
    pub timing: TimingModel,
    pub peak: f64,
    pub above: f64,
    pub observations: usize,
    pub interval: Interval,
    pub quality: Quality,
    pub max_value_uncertainty: Option<f64>,
}
#[derive(Debug, Serialize)]
pub struct Finding {
    pub id: String,
    pub suspect: Suspect,
    pub observed_condition: String,
    pub supporting_metrics: [Evidence; 2],
    pub event_intervals: Vec<Interval>,
    pub run: String,
    pub boot: String,
    pub confidence: &'static str,
    pub uncertainty: &'static str,
    pub alternatives: [&'static str; 2],
    pub data_quality: &'static str,
    pub follow_up: [&'static str; 2],
}
fn support(t: &Track, e: &Episode) -> Result<Evidence, Fault> {
    let d = &t.source.descriptor;
    Ok(Evidence {
        input: Input::at(t, &t.points[e.first], &t.points[e.last]),
        original_id: d.original_id.clone(),
        unit: d.unit.clone(),
        source: d.source.clone(),
        provider: t.source.provider.clone(),
        generation: t.source.generation,
        class: d.class,
        verification: d.verification,
        timing: t.timing,
        peak: e.peak.ok_or(Fault::Unavailable)?,
        above: e.threshold.above,
        observations: e.observations,
        interval: e.interval,
        quality: e.quality,
        max_value_uncertainty: t.points[e.first..=e.last]
            .iter()
            .filter_map(|p| p.sample.uncertainty)
            .reduce(f64::max),
    })
}

/// Require two distinct, contemporaneous sustained signals. Return no finding for isolated spikes,
/// normal transitions, unavailable providers, ambiguous ordering or a missing impact measurement.
pub fn diagnose(
    suspect: Suspect,
    pressure: Binding<'_>,
    delay_ms: Binding<'_>,
    transitions: &[Interval],
) -> Result<Vec<Finding>, Fault> {
    let rule = suspect.rule();
    let (a, b) = (pressure.track, delay_ms.track);
    a.compatible_run(b)?;
    if (a.source.provider == b.source.provider && a.source.descriptor.id == b.source.descriptor.id)
        || b.unit() != "ms"
        || b.source.descriptor.kind != Kind::Gauge
        || delay_ms.threshold.above <= 0.
        || pressure.threshold.above < 0.
    {
        return Err(Fault::Incompatible);
    }
    if rule.unit == "bool" {
        if a.source.descriptor.kind != Kind::Boolean
            || pressure.threshold.above >= 1.
            || !matches!(
                a.source.descriptor.class,
                Class::DriverReport | Class::Physical | Class::OperatingSystem | Class::Synthetic
            )
        {
            return Err(Fault::Incompatible);
        }
    } else if a.unit() != rule.unit || a.source.descriptor.kind != Kind::Gauge {
        return Err(Fault::Incompatible);
    }
    let sustained = |binding: Binding<'_>| -> Result<Vec<Episode>, Fault> {
        Ok(detect(binding.track, binding.threshold, transitions)?
            .into_iter()
            .filter(|e| e.condition == Condition::Sustained)
            .collect())
    };
    let pressures = sustained(pressure)?;
    let delays = sustained(delay_ms)?;
    let mut findings = Vec::new();
    let mut start = 0;
    for x in &pressures {
        while start < delays.len() && delays[start].interval.through_us < x.interval.from_us {
            start += 1
        }
        for y in delays[start..]
            .iter()
            .take_while(|y| y.interval.from_us <= x.interval.through_us)
        {
            let from = (x.interval.from_us + a.timing.uncertainty_us)
                .max(y.interval.from_us + b.timing.uncertainty_us);
            let end = x
                .interval
                .through_us
                .saturating_sub(a.timing.uncertainty_us)
                .min(
                    y.interval
                        .through_us
                        .saturating_sub(b.timing.uncertainty_us),
                );
            if end <= from
                || end - from
                    < x.threshold
                        .minimum_duration_us
                        .max(y.threshold.minimum_duration_us)
            {
                continue;
            }
            let overlap = Interval {
                from_us: from,
                through_us: end,
            };
            if transitions.iter().any(|w| w.overlaps(overlap)) {
                continue;
            }
            let confirmed = |t: &Track, e: &Episode| {
                t.points[e.first..=e.last]
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| {
                        (from..=end).contains(&p.at_us)
                            && observed(t, e.first + i).is_ok_and(|v| {
                                v - p.sample.uncertainty.unwrap_or(0.) > e.threshold.above
                            })
                    })
                    .count()
                    >= e.threshold.minimum_samples
            };
            if !confirmed(a, x) || !confirmed(b, y) {
                continue;
            }
            if findings.len() >= 128 {
                return Err(Fault::Exhausted);
            }
            let fixture = [a, b].iter().any(|t| {
                t.source.descriptor.class == Class::Synthetic
                    || matches!(
                        t.source.descriptor.verification,
                        Verification::Synthetic | Verification::Unverified
                    )
            });
            findings.push(Finding{
                id:format!("echo.v1.{suspect:?}.{}.{}.{}.{}.{}",a.source.stream,x.input.metric,b.source.stream,y.input.metric,from),
                suspect,observed_condition:format!("{} and independent latency exceeded their configured targets together",rule.trigger),
                supporting_metrics:[support(a,x)?,support(b,y)?],event_intervals:vec![overlap],run:a.source.run.clone(),boot:a.source.boot.clone(),
                confidence:if fixture{"fixture or unverified input"}else{"low, observational"},
                uncertainty:"Temporal association only. Unreported measurement error and unobserved competing work remain possible.",
                alternatives:[rule.alternative,"collector overhead or a coincident change in workload"],
                data_quality:"Consecutive good observations with overlapping timing bounds. Missing numeric uncertainty is unknown.",
                follow_up:[rule.follow,"repeat under matched conditions with independent timing evidence"],
            });
        }
    }
    Ok(findings)
}

/// Read the existing Sentinel snapshot without scheduling a provider call. A provider
/// outage may produce no batch at all, so distinguish it from a missing series.
#[derive(Debug, Serialize)]
pub struct Availability {
    pub provider: String,
    pub metric: String,
    pub stamp: Stamp,
    pub state: Capability,
    pub fault: Option<Fault>,
    pub quality: Option<Quality>,
    pub observation_age_us: Option<u64>,
}
pub fn availability(
    host: &impl Telemetry,
    provider: &str,
    metric: &str,
    now: &Stamp,
) -> Result<Availability, Fault> {
    now.validate()?;
    let c = host.discover(provider)?;
    let d = c
        .metrics
        .iter()
        .find(|d| d.id == metric)
        .ok_or(Fault::Unsupported)?;
    let health = host.health(provider)?;
    let state = if health.state != Capability::Available {
        health.state
    } else {
        d.state
    };
    let mut result = Availability {
        provider: provider.into(),
        metric: metric.into(),
        stamp: now.clone(),
        state,
        fault: health.last_fault,
        quality: None,
        observation_age_us: None,
    };
    if state == Capability::Available {
        match host.live(provider, now) {
            Ok(batch) => {
                if batch.generation != c.generation {
                    return Err(Fault::Conflict);
                }
                if let Some(s) = batch.samples.iter().find(|s| s.id == metric) {
                    result.quality = Some(s.quality);
                    result.observation_age_us = Some(s.age_us);
                } else {
                    result.quality = Some(Quality::Missing)
                }
            }
            Err(Fault::Unavailable) => result.quality = Some(Quality::Missing),
            Err(e) => return Err(e),
        }
    }
    Ok(result)
}
