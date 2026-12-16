//! Check the embedded closed tapes with the production SDK. No hardware.
use astral_sentinel::sdk::Tape;
use serde_json::Value;
use std::io::{self, Read};

fn main() -> Result<(), &'static str> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut raw = Vec::new();
    io::stdin()
        .take(LIMIT + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "input failed")?;
    if raw.len() as u64 > LIMIT {
        return Err("oversized study");
    }
    let doc: Value = serde_json::from_slice(&raw).map_err(|_| "invalid JSON")?;
    let pairs = doc["pairs"].as_array().ok_or("missing pairs")?;
    if !(3..=32).contains(&pairs.len()) {
        return Err("pair count");
    }
    for pair in pairs {
        let arms = pair.as_array().ok_or("missing arms")?;
        if arms.len() != 2 {
            return Err("arm count");
        }
        for arm in arms {
            let bytes = serde_json::to_vec(&arm["tape"]).map_err(|_| "invalid tape")?;
            Tape::decode(&bytes).map_err(|_| "SDK rejected discharge tape")?;
        }
    }
    println!("SDK decoded {} closed discharge tapes", pairs.len() * 2);
    Ok(())
}
