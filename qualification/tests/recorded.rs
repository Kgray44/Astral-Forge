use astral_qualification::replay;
use astral_sentinel::{phase1, v1::*};

#[test]
fn sanitized_process_counts_preserve_order_provenance_and_time() {
    let raw = include_bytes!("../../crates/sentinel/tests/fixtures/psapi-process-count.json");
    let h = replay(raw).unwrap();
    let page = h.subscribe(0, 8).unwrap();
    assert_eq!((page.lost, page.batches.len()), (0, 5));
    for (i, (value, at)) in [
        (457., 0),
        (460., 1000771),
        (475., 2001868),
        (466., 3005139),
        (465., 4005881),
    ]
    .into_iter()
    .enumerate()
    {
        let b = &page.batches[i];
        let c = h.catalog_for(b).unwrap();
        assert_eq!(c.metrics[0].verification, Verification::Recorded);
        assert_eq!(c.metrics[0].original_id, "ProcessCount");
        assert_eq!(b.stamp.mono_us, at);
        assert_eq!(b.gap, i == 0);
        assert_eq!(b.samples[0].value, Some(Value::Gauge(value)));
    }
    assert!(phase1::decode(raw, "phase1", 1).is_err());
}

#[test]
fn native_milliseconds_are_imported_only_through_the_bridge() {
    let raw=br#"{"version":1,"utc":1800000000000,"mono":3000,"boot":4,"run":5,"seq":2,"interval":999,"gap":true,
      "metrics":{"cpu":{"name":"CPU","device":"cpu","source":"PDH","unit":"%","quality":"Stale","value":null}}}"#;
    assert!(replay(raw).is_err());
    let (c, b) = phase1::decode(raw, "fixture", 1).unwrap();
    assert_eq!(c.metrics[0].source, "PDH");
    assert_eq!(
        (b.stamp.mono_us, b.stamp.utc_us),
        (3_000_000, 1_800_000_000_000_000)
    );
    assert_eq!(b.samples[0].interval_us, 999_000);
    assert_eq!(b.samples[0].quality, Quality::Stale);
    assert!(b.samples[0].value.is_none());
}
