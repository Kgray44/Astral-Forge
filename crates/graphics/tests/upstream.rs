//! External data remains outside Git. These inputs have no boot/task birth metadata.
//! Use explicit test identities solely for the adapter exercise, never persist them.
use astral_graphics::{analysis::Analysis, PresentMon};
use astral_sentinel::v1::*;

#[test]
#[ignore = "requires upstream v2.6.1 Gold case 1 files, see T4 evidence"]
fn recorded_case_one() {
    for suffix in ["", "_v2"] {
        let csv =
            std::fs::read_to_string(format!("../../.private/test_case_1{suffix}.csv")).unwrap();
        let mut count = 0;
        for (pid, expected_chains) in [(1564, 2), (24560, 1), (24944, 1)] {
            let mut p = PresentMon::new(
                Anchor::Task {
                    boot: "fixture".into(),
                    id: pid,
                    creation_ticks: "1".into(),
                },
                csv.lines().next().unwrap(),
                Verification::Recorded,
            )
            .unwrap();
            let cancel = Cancellation::default();
            p.handle(Request::Initialize, &cancel).unwrap();
            let Reply::Catalog(cat) = p.handle(Request::Discover, &cancel).unwrap() else {
                panic!()
            };
            let ids = cat
                .metrics
                .iter()
                .filter(|d| d.state == Capability::Available)
                .map(|d| d.id.clone())
                .collect();
            p.handle(
                Request::Subscribe {
                    mode: Mode::Event,
                    ids,
                },
                &cancel,
            )
            .unwrap();
            let mut stats = Analysis::new(None, 10_000_000).unwrap();
            for (i, row) in csv.lines().skip(1).enumerate() {
                if row.split(',').nth(1).unwrap().parse::<u32>().unwrap() != pid {
                    continue;
                }
                count += 1;
                p.ingest(row, i as u64).unwrap();
                let stamp = Stamp {
                    boot: "fixture".into(),
                    run: "fixture".into(),
                    mono_us: i as u64,
                    utc_us: 1 + i as u64,
                };
                let Reply::Batch(batch) = p.handle(Request::Next { stamp }, &cancel).unwrap()
                else {
                    panic!()
                };
                stats.push(&batch).unwrap();
            }
            let reports = stats.finish().unwrap();
            assert_eq!(reports.len(), expected_chains);
            if pid == 1564 {
                let r = &reports["0x2408E0B7CA0"];
                let latency = if suffix.is_empty() {
                    assert!(
                        (r.presented.as_ref().unwrap().mean_fps - 25000. / 1133.9671).abs() < 1e-8
                    );
                    "derived.cpu_start_to_display"
                } else {
                    "DisplayLatency"
                };
                let (n, ms) = r.means_ms[latency];
                assert_eq!(n, 25);
                assert!((ms - 1500.4683 / 25.).abs() < 0.0001);
            }
            if pid == 24560 && !suffix.is_empty() {
                let json = serde_json::to_value(reports).unwrap();
                assert_eq!(json["0x2019D7777C0"]["counts"]["undisplayed_v2"], 3);
            }
        }
        assert_eq!(count, 50);
    }
}
