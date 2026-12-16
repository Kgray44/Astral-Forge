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

#[test]
fn wal_reader_survives_exclusive_write_and_pinned_log_stops_writer() {
    let path = std::env::temp_dir().join(format!("echo-lock-{}.sqlite", std::process::id()));
    std::fs::File::create_new(&path).unwrap();
    let policy = Policy {
        mib: 4,
        ..Default::default()
    };
    let mut db = open_fixture(&path, policy, |_| Ok(())).unwrap();
    assert_eq!(db.layout().unwrap().journal_mode, "delete");
    let reader = db.reader().unwrap();
    assert_eq!(db.layout().unwrap().journal_mode, "wal");
    db.conn.execute_batch("BEGIN EXCLUSIVE").unwrap();
    // A short retry would still fail if the writer excluded readers.
    assert!(reader.streams(0, 1).unwrap().is_empty());
    db.conn.execute_batch("ROLLBACK").unwrap();

    let pin =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    pin.execute_batch("BEGIN; SELECT count(*) FROM frames;")
        .unwrap();
    let tape = astral_sentinel::sdk::Tape::decode(include_bytes!(
        "../../../sentinel/tests/fixtures/psapi-process-count.json"
    ))
    .unwrap();
    let mut hub = astral_sentinel::hub::Hub::new(32, MAX_FRAME).unwrap();
    let stop = Cancellation::default();
    tape.replay(&mut hub, &stop).unwrap();
    let (c, b) = hub.evidence(1).unwrap();
    let mut next = b.clone();
    let mut refused = false;
    for sequence in 1..=160 {
        next.sequence = sequence;
        match db.append(c, &[next.clone()], Tier::Raw, &stop) {
            Ok(_) => {}
            Err(Fault::Exhausted) => {
                refused = true;
                break;
            }
            other => panic!("unexpected WAL response {other:?}"),
        }
    }
    assert!(refused);
    let wal = db.wal.get().unwrap();
    let len = wal.metadata().unwrap().len();
    assert!(len > 2 * MIB && len < 3 * MIB);
    assert_eq!(db.layout().unwrap().frames, next.sequence - 1);
    pin.execute_batch("ROLLBACK").unwrap();
    drop(pin);
    let expected = next.sequence;
    db.append(c, &[next], Tier::Raw, &stop).unwrap();
    assert_eq!(db.layout().unwrap().frames, expected);
    assert!(db.wal.get().unwrap().metadata().unwrap().len() < MIB);
    drop(reader);
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn dashboard_snapshot_isolates_two_providers_during_exclusive_write() {
    use astral_sentinel::sdk::{reading, Synthetic};

    let path = std::env::temp_dir().join(format!("echo-series-{}.sqlite", std::process::id()));
    std::fs::File::create_new(&path).unwrap();
    let mut db = open_fixture(&path, Policy::default(), |_| Ok(())).unwrap();
    let stop = Cancellation::default();
    let mut catalog = Synthetic::new(5000).unwrap().catalog;
    let mut reader = db.reader().unwrap();
    for (provider, value) in [("one", 11.), ("two", 22.)] {
        catalog.provider = provider.into();
        let b = Batch {
            provider: provider.into(),
            provider_version: catalog.provider_version.clone(),
            generation: catalog.generation,
            sequence: 1,
            stamp: Stamp {
                boot: "boot".into(),
                run: "run".into(),
                mono_us: SECOND,
                utc_us: DAY,
            },
            gap: true,
            samples: catalog
                .metrics
                .iter()
                .map(|m| reading(&m.id, Value::Gauge(value)))
                .collect(),
        };
        db.append(&catalog, &[b], Tier::Raw, &stop).unwrap();
    }
    assert_eq!(db.costs().unwrap().committed, 10_000);
    let key = "test.4999";
    let expected = db.series_utc("one", key, DAY, DAY + 1, &stop).unwrap();
    db.conn
        .execute_batch("BEGIN EXCLUSIVE; DELETE FROM frames; DELETE FROM streams;")
        .unwrap();
    let page = reader.series_utc("one", key, DAY, DAY + 1, &stop).unwrap();
    assert_eq!(encoded(&page).unwrap(), encoded(&expected).unwrap());
    assert!(!page.truncated);
    assert_eq!(page.epochs.len(), 1);
    let epoch = &page.epochs[0];
    assert_eq!(epoch.catalog.provider, "one");
    assert_eq!(epoch.catalog.metrics.len(), 1);
    assert_eq!(epoch.batches.len(), 1);
    assert_eq!(epoch.batches[0].samples, [reading(key, Value::Gauge(11.))]);
    db.conn.execute_batch("COMMIT").unwrap();
    let next = reader.series_utc("one", key, DAY, DAY + 1, &stop).unwrap();
    assert!(next.epochs.is_empty());
    assert_eq!(reader.costs().unwrap().queries.calls, 2);
    stop.cancel();
    assert!(matches!(
        reader.series_utc("one", key, DAY, DAY + 1, &stop),
        Err(Fault::Cancelled)
    ));
    drop(reader);
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn v2_overlap_moves_once_and_failed_conversion_preserves_both_inputs() {
    use astral_sentinel::sdk::{reading, Synthetic};

    let c = Synthetic::new(1).unwrap().catalog;
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(include_str!("../schema.sql")).unwrap();
    conn.execute_batch(include_str!("../rollup.sql")).unwrap();
    conn.execute(
        "INSERT INTO streams(boot,run,provider,generation,recording,catalog,last_seq)
         VALUES('boot','run',?,?,'',?,1)",
        params![
            c.provider,
            c.generation,
            pack(encoded(&c).unwrap(), Codec::Zlib).unwrap()
        ],
    )
    .unwrap();
    let mut old = Summary::default();
    let first = reading("test.0", Value::Gauge(91.));
    old.observe(&first, SECOND, 1, true).unwrap();
    let data = pack(encoded(&old).unwrap(), Codec::Zlib).unwrap();
    for width in [TEN, MINUTE] {
        conn.execute(
            "INSERT INTO summaries VALUES(1,'test.0',?,0,?,?)",
            params![width, DAY + SECOND, data],
        )
        .unwrap();
    }
    let policy = Policy {
        raw_us: SECOND,
        ..Default::default()
    };
    let mut db = Store::init(conn, policy, Box::new(|_| Ok(()))).unwrap();
    let cancel = Cancellation::default();
    let mut b = Batch {
        provider: c.provider.clone(),
        provider_version: c.provider_version.clone(),
        generation: c.generation,
        sequence: 2,
        stamp: Stamp {
            boot: "boot".into(),
            run: "run".into(),
            mono_us: 2 * SECOND,
            utc_us: DAY + 2 * SECOND,
        },
        gap: false,
        samples: vec![reading("test.0", Value::Gauge(3.))],
    };
    db.append(&c, &[b.clone()], Tier::Raw, &cancel).unwrap();
    db.conn
        .execute_batch(
            "CREATE TRIGGER deny_block BEFORE INSERT ON summary_blocks
             BEGIN SELECT RAISE(ABORT,'injected'); END;",
        )
        .unwrap();
    let now = DAY + 4 * SECOND;
    assert!(db.maintain(now, &cancel).is_err());
    assert_eq!(db.layout().unwrap().frames, 1);
    assert_eq!(db.summaries(1, "test.0", TEN, 0, TEN, 8).unwrap()[0].1, old);
    db.conn.execute_batch("DROP TRIGGER deny_block").unwrap();
    assert_eq!(db.maintain(now, &cancel).unwrap().compacted, 1);
    assert_eq!(db.maintain(now, &cancel).unwrap().compacted, 0);
    assert_eq!(db.layout().unwrap().summaries, 2);
    for width in [TEN, MINUTE] {
        let rows = db.summaries(1, "test.0", width, 0, TEN, 8).unwrap();
        assert_eq!(rows.len(), 1);
        let s = &rows[0].1;
        assert_eq!(s.observations, 2);
        assert_eq!(s.mean, Some(47.));
        assert_eq!(s.max.as_ref().unwrap().value, Value::Gauge(91.));
    }
    b.sequence = 3;
    b.stamp.mono_us += SECOND;
    b.stamp.utc_us += SECOND;
    db.append(&c, &[b], Tier::Raw, &cancel).unwrap();
    db.conn
        .execute("UPDATE summary_blocks SET data=x'01'", [])
        .unwrap();
    assert!(db.summaries(1, "test.0", MINUTE, 0, TEN, 8).is_err());
    assert!(db.maintain(now + SECOND, &cancel).is_err());
    assert_eq!(db.layout().unwrap().frames, 1);
}
