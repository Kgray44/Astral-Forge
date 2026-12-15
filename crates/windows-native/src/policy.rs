//! T10 registration inputs. Discovery is never an instruction to schedule.
use super::*;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions},
    runtime::Runtime,
    worker::Worker,
};
use serde_json::{json, Value as Json};
use std::{path::Path, time::Duration};

pub const RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_TASK_SCAN: usize = 65_536;
pub const MAX_TASK_PROBES: usize = 512;
pub const LARGE_FAMILY: usize = 128;
pub const LARGE_EXPANSION: usize = 4096;

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub group: &'static str,
    pub catalog: usize,
    pub active: usize,
    pub refresh_s: u64,
    pub cost: &'static str,
    pub defaults: &'static [&'static str],
}
pub fn policy(group: &str) -> Result<Policy, Fault> {
    let group = *GROUPS.iter().find(|g| **g == group).ok_or(Fault::Invalid)?;
    let defaults: &[&str] = match group {
        "core" => &[
            "cpu_busy",
            "ready",
            "processes",
            "threads",
            "uptime",
            "switches",
            "faults",
        ],
        "memory" => &["load", "PhysicalAvailable", "page_size", "commit_pressure"],
        "power" => &["ac", "charge", "saver"],
        _ => &[],
    };
    let (catalog, active, refresh_s, cost) = match group {
        "core" => (32, 16, 60, "moderate"),
        "memory" => (16, 16, 60, "low"),
        "power" => (32, 16, 30, "low"),
        "network" => (640, 64, 15, "moderate"),
        "disk" => (192, 48, 30, "moderate"),
        "gpu" => (512, 32, 10, "expensive"),
        "process" => (640, 40, 5, "expensive"),
        "thread" => (384, 24, 5, "expensive"),
        "display" => (96, 32, 30, "moderate"),
        "audio" => (192, 32, 30, "expensive"),
        "inventory" => (768, 32, 300, "expensive"),
        "events" => (32, 16, 30, "expensive"),
        _ => return Err(Fault::Invalid),
    };
    Ok(Policy {
        group,
        catalog,
        active,
        refresh_s,
        cost,
        defaults,
    })
}
impl Policy {
    pub fn modes(self, focused: bool) -> Vec<Mode> {
        match self.group {
            "inventory" | "audio" | "events" | "gpu" => vec![Mode::OnDemand],
            "process" | "thread" if !focused => vec![Mode::OnDemand],
            _ => vec![Mode::Poll, Mode::OnDemand],
        }
    }
    pub fn budget(self) -> Budget {
        Budget {
            activities: [Activity::Background].into(),
            duration_us: 180_000_000,
            period_us: cadence(self.group).default_us,
            series: self.active as u32,
            write_bytes: [0; 2],
            exclusive: if matches!(self.group, "core" | "disk" | "gpu") {
                vec![format!("pdh.windows.{}", self.group)]
            } else {
                vec![]
            },
        }
    }
    /// Priority and cost reflect the entire acquisition group, even for a single ID.
    pub fn classify(self, d: &Descriptor) -> (&'static str, &'static str) {
        if d.state != Capability::Available
            || d.taxonomy != format!("windows.{}.{}", self.group, d.name)
        {
            ("disabled", self.cost)
        } else if self.defaults.contains(&d.name.as_str()) {
            ("baseline", self.cost)
        } else if self.cost == "expensive" {
            ("diagnostic", self.cost)
        } else {
            ("detail", self.cost)
        }
    }
    pub fn baseline(self, c: &Catalog) -> Result<Vec<String>, Fault> {
        if c.provider != format!("windows.{}", self.group) || c.metrics.len() > self.catalog {
            return Err(Fault::Invalid);
        }
        c.validate()?;
        let mut names = BTreeSet::new();
        let mut ids = Vec::new();
        for d in &c.metrics {
            if self.classify(d).0 == "baseline" {
                if !names.insert(&d.name) || ids.len() >= self.active {
                    return Err(Fault::Conflict);
                }
                ids.push(d.id.clone());
            }
        }
        Ok(ids)
    }
}

/// Fixed installation names allow T0 Worker::start to select a group without
/// racing on per-worker process environment changes.
pub fn worker_name(group: &str) -> Result<String, Fault> {
    Ok(format!("astral-windows-{}.exe", policy(group)?.group))
}

/// The caller owns the trusted absolute installation directory and boot epoch.
/// Connecting discovers metadata. Call Runtime::configure separately for opted-in IDs.
pub fn connect(
    runtime: &mut Runtime,
    root: &Path,
    group: &str,
    conditions: &Conditions,
    cancel: &Cancellation,
) -> Result<(), Fault> {
    cancel.check()?;
    let plan = policy(group)?;
    let path = root.join(worker_name(group)?);
    let worker = Worker::start(&path, Duration::from_secs(15))?;
    runtime.connect(
        &format!("windows.{group}"),
        worker,
        plan.budget(),
        conditions,
        cancel,
    )
}

pub fn manifest() -> Json {
    let providers: Vec<_> = GROUPS
        .iter()
        .map(|group| {
            let p = policy(group).unwrap();
            let b = p.budget();
            let c = cadence(group);
            json!({
                "provider": format!("windows.{group}"),
                "group": group,
                "worker": worker_name(group).unwrap(),
                "version": VERSION_STR,
                "catalog_limit": p.catalog,
                "active_limit": p.active,
                "cost": p.cost,
                "refresh_s": p.refresh_s,
                "cadence_us": {
                    "minimum": c.min_us,
                    "recommended": c.default_us,
                    "maximum": c.max_us,
                    "stale": c.stale_us
                },
                "baseline_names": p.defaults,
                "other_priority": if p.cost=="expensive" {"diagnostic"} else {"detail"},
                "modes": p.modes(false),
                "exclusive": b.exclusive,
                "lease_us": b.duration_us
            })
        })
        .collect();
    json!({
        "sentinel_version": VERSION,
        "source_binary": "astral-windows.exe",
        "arguments": [],
        "environment": {"ASTRAL_WINDOWS_BOOT":"host boot epoch"},
        "activity": "Background",
        "automatic_subscription": false,
        "privileges": ["caller token"],
        "response_limit_bytes": RESPONSE_BYTES,
        "default_requires": "Available",
        "max_task_scan": MAX_TASK_SCAN,
        "max_task_probes": MAX_TASK_PROBES,
        "expensive_at_instances": LARGE_FAMILY,
        "expensive_at_combinations": LARGE_EXPANSION,
        "providers": providers
    })
}
