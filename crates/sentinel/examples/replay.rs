//! Read one private Sentinel v1 recording from stdin without opening the live collector.
use astral_sentinel::{hub::Hub, sdk::Tape, v1::*};
use std::io::Read;
fn main() -> Result<(), Fault> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take((MAX_FRAME + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::Failed)?;
    let mut hub = Hub::new(4096, 64 << 20)?;
    let n = Tape::decode(&bytes)?.replay(&mut hub, &Cancellation::default())?;
    let (retained, bytes) = hub.retained();
    println!("Recorded · batches={n} retained={retained} budget_bytes={bytes}");
    for name in hub.providers() {
        let c = hub.discover(&name)?;
        println!(
            "{} {} · {} series",
            c.provider,
            c.provider_version,
            c.metrics.len()
        );
    }
    Ok(())
}
