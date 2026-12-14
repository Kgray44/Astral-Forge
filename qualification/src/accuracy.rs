//! Compare two single-provider tapes. Preserve raw evidence in the input, emit aggregates only.
use astral_sentinel::{hub::Hub, v1::*};
use serde_json::{json, Value as Json};

struct Point {
    at: u64,
    window: u64,
    value: f64,
    uncertainty: Option<f64>,
}
struct Series<'a> {
    provider: &'a str,
    stamp: &'a Stamp,
    metric: &'a Descriptor,
    device: String,
    seen: usize,
    points: Vec<Point>,
}

fn series<'a>(hub: &'a Hub, id: &str) -> Result<Series<'a>, Fault> {
    let (catalog, first) = hub.evidence(1).ok_or(Fault::Unavailable)?;
    let m = catalog
        .metrics
        .iter()
        .find(|m| m.id == id)
        .ok_or(Fault::Unsupported)?;
    if m.kind != Kind::Gauge
        || !matches!(
            m.class,
            Class::OperatingSystem | Class::DriverReport | Class::Physical | Class::Synthetic
        )
    {
        return Err(Fault::Unsupported);
    }
    let device = catalog
        .devices
        .iter()
        .find(|d| d.local_id == m.device)
        .ok_or(Fault::Invalid)?
        .canonical()?;
    let mut out = Series {
        provider: &catalog.provider,
        stamp: &first.stamp,
        metric: m,
        device,
        seen: 0,
        points: vec![],
    };
    for i in 1..=hub.retained().0 as u64 {
        let (c, b) = hub.evidence(i).ok_or(Fault::Exhausted)?;
        if c != catalog {
            return Err(Fault::Incompatible);
        }
        let Some(s) = b.samples.iter().find(|s| s.id == id) else {
            continue;
        };
        out.seen += 1;
        if s.quality != Quality::Good
            || s.age_us >= m.cadence.stale_us
            || (b.gap && (i > 1 || s.interval_us != 0))
        {
            continue;
        }
        let Some(Value::Gauge(value)) = s.value else {
            return Err(Fault::Invalid);
        };
        let at = b
            .stamp
            .mono_us
            .checked_sub(s.age_us)
            .ok_or(Fault::Invalid)?;
        if at < s.interval_us || out.points.last().is_some_and(|p| p.at >= at) {
            return Err(Fault::Invalid);
        }
        out.points.push(Point {
            at,
            window: s.interval_us,
            value,
            uncertainty: s.uncertainty,
        });
    }
    Ok(out)
}

/// Align monotonically, nearest unused end time per slower observation, earlier tie first.
/// Exact widths only. Half a reporting step per independently rounded source.
pub fn compare(
    a: &Hub,
    left: &str,
    b: &Hub,
    right: &str,
    skew_us: u64,
    steps: [f64; 2],
) -> Result<Json, Fault> {
    let mut x = series(a, left)?;
    let mut y = series(b, right)?;
    if x.provider == y.provider
        || x.metric.source == y.metric.source
        || x.device != y.device
        || x.stamp.boot != y.stamp.boot
        || x.stamp.run != y.stamp.run
        || x.metric.unit != y.metric.unit
        || x.metric.taxonomy != y.metric.taxonomy
        || x.metric.semantics != y.metric.semantics
        || x.metric.class != y.metric.class
    {
        return Err(Fault::Incompatible);
    }
    let rounding = (steps[0] + steps[1]) / 2.;
    if steps.iter().any(|v| !v.is_finite() || *v < 0.)
        || !rounding.is_finite()
        || skew_us > x.metric.cadence.stale_us.min(y.metric.cadence.stale_us) / 2
    {
        return Err(Fault::Invalid);
    }
    let seen = [x.seen, y.seen];
    let eligible = [x.points.len(), y.points.len()];
    let reverse = x.points.len() > y.points.len();
    if reverse {
        std::mem::swap(&mut x, &mut y)
    }
    let mut next = 0;
    let mut differences = vec![];
    let (mut unknown, mut outside, mut max_skew) = (0, 0, 0);
    for p in &x.points {
        while next < y.points.len() && y.points[next].at.saturating_add(skew_us) < p.at {
            next += 1;
        }
        let Some((i, q)) = y
            .points
            .iter()
            .enumerate()
            .skip(next)
            .take_while(|(_, q)| q.at <= p.at + skew_us)
            .filter(|(_, q)| q.window == p.window)
            .min_by_key(|(_, q)| p.at.abs_diff(q.at))
        else {
            continue;
        };
        next = i + 1;
        let delta = if reverse {
            q.value - p.value
        } else {
            p.value - q.value
        };
        if !delta.is_finite() {
            return Err(Fault::Invalid);
        }
        max_skew = max_skew.max(p.at.abs_diff(q.at));
        differences.push(delta);
        match (p.uncertainty, q.uncertainty) {
            (Some(u), Some(v)) if (u + v + rounding).is_finite() => {
                outside += usize::from(delta.abs() > u + v + rounding)
            }
            _ => unknown += 1,
        }
    }
    let n = differences.len();
    if n == 0 {
        return Err(Fault::Unavailable);
    }
    let bias = differences.iter().sum::<f64>() / n as f64;
    if !bias.is_finite() {
        return Err(Fault::Invalid);
    }
    let mut errors = differences.iter().map(|d| d.abs()).collect::<Vec<_>>();
    errors.sort_by(f64::total_cmp);
    Ok(
        json!({"class":x.metric.class,"seen":seen,"eligible":eligible,"pairs":n,
        "max_skew_us":max_skew,"left_minus_right_mean":bias,"rounding_bound":rounding,
        "p95_abs":errors[(95*n).div_ceil(100)-1],"max_abs":errors[n-1],
        "unknown_bounds":unknown,"outside_known_bounds":outside,"qualification":"requires review"}),
    )
}
