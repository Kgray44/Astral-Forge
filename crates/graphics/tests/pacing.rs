//! Synthetic-only replay through the T4 parser and the actual offline CLI.
use astral_graphics::{sequence::pacing::compare, PresentMon};
use astral_sentinel::v1::*;
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
const CONSOLE: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";

fn put(path: &Path, v: &Json) -> String {
    let bytes = serde_json::to_vec(v).unwrap();
    fs::write(path, &bytes).unwrap();
    format!("{:x}", Sha256::digest(bytes))
}
fn get(path: &Path) -> Json {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn events(run: &str, step: usize, id: u32, start: u64, missing_edge: bool) -> Vec<u8> {
    let mut p=PresentMon::new(Anchor::Task{boot:"fixture".into(),id,creation_ticks:id.to_string()},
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
    for t in (start - 1000..=start + 21000).step_by(step) {
        let display = if missing_edge && t < start + 1000 {
            String::from("NA")
        } else {
            step.to_string()
        };
        let row =
            format!("scene.exe,{id},0xA,DXGI,Composed: Flip,Application,{t},{step},{display}");
        p.ingest(&row, t * 1000).unwrap();
        let stamp = Stamp {
            run: run.into(),
            boot: "fixture".into(),
            mono_us: t * 1000,
            utc_us: t * 1000 + 100,
        };
        let Reply::Batch(b) = p.handle(Request::Next { stamp }, &c).unwrap() else {
            panic!()
        };
        serde_json::to_writer(&mut data, &Envelope::new(b)).unwrap();
        data.push(b'\n');
    }
    data
}

struct Study(PathBuf);
impl Drop for Study {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl Study {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "af-pace-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let f = Self(path);
        let mut pairs = vec![];
        for (i, order) in [[0, 1], [1, 0], [0, 1]].into_iter().enumerate() {
            let session = format!("{:032x}", i + 10);
            let mut arms = vec![];
            for (j, phase) in order.into_iter().enumerate() {
                let k = i * 2 + j;
                let id = 100 + k as u32;
                let run = format!("{id:032x}");
                let dir = f.0.join(&run);
                fs::create_dir(&dir).unwrap();
                let pre = 1000 + k as u64 * 40000;
                let start = pre + 12000;
                let data = events(&run, if phase == 0 { 50 } else { 40 }, id, start, false);
                fs::write(dir.join("events.jsonl"), &data).unwrap();
                let mut m = json!({"run":run,"boot":"fixture","pid":id,"creationTicks":id.to_string(),
                    "readerSha256":"3".repeat(64),"consoleSha256":CONSOLE,"startedUtcUs":pre*1000,
                    "conditions":{"seconds":22,"v2":true,"refreshHz":165,"workload":"orbit","display":0,"uiIntervalMs":1000},
                    "qpcHz":1000,"application":"scene.exe","environment":{"build":"fixture","ac":true},"complete":false});
                put(&dir.join("start.json"), &m);
                m["complete"] = json!(true);
                m["sequenceRuns"] = json!([run]);
                m["sha256"] = json!(format!("{:x}", Sha256::digest(data)));
                m["traceReleased"] = json!(true);
                m["sessionObservation"] = json!({"ownObserved":true,"conflict":false});
                m["consoleExitCode"] = json!(0);
                m["sessionObservation"]["otherPresentMon"] = json!(false);
                let digest = put(&dir.join("complete.json"), &m);
                put(&dir.join("sequence.json"), &json!({(run.clone()):digest}));
                let scene: Vec<_> = (start - 500..=start + 20500).step_by(50).collect();
                let hash = put(
                    &dir.join("arm.json"),
                    &json!({
                        "run":run,"phase":phase,"session":session,"manifestSha256":digest,
                        "packageSha256":format!("{:064x}",phase+1),"setupSha256":"c".repeat(64),
                        "pid":id,"creationTicks":id.to_string(),"chain":"0xA",
                        "windowQpc":[pre,pre+1000,start,start+20000,start+22000],"sceneQpc":scene,
                        "admitted":true,"isolated":true,"foreground":true,"cleanupVerified":true,
                        "presentingOwnerVerified":true
                    }),
                );
                arms.push(json!({"run":run,"sha256":hash}));
            }
            pairs.push(json!({"session":session,"complete":true,"cleanupVerified":true,"busyQpc":[],"arms":arms}));
        }
        put(
            &f.marker(),
            &json!({"version":1,"synthetic":true,"pairs":pairs}),
        );
        f
    }
    fn marker(&self) -> PathBuf {
        self.0.join("pacing.json")
    }
    fn invoke(&self) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_astral-graphics"))
            .arg("pacing")
            .arg(self.marker())
            .output()
            .unwrap()
    }
}

#[test]
fn paired_deltas_ignore_capture_order_and_exclude_guard_rows() {
    let f = Study::new();
    let result = f.invoke();
    assert!(result.status.success(), "{:?}", result.stderr);
    let report: Json = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["synthetic"], true);
    assert_eq!(report["pairs"][1]["order"], "BA");
    for p in report["pairs"].as_array().unwrap() {
        assert_eq!(p["phase0"]["rows"], 400);
        assert_eq!(p["phase1"]["rows"], 500);
        assert_eq!(p["phase1"]["application"]["p99_ms"], 40.);
    }
    let delta = &report["phase1MinusPhase0"];
    assert_eq!(delta["displayP95Ms"]["pairs"], json!([-10., -10., -10.]));
    assert_eq!(delta["meanDisplayFps"]["mean"], 5.);
    assert_eq!(delta["displayP99Ms"]["sampleSd"], 0.);
    let last = f.0.join(format!("{:032x}", 105));
    fs::write(last.join("excluded.json"), b"{}").unwrap();
    let failed = f.invoke();
    assert!(!failed.status.success() && failed.stdout.is_empty());
}

#[test]
fn reject_unmatched_or_untrusted_evidence() {
    let f = Study::new();
    let original = get(&f.marker());
    let dir = f.0.join(format!("{:032x}", 100));
    let path = dir.join("arm.json");
    let arm = get(&path);
    for (key, bad) in [
        ("phase", json!(1)),
        ("isolated", json!(false)),
        ("admitted", json!(false)),
        ("foreground", json!(false)),
        ("cleanupVerified", json!(false)),
        ("presentingOwnerVerified", json!(false)),
        ("creationTicks", json!("999")),
        ("chain", json!("0xB")),
        ("sceneQpc", json!([12999, 33001])),
        ("windowQpc", json!([1000, 2000, 13000, 32999, 35000])),
        ("windowQpc", json!([1000, 2000, 13000, 33000, 41001])),
        ("setupSha256", json!("f".repeat(64))),
    ] {
        let mut receipt = arm.clone();
        receipt[key] = bad;
        let mut index = original.clone();
        index["pairs"][0]["arms"][0]["sha256"] = json!(put(&path, &receipt));
        put(&f.marker(), &index);
        assert!(compare(&f.marker()).is_err(), "{key}");
    }
    put(&path, &arm);
    let mut index = original.clone();
    index["synthetic"] = json!(false);
    put(&f.marker(), &index);
    assert!(compare(&f.marker()).is_err());
    let mut index = original.clone();
    index["pairs"][2]["busyQpc"] = json!([[2000, 3000]]);
    put(&f.marker(), &index);
    assert!(compare(&f.marker()).is_err());
    put(&f.marker(), &original);
    fs::write(dir.join("events.jsonl"), b"corrupt").unwrap();
    assert!(compare(&f.marker()).is_err());
}

#[test]
fn reads_above_tape_limit_but_requires_displayed_edges() {
    let f = Study::new();
    let run = format!("{:032x}", 100);
    let dir = f.0.join(&run);
    for missing in [false, true] {
        // 4,401 batches including guard rows exceed the SDK Tape limit.
        let bytes = events(&run, 5, 100, 13000, missing);
        fs::write(dir.join("events.jsonl"), &bytes).unwrap();
        let path = dir.join("complete.json");
        let mut meta = get(&path);
        meta["sha256"] = json!(format!("{:x}", Sha256::digest(bytes)));
        let hash = put(&path, &meta);
        put(&dir.join("sequence.json"), &json!({(run.clone()):hash}));
        let mut arm = get(&dir.join("arm.json"));
        arm["manifestSha256"] = json!(hash);
        let mut study = get(&f.marker());
        study["pairs"][0]["arms"][0]["sha256"] = json!(put(&dir.join("arm.json"), &arm));
        put(&f.marker(), &study);
        let result = compare(&f.marker());
        if missing {
            assert!(result.is_err());
        } else {
            assert_eq!(result.unwrap()["pairs"][0]["phase0"]["rows"], 4000);
        }
    }
}

// Only raw events cross this boundary. Python must construct every receipt.
#[test]
#[ignore = "called by the hosted Python producer contract"]
fn raw_pacing_events_for_python() {
    let root = PathBuf::from(std::env::var_os("AF_PACING_RAW").unwrap());
    fs::create_dir(&root).unwrap();
    for (i, step) in [50, 40, 40, 50, 50, 40].into_iter().enumerate() {
        let id = 100 + i as u32;
        let run = format!("{id:032x}");
        let start = 13000 + i as u64 * 40000;
        let bytes = events(&run, step, id, start, false);
        fs::write(root.join(run), bytes).unwrap();
    }
}

#[test]
fn pacing_requires_explicit_ac_and_absent_competing_console() {
    let f = Study::new();
    let mut index = get(&f.marker());
    // Change every arm identically and renew the entire digest chain. Otherwise
    // a mismatched environment or stale hash could hide an admission bug.
    for (group, key, value, valid) in [
        ("environment", "ac", Some(false), false),
        ("environment", "ac", None, false),
        ("environment", "ac", Some(true), true),
        ("sessionObservation", "otherPresentMon", Some(true), false),
        ("sessionObservation", "otherPresentMon", None, false),
        ("sessionObservation", "otherPresentMon", Some(false), true),
    ] {
        for pair in index["pairs"].as_array_mut().unwrap() {
            for link in pair["arms"].as_array_mut().unwrap() {
                let run = link["run"].as_str().unwrap().to_owned();
                let dir = f.0.join(&run);
                let mut meta = get(&dir.join("complete.json"));
                if let Some(flag) = value {
                    meta[group][key] = json!(flag);
                } else {
                    meta[group].as_object_mut().unwrap().remove(key);
                }
                if group == "environment" {
                    let path = dir.join("start.json");
                    let mut start = get(&path);
                    start[group] = meta[group].clone();
                    put(&path, &start);
                }
                let hash = put(&dir.join("complete.json"), &meta);
                put(&dir.join("sequence.json"), &json!({(run):hash}));
                let path = dir.join("arm.json");
                let mut arm = get(&path);
                arm["manifestSha256"] = json!(hash);
                link["sha256"] = json!(put(&path, &arm));
            }
        }
        put(&f.marker(), &index);
        assert_eq!(compare(&f.marker()).is_ok(), valid, "{key} {value:?}");
    }
}
