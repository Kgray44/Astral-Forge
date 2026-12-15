//! T0 owns leases, selection, scheduling and worker deadlines.
//! The trusted host supplies the boot identity and binary installation directory.
use super::*;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions},
    runtime::Runtime,
    worker::{self, Worker},
};
use std::{path::Path, time::Duration};

const LEAF: &str = "local-leaf";
pub fn serve(source: Source) {
    let Ok(hardware) = Hardware::new(source, LEAF) else {
        return;
    };
    let _ = worker::serve(hardware);
}
struct Bound {
    worker: Worker,
    boot: String,
}
impl Provider for Bound {
    fn handle(&mut self, mut request: Request, c: &Cancellation) -> Response {
        // The leaf has no persistent identity. Bind its transient anchors and
        // stamps to the host boot without passing any paths or extra IPC commands.
        if let Request::Sample { stamp, .. } = &mut request {
            if stamp.boot != self.boot {
                return Err(Fault::Incompatible);
            }
            stamp.boot = LEAF.into();
        }
        let mut reply = self.worker.handle(request, c)?;
        match &mut reply {
            Reply::Catalog(cat) => {
                for device in &mut cat.devices {
                    match &mut device.anchor {
                        Anchor::Boot { boot, .. } if boot == LEAF => *boot = self.boot.clone(),
                        _ => return Err(Fault::Invalid),
                    }
                }
            }
            Reply::Batch(b) if b.stamp.boot == LEAF => b.stamp.boot = self.boot.clone(),
            Reply::Batch(_) => return Err(Fault::Invalid),
            _ => (),
        }
        Ok(reply)
    }
}
impl Source {
    pub fn budget(self) -> Budget {
        let mut activities = BTreeSet::from([Activity::Background]);
        if self == Source::Libre {
            activities.insert(Activity::LowLevel);
        }
        Budget {
            activities,
            period_us: self.cadence().min_us,
            series: MAX_SERIES as u32,
            duration_us: 300_000_000,
            write_bytes: [0, 0],
            exclusive: self.resources(),
        }
    }
    /// Only an owner-enrolled, exclusive low-level lease can start Libre.
    /// All other FFI runs behind T0's independently killable process boundary.
    pub fn connect(
        self,
        runtime: &mut Runtime,
        boot: &str,
        install: &Path,
        conditions: &Conditions,
        c: &Cancellation,
    ) -> Result<(), Fault> {
        c.check()?;
        if !valid(boot) {
            return Err(Fault::Invalid);
        }
        let exe = match self {
            Source::Platform => "hardware-platform",
            Source::Storage => "hardware-storage",
            Source::Hwinfo => "hardware-hwinfo",
            Source::Libre => {
                return runtime.connect(
                    self.id(),
                    Hardware::create(self, boot)?,
                    self.budget(),
                    conditions,
                    c,
                )
            }
        };
        let path = install.join(format!("{exe}{}", std::env::consts::EXE_SUFFIX));
        let bound = Bound {
            worker: Worker::start(&path, Duration::from_secs(6))?,
            boot: boot.into(),
        };
        runtime.connect(self.id(), bound, self.budget(), conditions, c)
    }
}
