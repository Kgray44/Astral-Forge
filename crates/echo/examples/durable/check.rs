use super::{meter::bytes, workload::*};
use astral_echo::{store::*, v1::*};
use flate2::Crc;
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Instant,
};

#[derive(Default)]
struct Digest {
    catalog: u32,
    checksum: Crc,
    samples: u64,
    frames: u64,
}
fn crc(data: &impl serde::Serialize) -> u32 {
    let mut c = Crc::new();
    c.update(&serde_json::to_vec(data).unwrap());
    c.sum()
}

#[derive(Default)]
pub struct Expected {
    streams: BTreeMap<(String, u64), Digest>,
    pub samples: u64,
    pub frames: u64,
    pub events: u64,
    pub catalog_bytes: u64,
    pub input_bytes: u64,
    pub retained_samples: u64,
    pub retained_bytes: u64,
    pub retained_frames: u64,
    pub compacted: u64,
    pub generation_count: u64,
    pub nulls: u64,
}
impl Expected {
    pub fn observe(&mut self, c: &Catalog, b: &Batch) {
        let expected = self
            .streams
            .entry((c.provider.clone(), c.generation))
            .or_insert_with(|| {
                self.catalog_bytes += serde_json::to_vec(c).unwrap().len() as u64;
                self.generation_count += 1;
                Digest {
                    catalog: crc(c),
                    ..Default::default()
                }
            });
        self.samples += b.samples.len() as u64;
        self.frames += 1;
        let data = serde_json::to_vec(b).unwrap();
        self.input_bytes += data.len() as u64;
        let events = b
            .samples
            .iter()
            .filter(|s| matches!(s.value, Some(Value::Event(_))))
            .count() as u64;
        self.events += events;
        self.nulls += b.samples.iter().filter(|s| s.value.is_none()).count() as u64;
        let retained = if b.stamp.utc_us < END - RAW {
            self.compacted += 1;
            if events == 0 {
                return;
            }
            assert_eq!(events, b.samples.len() as u64);
            let mut event = b.clone();
            event.gap = true;
            serde_json::to_vec(&event).unwrap()
        } else {
            data
        };
        self.retained_bytes += retained.len() as u64;
        self.retained_samples += b.samples.len() as u64;
        self.retained_frames += 1;
        expected.checksum.update(&retained);
        expected.samples += b.samples.len() as u64;
        expected.frames += 1;
    }

    /// Read all pages again from the file after rollback. Check each epoch independently.
    pub fn verify(&self, mut db: Store) -> Json {
        let cancel = Cancellation::default();
        let streams = db.streams(0, 128).unwrap();
        assert_eq!(streams.len(), self.streams.len());
        let mut total = 0;
        let mut frames = 0;
        let mut anchors = BTreeMap::new();
        let mut checked_summary = false;
        let mut summary_crc = Crc::new();
        let mut summary_count = 0;
        let audit = std::env::var_os("ECHO_AUDIT_ROLLUPS").is_some();
        for stream in streams {
            let c = db.catalog(stream.id).unwrap();
            let expected = &self.streams[&(c.provider.clone(), c.generation)];
            assert_eq!(crc(&c), expected.catalog);
            if audit {
                for d in &c.metrics {
                    for width in [TEN, MINUTE] {
                        let rows = db.summaries(stream.id, &d.id, width, 0, END, 128).unwrap();
                        summary_count += rows.len() as u64;
                        let key = (&c.provider, c.generation, &d.id, width, rows);
                        summary_crc.update(&serde_json::to_vec(&key).unwrap());
                    }
                }
            }
            if matches!(c.devices[0].kind, DeviceKind::Process | DeviceKind::Thread) {
                let entry = anchors
                    .entry(c.provider.clone())
                    .or_insert_with(std::collections::BTreeSet::new);
                assert!(entry.insert(c.devices[0].canonical().unwrap()));
            }
            let mut w = Window {
                run: RUN.into(),
                provider: Some(c.provider.clone()),
                from_us: 0,
                through_us: MAX_SAFE_INTEGER,
                after: 0,
                limit: 128,
            };
            let mut read = Digest::default();
            loop {
                let page = db.history(stream.id, &w, &cancel).unwrap();
                if page.batches.is_empty() {
                    break;
                }
                assert!(page.cursor > w.after);
                w.after = page.cursor;
                for b in page.batches {
                    read.frames += 1;
                    read.samples += b.samples.len() as u64;
                    read.checksum.update(&serde_json::to_vec(&b).unwrap());
                }
            }
            assert_eq!(
                (read.samples, read.frames, read.checksum.sum()),
                (expected.samples, expected.frames, expected.checksum.sum())
            );
            total += read.samples;
            frames += read.frames;
            if c.provider == CORE {
                for width in [TEN, MINUTE] {
                    let rows = db
                        .summaries(stream.id, "synthetic.system.0.0", width, 0, END, 128)
                        .unwrap();
                    assert_eq!(
                        rows.iter().map(|(_, s)| s.observations).sum::<u64>(),
                        (SECONDS - RAW / SECOND) * 10
                    );
                    assert!(rows.iter().all(|(_, s)| s.min.is_some() && s.max.is_some()));
                }
                checked_summary = true;
            }
        }
        assert_eq!(
            (total, frames),
            (self.retained_samples, self.retained_frames)
        );
        assert!(checked_summary && anchors.len() == 2 && anchors.values().all(|s| s.len() == 3));
        if audit {
            assert_eq!(db.layout().unwrap().summaries, summary_count);
        }
        json!({"reread_samples":total,"reread_frames":frames,"epoch_checksums":self.streams.len(),"task_epochs":3,"core_summary_counts_checked":true,
            "summary_audit":audit.then(|| json!({"count":summary_count,"crc":summary_crc.sum()}))})
    }
}

pub fn crash(path: &Path) -> ! {
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .unwrap();
    db.execute_batch(
        "PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint=0; PRAGMA cache_size=2;
      INSERT INTO recordings(id) VALUES('commit-marker');
      BEGIN IMMEDIATE;
      DELETE FROM recordings WHERE id='commit-marker';
      UPDATE frames SET payload=zeroblob(262144) WHERE cursor=(SELECT min(cursor) FROM frames);",
    )
    .unwrap();
    assert_eq!(db.changes(), 1);
    // Exit with a committed marker and a subsequent interrupted transaction.
    std::process::exit(23)
}

pub fn recovery(path: &Path, budget: StorageBudget, expected: &Expected) -> Json {
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("crash")
        .arg(std::process::id().to_string())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(23));
    let journal = bytes(path, "-journal");
    let wal = bytes(path, "-wal");
    assert!(journal > 512 || wal > 262144);
    let start = Instant::now();
    let db = budget.open(path, super::lease).unwrap();
    let open_us = start.elapsed().as_micros() as u64;
    assert_eq!(bytes(path, "-journal"), 0);
    assert_eq!(bytes(path, "-wal"), 0);
    let (metadata, finished) = db.recording("commit-marker").unwrap();
    assert!(metadata.is_none() && !finished);
    let verified = expected.verify(db);
    json!({"exit":23,"hot_journal_bytes":journal,"wal_bytes":wal,"marker":true,
        "open_and_quick_check_us":open_us,"verified":verified})
}

pub fn pressure(path: &Path) -> Json {
    let budget = StorageBudget {
        policy: Policy {
            mib: 4,
            codec: Codec::Plain,
            ..Default::default()
        },
        ..Default::default()
    };
    let permit = Arc::new(AtomicBool::new(true));
    let allowed = permit.clone();
    let mut db = budget
        .open(path, move |n| {
            if allowed.load(Ordering::Acquire) {
                super::lease(n)
            } else {
                Err(Fault::Exhausted)
            }
        })
        .unwrap();
    let stop = Cancellation::default();
    let mut core = sources(1000, 1).remove(0);
    let b = core.tick(1);
    let id = db.append(&core.catalog, &b, Tier::Raw, &stop).unwrap();
    permit.store(false, Ordering::Release);
    let next = core.tick(2);
    assert_eq!(
        db.append(&core.catalog, &next, Tier::Raw, &stop),
        Err(Fault::Exhausted)
    );
    assert_eq!(db.maintain(END, &stop).unwrap_err(), Fault::Exhausted);
    permit.store(true, Ordering::Release);
    db.append(&core.catalog, &next, Tier::Raw, &stop).unwrap();
    let mut full = false;
    for generation in 2..=12 {
        let mut c = core.catalog.as_ref().clone();
        c.generation = generation;
        let mut first = b[0].clone();
        first.generation = generation;
        match db.append(&c, &[first], Tier::Raw, &stop) {
            Err(Fault::Exhausted) => {
                full = true;
                break;
            }
            Ok(_) => {}
            other => panic!("unexpected pressure response {other:?}"),
        }
    }
    assert!(full);
    let layout = db.layout().unwrap();
    assert!(layout.database_bytes <= 4 << 20);
    drop(db);
    let mut db = budget.open(path, super::lease).unwrap();
    let w = Window {
        run: RUN.into(),
        provider: None,
        from_us: 0,
        through_us: MAX_SAFE_INTEGER,
        after: 0,
        limit: 32,
    };
    let page = db.history(id, &w, &stop).unwrap();
    assert_eq!(page.batches, [b, next].concat());
    let mut q = astral_echo::runtime::Inbox::new(1, MAX_FRAME).unwrap();
    let frame = page.batches[0].clone();
    q.offer(core.catalog.clone(), frame.clone(), Tier::Raw)
        .unwrap();
    assert_eq!(
        q.offer(core.catalog, frame, Tier::Raw),
        Err(Fault::Exhausted)
    );
    json!({"cap_bytes":4<<20,"database_bytes":layout.database_bytes,"full_rejected":full,"lease_revocation_and_resume":true,
        "preserved_frames":page.batches.len(),"overflow_samples":q.metrics().dropped})
}
