//! Synthetic events through the actual adapter, T0 codec and desktop reader.
use astral_graphics::{sequence::open_sequence, PresentMon};
use astral_sentinel::{hub::Hub, sdk::Tape, v1::*};
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const A: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const B: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const CONSOLE: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";

fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn write(path: &Path, data: Json) -> String {
    let buf = serde_json::to_vec_pretty(&data).unwrap();
    fs::write(path, &buf).unwrap();
    sha(&buf)
}
fn events(run: &str) -> Vec<u8> {
    let mut p=PresentMon::new(Anchor::Task{boot:"fixture".into(),id:42,creation_ticks:"123".into()},
        "Application,ProcessID,SwapChainAddress,PresentRuntime,PresentMode,FrameType,CPUStartQPC,FrameTime,DisplayedTime",
        Verification::Synthetic).unwrap();
    let c = Cancellation::default();
    p.handle(Request::Initialize, &c).unwrap();
    let Reply::Catalog(cat) = p.handle(Request::Discover, &c).unwrap() else {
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
        &c,
    )
    .unwrap();
    let mut data = serde_json::to_vec(&Envelope::new(cat)).unwrap();
    data.push(b'\n');
    for qpc in [1000, 1600, 2200] {
        p.ingest(
            &format!("scene.exe,42,0xA,D3D9,Composed: Flip,Application,{qpc},600,600"),
            qpc,
        )
        .unwrap();
        let stamp = Stamp {
            run: run.into(),
            boot: "fixture".into(),
            mono_us: qpc,
            utc_us: qpc + 100,
        };
        let Reply::Batch(b) = p.handle(Request::Next { stamp }, &c).unwrap() else {
            panic!()
        };
        serde_json::to_writer(&mut data, &Envelope::new(b)).unwrap();
        data.push(b'\n');
    }
    data
}

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl Fixture {
    fn new(runs: &[&str]) -> Self {
        let path = std::env::temp_dir().join(format!(
            "af-sequence-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        Self::at(path, runs)
    }
    fn at(path: PathBuf, runs: &[&str]) -> Self {
        fs::create_dir(&path).unwrap();
        let tmp = Self(path);
        let mut hashes = json!({});
        for &id in runs {
            let dir = tmp.0.join(id);
            fs::create_dir(&dir).unwrap();
            let raw = events(id);
            fs::write(dir.join("events.jsonl"), &raw).unwrap();
            let mut m = json!({"run":id,"boot":"fixture","pid":42,"creationTicks":"123","readerSha256":"3".repeat(64),
                "consoleSha256":CONSOLE,"conditions":{"seconds":2,"v2":true,"refreshHz":null},
                "qpcHz":1000,"startedUtcUs":100,"application":"scene.exe","environment":{},"complete":false});
            write(&dir.join("start.json"), m.clone());
            m["complete"] = json!(true);
            m["sequenceRuns"] = json!(runs);
            m["sha256"] = json!(sha(&raw));
            m["traceReleased"] = json!(true);
            m["sessionObservation"] = json!({"ownObserved":true,"conflict":false});
            m["consoleExitCode"] = json!(0);
            if runs.len() == 2 {
                m["surfaceSha256"] = json!(write(
                    &dir.join("surface.json"),
                    json!({"pid":42,"controllerStopped":true,
                    "otherStatus":0,"d3d9PresentOk":3,"qpcIntervals":[["999","1001"],["1599","1601"],["2199","2201"]]})
                ));
                m["production"] = json!({"d3d9PresentOk":3,"rows":3,"clock":"CPUStartQPC","rowsInProductionWindow":3,
                    "positiveDisplayIntervals":3,"modes":["Composed: Flip"],"overlapUs":1200000,"governorChecks":4});
            }
            hashes[id] = json!(write(&dir.join("complete.json"), m));
        }
        write(&tmp.marker(), hashes);
        tmp
    }
    fn marker(&self) -> PathBuf {
        self.0.join(A).join("sequence.json")
    }
    fn alter(&self, id: &str, change: impl FnOnce(&mut Json)) {
        let p = self.0.join(id).join("complete.json");
        let mut m: Json = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
        change(&mut m);
        let mut receipt: Json = serde_json::from_slice(&fs::read(self.marker()).unwrap()).unwrap();
        receipt[id] = json!(write(&p, m));
        write(&self.marker(), receipt);
    }
}

#[test]
#[ignore = "explicit temporary test fixture for desktop integration"]
fn write_synthetic_pair() {
    let path = PathBuf::from(std::env::var_os("AF_T4_SYNTHETIC_DIR").unwrap());
    assert!(path.is_absolute() && path.parent() == Some(std::env::temp_dir().as_path()));
    let pair = Fixture::at(path, &[A, B]);
    for item in open_sequence(&pair.marker()).unwrap() {
        fs::write(pair.0.join(item.run).join("explorer.json"), item.bytes).unwrap();
    }
    open_sequence(&pair.marker()).unwrap();
    // The caller owns this newly created test directory and its cleanup.
    std::mem::forget(pair);
}

#[test]
fn ordered_tapes_reopen_in_dedicated_hubs() {
    for runs in [&[A][..], &[A, B][..]] {
        let f = Fixture::new(runs);
        let output = open_sequence(&f.marker()).unwrap();
        assert_eq!(output.len(), runs.len());
        for (item, id) in output.iter().zip(runs) {
            assert_eq!(item.run, *id);
            assert_eq!(item.sha256, sha(&item.bytes));
            assert_eq!(
                Tape::decode(&item.bytes)
                    .unwrap()
                    .replay(
                        &mut Hub::new(32, 8 << 20).unwrap(),
                        &Cancellation::default()
                    )
                    .unwrap(),
                3
            );
            fs::write(f.0.join(id).join("explorer.json"), &item.bytes).unwrap();
        }
        assert_eq!(open_sequence(&f.marker()).unwrap().len(), runs.len());
    }
}
#[test]
fn late_or_corrupt_sibling_excludes_everything() {
    let f = Fixture::new(&[A, B]);
    let dir = f.0.join(B);
    let invoke = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_astral-graphics"))
            .arg("sequence-tape")
            .arg(f.marker())
            .arg(A)
            .output()
            .unwrap()
    };
    let good = invoke();
    assert!(good.status.success());
    assert_eq!(good.stdout, open_sequence(&f.marker()).unwrap()[0].bytes);
    for name in [
        "excluded.json",
        "incomplete.json",
        "explorer.json",
        "events.jsonl",
        "surface.json",
        "complete.json",
        "start.json",
    ] {
        let file = dir.join(name);
        let original = fs::read(&file).ok();
        fs::write(&file, b"{}").unwrap();
        assert!(open_sequence(&f.marker()).is_err(), "{name}");
        if name == "events.jsonl" {
            let rejected = invoke();
            assert!(!rejected.status.success() && rejected.stdout.is_empty());
        }
        fs::remove_file(&file).unwrap();
        if let Some(data) = original {
            assert!(open_sequence(&f.marker()).is_err(), "{name} missing");
            fs::write(file, data).unwrap();
        }
    }
    open_sequence(&f.marker()).unwrap();
    fs::remove_file(f.marker()).unwrap();
    assert!(open_sequence(&f.marker()).is_err());
    assert!(open_sequence(&dir.join("complete.json")).is_err());
}
#[test]
fn matching_digests_cannot_override_failed_checks() {
    for (key, bad) in [
        ("sequenceRuns", json!([B, A])),
        ("complete", json!(false)),
        ("traceReleased", json!(false)),
        ("consoleExitCode", json!(1)),
        (
            "sessionObservation",
            json!({"ownObserved":true,"conflict":true}),
        ),
        ("consoleSha256", json!("0".repeat(64))),
        ("creationTicks", json!("999")),
        ("production", Json::Null),
    ] {
        let f = Fixture::new(&[A, B]);
        f.alter(B, |m| m[key] = bad);
        assert!(open_sequence(&f.marker()).is_err(), "{key}");
    }
    let f = Fixture::new(&[A, B]);
    f.alter(B, |m| m["production"]["rows"] = json!(4));
    assert!(open_sequence(&f.marker()).is_err());
    f.alter(A, |m| m["sequenceRuns"] = json!([A, "../outside"]));
    assert!(open_sequence(&f.marker()).is_err());
}
#[test]
fn bound_inputs_and_reject_unrelated_or_legacy_receipts() {
    let f = Fixture::new(&[A]);
    f.alter(A, |m| {
        m.as_object_mut().unwrap().remove("sequenceRuns");
    });
    assert!(open_sequence(&f.marker()).is_err());
    fs::write(f.marker(), vec![b' '; 1025]).unwrap();
    assert!(matches!(open_sequence(&f.marker()), Err(Fault::Exhausted)));
    assert!(open_sequence(Path::new("sequence.json")).is_err());
}

#[cfg(unix)]
#[test]
fn never_follow_symlinked_data() {
    let f = Fixture::new(&[A, B]);
    let file = f.0.join(B).join("events.jsonl");
    let other = f.0.join("other");
    fs::rename(&file, &other).unwrap();
    std::os::unix::fs::symlink(other, file).unwrap();
    assert!(open_sequence(&f.marker()).is_err());
}
