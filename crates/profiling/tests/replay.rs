use astral_sentinel::v1::*;

#[test]
fn sanitized_process_observation_preserves_clock_and_values() {
    let frames = include_str!("fixtures/windows.jsonl");
    let mut replies = frames.lines().map(|line| {
        let e: Envelope<Response> = serde_json::from_str(line).unwrap();
        e.open().unwrap().unwrap()
    });
    let Some(Reply::Catalog(c)) = replies.next() else {
        panic!()
    };
    assert_eq!(c.metrics[0].original_id, "QueryProcessCycleTime");
    assert_eq!(c.metrics[0].verification, Verification::Recorded);
    let mut observations = vec![];
    let mut batches = Vec::new();
    for seq in 1..=5 {
        let Some(Reply::Batch(b)) = replies.next() else {
            panic!()
        };
        assert_eq!(b.provider, c.provider);
        assert_eq!(b.generation, c.generation);
        assert_eq!(b.sequence, seq);
        assert_eq!(b.samples[0].id, c.metrics[0].id);
        assert_eq!(b.samples[0].quality, Quality::Good);
        let Some(Value::Count(n)) = &b.samples[0].value else {
            panic!()
        };
        observations.push((b.stamp.mono_us, n.parse::<u64>().unwrap()));
        batches.push(b);
    }
    let capture = astral_profiling::Capture {
        catalog: c,
        batches,
        outcome: Ok(()),
    };
    let tape = capture.tape().unwrap();
    let mut hub = astral_sentinel::hub::Hub::new(8, 1024 * 1024).unwrap();
    assert_eq!(tape.replay(&mut hub, &Cancellation::default()), Ok(5));
    assert_eq!(hub.evidence(5).unwrap().1, &capture.batches[4]);
    assert_eq!(observations[4].0 - observations[0].0, 401454);
    assert_eq!(observations[4].1 - observations[0].1, 2771842);
    assert!(observations
        .windows(2)
        .all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1));
    assert_eq!(replies.next(), Some(Reply::Stopped));
    assert_eq!(replies.next(), None);
    let mut wrong: Envelope<Response> =
        serde_json::from_str(frames.lines().next().unwrap()).unwrap();
    wrong.version += 1;
    assert_eq!(wrong.open(), Err(Fault::Incompatible));
}
