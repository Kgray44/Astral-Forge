mod common;
use astral_echo::{derived::*, diagnostic::*, store::*, track::*, v1::*, workload::*};
use astral_sentinel::sdk::reading;
use common::*;
use std::collections::BTreeMap;

fn loaded(c: &Catalog, b: &[Batch], timing: TimingModel) -> Track {
    let mut s = store();
    let cancel = Cancellation::default();
    let id = s.append(c, b, Tier::Raw, &cancel).unwrap();
    s.track(id, "test.0", &window(), timing, &cancel).unwrap()
}
fn gauge(unit: &str, values: &[f64]) -> Track {
    let (c, b) = fixture(unit, values);
    loaded(&c, &b, TimingModel::default())
}
fn span(start: u64, end: u64) -> Interval {
    Interval {
        from_us: start * SECOND,
        through_us: end * SECOND,
    }
}

#[test]
fn exact_counter_delta_reset_wrap_and_missing_samples() {
    let (mut c, mut b) = fixture("bytes", &[0.; 6]);
    c.metrics[0].kind = Kind::Cumulative {
        bits: 64,
        wraps: true,
    };
    for (batch, v) in b.iter_mut().zip([u64::MAX - 5, u64::MAX - 1, 1, 0, 7, 9]) {
        batch.samples[0].value = Some(Value::Count(v.to_string()));
    }
    b[2].samples[0].quality = Quality::Wrapped;
    b[4].samples[0].expire(Quality::Reset);
    let t = loaded(&c, &b, TimingModel::default());
    assert_eq!(t.delta(1).unwrap().value, 4.);
    assert_eq!(t.delta(2).unwrap().value, 3.);
    assert_eq!(t.rate(2).unwrap().unit, "bytes/s");
    for i in [0, 3, 4, 5] {
        assert!(t.delta(i).is_err())
    }
    c.metrics[0].kind = Kind::Delta;
    b[1].samples[0].value = Some(Value::Count("20".into()));
    for x in &mut b[..2] {
        x.samples[0].interval_us = 500_000
    }
    assert_eq!(
        loaded(&c, &b[..2], TimingModel::default())
            .rate(1)
            .unwrap()
            .value,
        40.
    );
}
#[test]
fn ratios_percentiles_jitter_and_units() {
    let a = gauge("%", &[10., 30., 12., 20.]);
    let b = gauge("%", &[0., 15., 20., 40.]);
    assert_eq!(a.compare(1, &b, 1, 0, Operation::Ratio).unwrap().value, 2.);
    assert_eq!(
        a.compare(1, &b, 1, 0, Operation::UtilizationDifference)
            .unwrap()
            .value,
        15.
    );
    assert_eq!(
        a.rolling(3, 4, Statistic::Percentile(0.5)).unwrap().value,
        12.
    );
    assert_eq!(a.rolling(3, 4, Statistic::Mean).unwrap().value, 18.);
    assert!(a.rolling(3, 4, Statistic::Percentile(f64::NAN)).is_err());
    assert!(a.compare(0, &b, 0, 0, Operation::Ratio).is_err());
    assert!(a.compare(2, &b, 1, 1000, Operation::Ratio).is_err());
    assert!(a
        .compare(1, &gauge("watts", &[4., 3.]), 1, 0, Operation::Ratio)
        .is_err());
    let (c, mut bs) = fixture("%", &[1., 2.]);
    bs[1].stamp.mono_us = bs[0].stamp.mono_us;
    assert!(loaded(&c, &bs, TimingModel::default()).rate(1).is_err());
}

#[test]
fn energy_is_estimated_coverage_aware_and_battery_sign_is_explicit() {
    let (mut c, mut b) = fixture("W", &[10., 20., 30., 10.]);
    let work = Completions {
        interval: span(1, 4),
        workloads: Some(2),
        rendered_frames: Some(120),
    };
    let e = loaded(&c, &b, TimingModel::default())
        .energy(Scope::Component, work)
        .unwrap();
    assert!(e.estimated && e.complete_window);
    assert_eq!(e.observed_joules, 60.);
    assert_eq!(e.average_observed_watts, 20.);
    assert_eq!(e.joules_per_frame, Some(0.5));
    assert_eq!(e.joules_per_workload, Some(30.));
    assert_eq!(e.workloads_per_second_per_watt, Some(2. / 60.));
    b[1].samples[0].expire(Quality::Missing);
    let partial = loaded(&c, &b, TimingModel::default())
        .energy(Scope::Unknown, work)
        .unwrap();
    assert_eq!(partial.covered_us, SECOND);
    assert_eq!(partial.joules_per_workload, None);
    assert_eq!(partial.joules_per_frame, None);
    c.metrics[0].unit = "mWh".into();
    assert!(loaded(&c, &b, TimingModel::default())
        .battery_discharge(3)
        .is_err());
    c.devices[0].kind = DeviceKind::Battery;
    assert_eq!(
        loaded(&c, &b, TimingModel::default())
            .battery_discharge(3)
            .unwrap()
            .value,
        72.
    );
}

#[test]
fn correlates_late_etw_with_sensor_frame_process_and_hardware_state() {
    let mut tracks = Vec::new();
    for (name, unit) in [
        ("sensor", "W"),
        ("frames", "ms"),
        ("process", "%"),
        ("hardware", "MHz"),
        ("etw", "event"),
    ] {
        let (mut c, mut bs) = fixture(unit, &[40.]);
        c.provider = name.into();
        bs[0].provider = c.provider.clone();
        let mut timing = TimingModel::default();
        if name == "etw" {
            c.metrics[0].kind = Kind::Event;
            bs[0].samples[0] = reading(
                "test.0",
                Value::Event(BTreeMap::from([("code".into(), "example".into())])),
            );
            bs[0].stamp.mono_us += 300;
            bs[0].samples[0].age_us = 100;
            timing = TimingModel {
                latency_us: 190,
                uncertainty_us: 20,
            };
        }
        tracks.push(loaded(&c, &bs, timing));
    }
    let refs: Vec<_> = tracks.iter().collect();
    assert_eq!(correlate(&refs, span(1, 1)).unwrap().len(), 5);
    assert_eq!(tracks[4].points()[0].at_us, SECOND + 10);
    assert!(correlate(&refs, span(2, 3)).unwrap().is_empty());
    let (c, mut b) = fixture("ms", &[1.]);
    b[0].stamp.boot = "other".into();
    let other = loaded(&c, &b, TimingModel::default());
    assert!(correlate(&[&other, &tracks[0]], span(1, 2)).is_err());
}
fn high(v: f64) -> Threshold {
    Threshold {
        above: v,
        minimum_duration_us: SECOND,
        minimum_samples: 3,
    }
}
#[test]
fn separates_transitions_spikes_faults_and_sustained_pressure() {
    let (c, mut b) = fixture(
        "%",
        &[90., 0., 90., 0., 85., 92., 90., 0., 0., 0., 0., 0., 0., 2.],
    );
    for (i, q) in [
        Quality::Missing,
        Quality::Denied,
        Quality::Gone,
        Quality::Unsupported,
        Quality::Failed,
        Quality::Stale,
    ]
    .into_iter()
    .enumerate()
    {
        b[7 + i].samples[0].expire(q);
    }
    let t = loaded(&c, &b, TimingModel::default());
    let e = detect(&t, high(80.), &[span(1, 2)]).unwrap();
    assert_eq!(
        e.iter().map(|e| e.condition).collect::<Vec<_>>(),
        [
            Condition::Transition,
            Condition::Spike,
            Condition::Sustained,
            Condition::Missing,
            Condition::ProviderFailure,
            Condition::ProviderFailure,
            Condition::ProviderFailure,
            Condition::ProviderFailure,
            Condition::Missing
        ]
    );
    assert_eq!(e[2].peak, Some(92.));
    assert_eq!(t.points().last().unwrap().gauge().unwrap(), 2.);
}

#[test]
fn every_hypothesis_needs_independent_aligned_evidence() {
    use Suspect::*;
    let impact = gauge("ms", &[20.; 5]);
    let normal = gauge("ms", &[3.; 5]);
    for suspect in [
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
    ] {
        let unit = match suspect {
            Cpu | Gpu | Memory | Vram => "%",
            ThermalThrottle | PowerLimit => "bool",
            _ => "ms",
        };
        let (mut c, mut b) = fixture(unit, &[95.; 5]);
        c.provider = "pressure".into();
        for item in &mut b {
            item.provider = c.provider.clone();
            if unit == "bool" {
                c.metrics[0].kind = Kind::Boolean;
                item.samples[0].value = Some(Value::Boolean(true));
            }
        }
        let pressure = loaded(&c, &b, Default::default());
        let report = |delay: &Track, transitions: &[Interval]| {
            diagnose(
                suspect,
                Binding {
                    track: &pressure,
                    threshold: high(if unit == "bool" { 0.5 } else { 80. }),
                },
                Binding {
                    track: delay,
                    threshold: high(16.),
                },
                transitions,
            )
            .unwrap()
        };
        let results = report(&impact, &[]);
        assert_eq!(results.len(), 1);
        let json = serde_json::to_value(&results[0]).unwrap();
        assert_eq!(json["confidence"], "fixture or unverified input");
        assert_eq!(json["supporting_metrics"][1]["observations"], 5);
        assert!(report(&normal, &[]).is_empty());
        assert!(report(&impact, &[span(1, 5)]).is_empty());
    }
    let zone = gauge("°C", &[100.; 5]);
    assert!(diagnose(
        ThermalThrottle,
        Binding {
            track: &zone,
            threshold: high(80.)
        },
        Binding {
            track: &impact,
            threshold: high(10.)
        },
        &[]
    )
    .is_err());
}

#[test]
fn deterministic_shape_and_matched_recordings() {
    let a = gauge("ms", &[1., 2., 3., 4.]);
    let b = gauge("ms", &[4., 3., 2., 1.]);
    let shape = Fingerprint::build(&[&a], 32).unwrap();
    assert_eq!(
        shape
            .distance(&Fingerprint::build(&[&a], 32).unwrap())
            .unwrap(),
        0.
    );
    assert!(
        shape
            .distance(&Fingerprint::build(&[&b], 32).unwrap())
            .unwrap()
            > 0.
    );
    let mut s = store();
    let w = Window {
        from_us: SECOND,
        through_us: 4 * SECOND,
        ..window()
    };
    let cancel = Cancellation::default();
    let mut series = Vec::new();
    for (n, id) in ["a", "b", "c", "d", "e", "f", "g", "h"].iter().enumerate() {
        let env = Environment {
            workload: "fixture".into(),
            hardware: "one".into(),
            power: if n == 7 { "battery" } else { "AC" }.into(),
            cooling: "portable".into(),
            driver: "v1".into(),
            profile: "balanced".into(),
            build: "one".into(),
            background: "idle".into(),
            protocol: "four".into(),
            intervention: if n % 2 == 0 { "base" } else { "candidate" }.into(),
        };
        s.begin(id, &env).unwrap();
        let (c, mut b) = fixture("ms", &[10. + n as f64; 4]);
        if n == 1 {
            b[1].stamp.mono_us += 10_000;
            b[1].stamp.utc_us += 10_000;
        }
        for batch in b {
            s.record(id, &c, &batch).unwrap();
        }
        s.finish(id).unwrap();
        series.push(Trial {
            recording: id,
            stream: n as i64 + 1,
            metric: "test.0",
            window: &w,
        });
    }
    let mut pairs = Vec::new();
    while let (Some(b), Some(a)) = (series.pop(), series.pop()) {
        pairs.push((a, b))
    }
    assert!(matches!(
        s.compare_recordings(&pairs, &cancel),
        Err(Fault::Incompatible)
    ));
    let report = s.compare_recordings(&pairs[1..], &cancel).unwrap();
    assert_eq!(report.bootstrap_95, [1., 1.]);
    assert_eq!(report.change, 1.);
    assert!(!report.includes_zero);
}
