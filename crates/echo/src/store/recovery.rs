//! Exercise SQLite crash recovery independently of a particular machine's volume layout.
//! Only the lease is simulated. The database, hot journal and child exit are real.
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn open_fixture(
    path: &Path,
    policy: Policy,
    admit: impl Fn(u64) -> Result<()> + Send + 'static,
) -> Result<Store> {
    admit(policy.reservation())?;
    Store::init(Connection::open(path).map_err(db)?, policy, Box::new(admit))
}

#[test]
fn durable_migration_hot_journal_recovery_pressure_and_corruption() {
    let policy = Policy {
        mib: 4,
        ..Default::default()
    };
    if let Some(path) = std::env::var_os("ECHO_CHILD_DB") {
        let path = std::path::PathBuf::from(path);
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("astral-echo-test-"));
        let db = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .unwrap();
        db.execute_batch(
            "PRAGMA cache_size=2;BEGIN IMMEDIATE;UPDATE frames SET payload=zeroblob(131072);",
        )
        .unwrap();
        std::process::exit(23);
    }
    let path = std::env::temp_dir().join(format!("astral-echo-test-{}.sqlite", std::process::id()));
    assert!(!path.exists());
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../schema.sql")).unwrap();
    drop(db);
    let lease = Arc::new(AtomicBool::new(true));
    let token = lease.clone();
    let mut s = open_fixture(&path, policy, move |_| {
        if token.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(Fault::Exhausted)
        }
    })
    .unwrap();
    let tape = astral_sentinel::sdk::Tape::decode(include_bytes!(
        "../../../sentinel/tests/fixtures/psapi-process-count.json"
    ))
    .unwrap();
    let mut hub = astral_sentinel::hub::Hub::new(32, MAX_FRAME).unwrap();
    tape.replay(&mut hub, &Cancellation::default()).unwrap();
    let (c, b) = hub.evidence(1).unwrap();
    let bs = [b.clone(), hub.evidence(2).unwrap().1.clone()];
    let w = Window {
        run: "fixture".into(),
        from_us: 0,
        through_us: MAX_SAFE_INTEGER,
        provider: None,
        after: 0,
        limit: 32,
    };
    let stop = Cancellation::default();
    let id = s.append(c, &bs[..1], Tier::Raw, &stop).unwrap();
    lease.store(false, Ordering::Release);
    assert_eq!(
        s.append(c, &bs[1..], Tier::Raw, &stop),
        Err(Fault::Exhausted)
    );
    drop(s);
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store::recovery::durable_migration_hot_journal_recovery_pressure_and_corruption",
        ])
        .env("ECHO_CHILD_DB", &path)
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(23));
    let mut reopened = open_fixture(&path, policy, |_| Ok(())).unwrap();
    assert_eq!(reopened.history(id, &w, &stop).unwrap().batches, bs[..1]);
    drop(reopened);
    let edit = |sql: &str| {
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(sql)
            .unwrap()
    };
    edit("UPDATE frames SET payload=x'01';");
    assert!(open_fixture(&path, policy, |_| Ok(()))
        .unwrap()
        .history(id, &w, &stop)
        .is_err());
    edit("PRAGMA user_version=100;");
    assert!(matches!(
        open_fixture(&path, policy, |_| Ok(())),
        Err(Fault::Incompatible)
    ));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn same_length_json_damage_truncation_and_old_codec() {
    for codec in [Codec::Plain, Codec::Zlib] {
        let raw = encoded(&"1".repeat(400)).unwrap();
        let mut data = pack(raw, codec).unwrap();
        assert!(decode::<String>(&data[..data.len() - 1]).is_err());
        let mut old = data[..data.len() - 4].to_vec();
        old[5] &= 0x7f;
        assert_eq!(decode::<String>(&old).unwrap(), "1".repeat(400));
        data[10] ^= 2;
        assert!(decode::<String>(&data).is_err());
    }
}
