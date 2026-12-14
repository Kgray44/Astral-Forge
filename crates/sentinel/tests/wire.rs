use astral_sentinel::v1::*;
#[test]
fn incompatible_version_and_exact_counters() {
    let raw = r#"{"version":1,"body":{"Count":"18446744073709551615"}}"#;
    let frame: Envelope<Value> = serde_json::from_str(raw).unwrap();
    assert_eq!(serde_json::to_string(&frame).unwrap(), raw);
    assert_eq!(frame.open(), Ok(Value::Count(u64::MAX.to_string())));
    let future: Envelope<Request> =
        serde_json::from_str(r#"{"version":2,"body":"Initialize"}"#).unwrap();
    assert_eq!(future.open(), Err(Fault::Incompatible));
}
#[test]
fn cancellation_is_shared() {
    let token = Cancellation::default();
    let duplicate = token.clone();
    token.cancel();
    assert_eq!(duplicate.check(), Err(Fault::Cancelled));
}
