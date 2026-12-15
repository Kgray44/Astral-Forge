//! Deterministic Sentinel v1 traffic. Counts follow T1's discovery scale, not captured values.
use astral_echo::{
    store::{DAY, SECOND},
    v1::*,
};
use astral_sentinel::sdk::{gauge, reading};
use std::{collections::BTreeMap, sync::Arc};

pub const SECONDS: u64 = 60;
pub const RAW: u64 = 35 * SECOND;
pub const END: u64 = DAY + (SECONDS + 1) * SECOND - 1;
pub const BOOT: &str = "synthetic-boot";
pub const RUN: &str = "mixed-60";
pub const CORE: &str = "synthetic.system";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    System,
    Gpu,
    Process,
    Thread,
    Graphics,
    Etw,
}
pub struct Source {
    pub family: Family,
    pub catalog: Arc<Catalog>,
    pub active: usize,
    sequence: u64,
    seed: u64,
}

impl Family {
    fn spec(self) -> (&'static str, usize, usize, DeviceKind) {
        match self {
            Self::System => (CORE, 1656, 1656, DeviceKind::System),
            Self::Gpu => ("synthetic.gpu", 1245, 1245, DeviceKind::Gpu),
            Self::Process => ("synthetic.process", 6920, 20, DeviceKind::Process),
            Self::Thread => ("synthetic.thread", 8190, 6, DeviceKind::Thread),
            Self::Graphics => ("synthetic.present", 1, 1, DeviceKind::Display),
            Self::Etw => ("synthetic.etw", 1, 1, DeviceKind::System),
        }
    }
    fn cadence(self, i: usize) -> u64 {
        match self {
            Self::System if i < 32 => 100_000,
            Self::Gpu if i < 16 => 200_000,
            Self::Process | Self::Thread => 5 * SECOND,
            Self::Graphics => 16_667,
            Self::Etw => 100_000,
            _ => SECOND,
        }
    }
    fn event(self) -> bool {
        matches!(self, Self::Graphics | Self::Etw)
    }
    fn task(self) -> bool {
        matches!(self, Self::Process | Self::Thread)
    }
}

pub fn sources(active: usize, seed: u64) -> Vec<Source> {
    use Family::*;
    let (gpu, tasks) = match active {
        1000 => (48, 400),
        5000 => (248, 2300),
        10000 => (748, 4550),
        _ => panic!("unsupported scale"),
    };
    let all: Vec<_> = [
        (System, 150),
        (Gpu, gpu),
        (Process, tasks),
        (Thread, tasks),
        (Graphics, 1),
        (Etw, 1),
    ]
    .into_iter()
    .map(|(family, active)| Source {
        family,
        active,
        sequence: 0,
        seed,
        catalog: Arc::new(catalog(family, 1)),
    })
    .collect();
    assert_eq!(all.iter().map(|s| s.active).sum::<usize>(), active);
    assert_eq!(
        all.iter().map(|s| s.catalog.metrics.len()).sum::<usize>(),
        18_011 + 2
    );
    all
}

fn catalog(f: Family, generation: u64) -> Catalog {
    let (provider, n, group, kind) = f.spec();
    let mut devices = Vec::new();
    let mut metrics = Vec::with_capacity(n);
    for j in 0..n / group {
        // One in eight task IDs gets a new creation time on rediscovery, including active IDs.
        let epoch = if j % 8 == 0 { generation } else { 1 };
        let device = format!("device.{j}");
        let anchor = if f.task() {
            Anchor::Task {
                boot: BOOT.into(),
                id: 100 + j as u32,
                creation_ticks: (1000000 * epoch + j as u64).to_string(),
            }
        } else {
            Anchor::Boot {
                boot: BOOT.into(),
                key: provider.into(),
            }
        };
        devices.push(Device {
            local_id: device.clone(),
            kind,
            anchor,
            label: format!("Synthetic {f:?} {j}"),
            state: Capability::Available,
        });
        for k in 0..group {
            let i = j * group + k;
            let id = format!("{provider}.{j}.{k}");
            let mut d = gauge(
                &id,
                &format!("{f:?} signal {k}"),
                "Deterministic mixed workload",
            );
            d.original_id = format!("fixture/{provider}/instance-{j}/field-{k}");
            d.class = Class::Synthetic;
            d.verification = Verification::Synthetic;
            d.device = device.clone();
            d.taxonomy = format!("fixture.{f:?}");
            d.semantics = format!("synthetic {provider} field {k}, instance {j}, host monotonic");
            d.kind = if f.event() {
                Kind::Event
            } else if i % 4 == 1 {
                Kind::Cumulative {
                    bits: 64,
                    wraps: false,
                }
            } else {
                Kind::Gauge
            };
            d.unit = match d.kind {
                Kind::Event => "event",
                Kind::Cumulative { .. } => "bytes",
                _ => "%",
            }
            .into();
            d.original_unit = d.unit.clone();
            let period = f.cadence(i);
            d.cadence = Cadence {
                min_us: if f.event() { 1 } else { period },
                default_us: period,
                max_us: 60 * SECOND,
                stale_us: period * 3,
            };
            metrics.push(d);
        }
    }
    let c = Catalog {
        provider: provider.into(),
        provider_version: "synthetic.v1".into(),
        generation,
        modes: vec![if f.event() { Mode::Event } else { Mode::Poll }],
        dependencies: Default::default(),
        privileges: Default::default(),
        conflicts: Vec::new(),
        devices,
        metrics,
    };
    c.validate().expect("valid T0 catalog");
    c
}

impl Source {
    pub fn tick(&mut self, second: u64) -> Vec<Batch> {
        let f = self.family;
        if f.task() && second > 1 && (second - 1).is_multiple_of(20) {
            self.catalog = Arc::new(catalog(f, self.catalog.generation + 1));
            self.sequence = 0;
        }
        let calls = match f {
            Family::System => 10,
            Family::Gpu => 5,
            Family::Process | Family::Thread if !(second - 1).is_multiple_of(5) => 0,
            Family::Graphics => 60,
            Family::Etw if second.is_multiple_of(15) => 144,
            Family::Etw => 8 + (second + self.seed) % 5,
            _ => 1,
        };
        let mut out = Vec::new();
        for call in 0..calls {
            self.sequence += 1;
            let c = &self.catalog;
            let at = second * SECOND + call * SECOND / calls;
            let n = match f {
                Family::System if call > 0 => 32,
                Family::Gpu if call > 0 => 16,
                _ => self.active,
            };
            let samples = c.metrics[..n]
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let noise = (at.wrapping_mul(6364136223846793005)
                        ^ (i as u64 * 71237 + self.seed))
                        .rotate_left(13);
                    let value = match d.kind {
                        Kind::Event => Value::Event(BTreeMap::from([
                            (
                                "code".into(),
                                if f == Family::Graphics {
                                    "present".into()
                                } else {
                                    "context-switch".into()
                                },
                            ),
                            ("ordinal".into(), self.sequence.to_string()),
                            ("source_slot".into(), (noise % 32).to_string()),
                        ])),
                        Kind::Cumulative { .. } => {
                            Value::Count((at * (i as u64 + 1) + self.seed).to_string())
                        }
                        _ => Value::Gauge((noise % 10001) as f64 / 100.),
                    };
                    let mut s = reading(&d.id, value);
                    s.age_us = if f.event() {
                        500 + noise % 4000
                    } else {
                        noise % 250
                    };
                    s.interval_us = if f.event() { 0 } else { d.cadence.default_us };
                    if f.task() && i % 97 == 0 {
                        s.expire(Quality::Denied)
                    } else if f.task()
                        && (second == 16 || second == 36)
                        && (i / f.spec().2).is_multiple_of(8)
                    {
                        s.expire(Quality::Gone)
                    }
                    s
                })
                .collect();
            out.push(Batch {
                provider: c.provider.clone(),
                provider_version: c.provider_version.clone(),
                generation: c.generation,
                sequence: self.sequence,
                stamp: Stamp {
                    boot: BOOT.into(),
                    run: RUN.into(),
                    mono_us: at,
                    utc_us: DAY + at,
                },
                gap: self.sequence == 1,
                samples,
            });
        }
        out
    }
}
