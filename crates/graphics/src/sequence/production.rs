//! Reproduce the functional controller's independent D3D9 overlap check.
//! CPUStartQPC or TimeInQPC can establish overlap, never optical latency.
use super::{parse, require, Manifest};
use astral_sentinel::v1::{Batch, Fault, Quality, Value};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    d3d9_present_ok: usize,
    rows: usize,
    clock: String,
    rows_in_production_window: usize,
    positive_display_intervals: usize,
    modes: Vec<String>,
    overlap_us: u64,
    governor_checks: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Surface {
    pid: u32,
    controller_stopped: bool,
    other_status: i32,
    d3d9_present_ok: usize,
    qpc_intervals: Vec<(String, String)>,
}
pub(super) struct Evidence {
    calls: usize,
    lo: u64,
    hi: u64,
    chain: Option<String>,
    modes: BTreeSet<String>,
    times: Vec<u64>,
    displayed: usize,
}
impl Evidence {
    pub(super) fn new(raw: &[u8], m: &Manifest) -> Result<Self, Fault> {
        let s: Surface = parse(raw)?;
        let calls = s.qpc_intervals.len();
        require(
            s.pid == m.pid
                && s.controller_stopped
                && s.other_status == 0
                && (2..=160).contains(&calls)
                && s.d3d9_present_ok == calls,
        )?;
        let mut lo = 0;
        let mut hi = 0;
        for (a, b) in s.qpc_intervals {
            let start = a.parse::<u64>().map_err(|_| Fault::Invalid)?;
            let end = b.parse::<u64>().map_err(|_| Fault::Invalid)?;
            require(start > hi && end >= start)?;
            if lo == 0 {
                lo = start;
            }
            hi = end;
        }
        Ok(Self {
            calls,
            lo,
            hi,
            chain: None,
            modes: BTreeSet::new(),
            times: vec![],
            displayed: 0,
        })
    }

    pub(super) fn push(&mut self, b: &Batch, m: &Manifest) -> Result<(), Fault> {
        let get = |key: &str| {
            b.samples
                .iter()
                .find(|s| s.id == key && s.quality == Quality::Good)
                .and_then(|s| s.value.as_ref())
        };
        let text = |key: &str| match get(key) {
            Some(Value::Enumeration(v)) if !v.is_empty() => Ok(v.as_str()),
            _ => Err(Fault::Invalid),
        };
        let chain = text("SwapChainAddress")?;
        require(
            self.times.len() < self.calls
                && text("ProcessID")? == m.pid.to_string()
                && text("FrameType")? == "Application"
                && text("PresentRuntime")? == "D3D9"
                && self.chain.get_or_insert_with(|| chain.into()) == chain,
        )?;
        self.modes.insert(text("PresentMode")?.into());
        let (clock, display) = if m.conditions.v2 {
            ("CPUStartQPC", "DisplayedTime")
        } else {
            ("TimeInQPC", "MsBetweenDisplayChange")
        };
        let t = text(clock)?.parse::<u64>().map_err(|_| Fault::Invalid)?;
        require(self.times.last().is_none_or(|last| *last < t))?;
        self.times.push(t);
        if matches!(get(display),Some(Value::Gauge(n)) if *n>0.) {
            self.displayed += 1;
        }
        Ok(())
    }

    pub(super) fn finish(self, m: &Manifest) -> Result<(), Fault> {
        let r = m.production.as_ref().ok_or(Fault::Invalid)?;
        let inside: Vec<_> = self
            .times
            .iter()
            .copied()
            .filter(|t| (self.lo..=self.hi).contains(t))
            .collect();
        require(inside.len() >= 2 && self.displayed >= 2 && r.governor_checks > 0 && m.qpc_hz > 0)?;
        let span = u128::from(inside[inside.len() - 1] - inside[0]);
        let hz = u128::from(m.qpc_hz);
        require(
            span * 2 >= hz * u128::from(m.conditions.seconds)
                && r.d3d9_present_ok == self.calls
                && r.rows == self.times.len()
                && r.clock
                    == if m.conditions.v2 {
                        "CPUStartQPC"
                    } else {
                        "TimeInQPC"
                    }
                && r.rows_in_production_window == inside.len()
                && r.positive_display_intervals == self.displayed
                && r.modes.iter().eq(self.modes.iter())
                && u128::from(r.overlap_us) == span * 1_000_000 / hz,
        )
    }
}
