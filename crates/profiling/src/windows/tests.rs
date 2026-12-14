use super::*;
use astral_sentinel::v1::{Provider, Reply, Request};

#[test]
fn read_only_self_thread_and_process_check_creation_before_use() {
    // SAFETY: neither API has preconditions.
    let ids = unsafe {
        [
            (Scope::Thread, GetCurrentThreadId()),
            (Scope::Process, GetCurrentProcessId()),
        ]
    };
    for (kind, id) in ids {
        let task = identify(kind, id).unwrap();
        let token = Cancellation::default();
        let mut wrong = provider(
            Target {
                creation_ticks: task.creation_ticks + 1,
                ..task
            },
            "test".into(),
        )
        .unwrap();
        assert_eq!(
            wrong.handle(Request::Initialize, &token),
            Err(Fault::Disconnected)
        );
        let mut actual = provider(task, "test".into()).unwrap();
        assert_eq!(actual.handle(Request::Initialize, &token), Ok(Reply::Ready));
        assert_eq!(actual.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
    }
}

#[test]
fn exclusive_lease_is_released_after_conflict() {
    let active = reserve().unwrap();
    assert_eq!(reserve().unwrap_err(), Fault::Conflict);
    drop(active);
    drop(reserve().unwrap());
}

#[test]
fn malformed_profile_source_chain_is_never_followed() {
    let mut data = vec![0; 28];
    data[24] = b'A';
    assert_eq!(decode_sources(&data).unwrap()[0].name, "A");
    for offset in [1u32, 20, 26, 28, 32, u32::MAX] {
        data[0..4].copy_from_slice(&offset.to_le_bytes());
        assert_eq!(decode_sources(&data).unwrap_err(), Fault::Invalid);
    }
    data[0] = 0;
    assert!(decode_sources(&data[..15]).is_err());
}
