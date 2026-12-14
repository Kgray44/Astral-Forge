//! Initial rate baselines change the legacy descriptor. Keep prior evidence intact.
use astral_sentinel::{hub::Hub, phase1, v1::*};
use serde_json::json;

#[test]
fn first_network_delta_preserves_reset_boundary() {
    let mut h = Hub::new(2, 1 << 20).unwrap();
    for (i, (q, v)) in [("Reset", None), ("Derived", Some(0.25))]
        .into_iter()
        .enumerate()
    {
        let raw=serde_json::to_vec(&json!({"version":1,"utc":1000+i*1000,"mono":1000+i*1000,
            "boot":1,"run":5,"seq":i+1,"interval":i*1000,"gap":i==0,"metrics":{
             "rx":{"name":"Receive","device":"network","source":"GetIfTable2","unit":"MiB/s","quality":q,"value":v}
        }})).unwrap();
        let (mut c, mut b) = phase1::decode(&raw, "fixture", 1).unwrap();
        if i == 1 {
            assert_eq!(h.register(c.clone()), Err(Fault::Conflict));
            (c, b) = phase1::decode(&raw, "fixture", 2).unwrap();
        }
        assert_eq!(b.gap, i == 0, "decoder preserves the original gap");
        h.register(c).unwrap();
        h.ingest(b).unwrap();
    }
    assert_eq!(h.evidence(1).unwrap().1.samples[0].quality, Quality::Reset);
    assert_eq!(h.evidence(2).unwrap().0.metrics[0].class, Class::Derived);
    assert!(h.evidence(2).unwrap().1.gap);
}
