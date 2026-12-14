use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn ticks() -> u64 {
    unsafe { GetTickCount64() }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Quality {
    Measured,
    Derived,
    Estimated,
    Unsupported,
    Denied,
    Missing,
    Reset,
    Stale,
}
pub type Reading = Result<f64, Quality>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Metric {
    pub name: String,
    pub device: String,
    pub unit: String,
    pub source: String,
    pub quality: Quality,
    pub value: Option<f64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Batch {
    pub version: u8,
    pub utc: u64,
    pub mono: u64,
    pub boot: u64,
    pub run: u64,
    pub seq: u64,
    pub interval: u64,
    pub gap: bool,
    pub cpu: String,
    pub gpu: String,
    pub metrics: BTreeMap<String, Metric>,
}

impl Batch {
    pub fn put(
        &mut self,
        id: &str,
        name: &str,
        device: &str,
        unit: &str,
        source: &str,
        read: Reading,
    ) {
        let good = read.and_then(|v| {
            if v.is_finite() && (v >= 0. || unit == "°C") && (unit != "%" || v <= 100.) {
                Ok(v)
            } else {
                Err(Quality::Missing)
            }
        });
        self.metrics.insert(
            id.into(),
            Metric {
                name: name.into(),
                device: device.into(),
                unit: unit.into(),
                source: source.into(),
                quality: good.err().unwrap_or(Quality::Measured),
                value: good.ok(),
            },
        );
    }
    pub fn derived(&mut self, key: &str) {
        if let Some(metric) = self.metrics.get_mut(key) {
            if metric.value.is_some() {
                metric.quality = Quality::Derived
            }
        }
    }
}
pub struct Clock {
    boot: u64,
    run: u64,
    last: u64,
    utc: u64,
    seq: u64,
}
impl Clock {
    pub fn new() -> Self {
        let run = now();
        Self {
            boot: run.saturating_sub(ticks()).div_ceil(1000) * 1000,
            run,
            last: 0,
            utc: 0,
            seq: 0,
        }
    }
    pub(crate) fn stamp(&self, utc: u64, mono: u64) -> astral_sentinel::v1::Stamp {
        astral_sentinel::v1::Stamp {
            boot: format!("phase1.{}", self.boot),
            run: format!("phase1.{}.{}", self.boot, self.run),
            mono_us: mono * 1000,
            utc_us: utc * 1000,
        }
    }
    pub fn next(&mut self, utc: u64, mono: u64) -> Batch {
        self.next_at(utc, mono, 1000)
    }
    pub(crate) fn next_at(&mut self, utc: u64, mono: u64, expected_ms: u64) -> Batch {
        let interval = mono.saturating_sub(self.last);
        let gap = self.seq == 0
            || !(500..=expected_ms + 1100).contains(&interval)
            || utc.abs_diff(self.utc + interval) > 500;
        self.last = mono;
        self.utc = utc;
        self.seq += 1;
        Batch {
            version: 1,
            utc,
            mono,
            boot: self.boot,
            run: self.run,
            seq: self.seq,
            interval: if self.seq == 1 { 0 } else { interval },
            gap,
            ..Default::default()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discontinuities() {
        let mut c = Clock::new();
        assert!(c.next(2000, 1000).gap);
        assert!(!c.next(3000, 2000).gap);
        assert!(c.next(1000, 3000).gap);
        assert!(c.next(9000, 11000).gap);
    }
    #[test]
    fn invalid_is_not_zero() {
        for r in [Ok(f64::NAN), Ok(-1.), Ok(101.), Err(Quality::Denied)] {
            let mut b = Batch::default();
            b.put("busy", "Load", "cpu", "%", "PDH", r);
            assert_eq!(b.metrics["busy"].value, None);
            if r.is_err() {
                assert_eq!(b.metrics["busy"].quality, Quality::Denied)
            }
        }
    }
}
