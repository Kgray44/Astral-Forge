//! Run only as a leaf of a trusted supervisor with a hard deadline.
use astral_gpu::{Graphics, SOURCES};
use astral_sentinel::{v1::Fault, worker};

fn main() -> Result<(), Fault> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or(Fault::Invalid)?;
    // Only the separately admitted diagnostic harness uses these one-shot boundaries.
    #[cfg(all(debug_assertions, windows, target_arch = "x86_64", target_env = "msvc"))]
    if name == "--qualification-nvml" {
        extern "C" {
            fn qualification_nvml(stage: i32) -> i32;
        }
        let stage = match args.next().as_deref() {
            Some("nvml-load") => 0,
            Some("nvml-init") => 1,
            Some("nvml-count") => 2,
            Some("nvml-handle") => 3,
            _ => return Err(Fault::Invalid),
        };
        if args.next().is_some() {
            return Err(Fault::Invalid);
        }
        // SAFETY: bounded stage number only. The C++ function handles exceptions and owns all handles.
        let rc = unsafe { qualification_nvml(stage) };
        if rc != 0 {
            std::process::exit(rc);
        }
        return Ok(());
    }
    let source = SOURCES
        .into_iter()
        .find(|s| s.name() == name)
        .ok_or(Fault::Unsupported)?;
    let boot = args.next().ok_or(Fault::Invalid)?;
    if source == astral_gpu::Source::NvmlPower {
        let key = args.next().ok_or(Fault::Invalid)?;
        if args.next().is_some() {
            return Err(Fault::Invalid);
        }
        return astral_gpu::power::serve(boot, key);
    }
    if args.next().is_some() {
        return Err(Fault::Invalid);
    }
    worker::serve(Graphics::new(source, boot))
}
