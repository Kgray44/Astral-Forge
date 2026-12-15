use astral_qualification::{accuracy, exercise, from_file, summarize, MODES};
use astral_sentinel::v1::*;
use serde_json::{json, Value as Json};
use std::path::Path;

fn run(args: &[String]) -> Result<Json, Fault> {
    match args {
        [cmd] if cmd == "synthetic" => {
            let rows = MODES
                .iter()
                .map(|(mode, _, _)| exercise(mode, &Cancellation::default()))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(json!(rows))
        }
        [cmd, path] if cmd == "replay" => summarize(&from_file(Path::new(path))?),
        [cmd, a, left, b, right, skew, round_a, round_b] if cmd == "compare" => accuracy::compare(
            &from_file(Path::new(a))?,
            left,
            &from_file(Path::new(b))?,
            right,
            skew.parse().map_err(|_| Fault::Invalid)?,
            [
                round_a.parse().map_err(|_| Fault::Invalid)?,
                round_b.parse().map_err(|_| Fault::Invalid)?,
            ],
        ),
        #[cfg(windows)]
        [cmd] if cmd == "stability" => astral_qualification::windows::stability(),
        #[cfg(windows)]
        [cmd] if cmd == "os-check" => astral_qualification::windows::observe(),
        _ => Err(Fault::Unsupported),
    }
}

fn main() -> Result<(), Fault> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    #[cfg(windows)]
    let _qualification = matches!(
        args.first().map(String::as_str),
        Some("os-check" | "stability")
    )
    .then(astral_sentinel::admission::machine::QualificationLease::acquire)
    .transpose()?;
    let report = run(&args)?;
    println!("{report}");
    Ok(())
}
