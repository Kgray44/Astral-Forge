//! Fixed leaf for the T0 worker supervisor tests. No subprocesses or hardware access.
use astral_sentinel::{v1::*, worker::serve};

struct Leaf;
impl Provider for Leaf {
    fn handle(&mut self, r: Request, _: &Cancellation) -> Response {
        match r {
            Request::Initialize => Ok(Reply::Ready),
            Request::Discover => std::process::exit(17),
            Request::Health => {
                std::thread::sleep(std::time::Duration::from_secs(3));
                Err(Fault::Failed)
            }
            Request::Shutdown => Ok(Reply::Stopped),
            _ => Err(Fault::Unsupported),
        }
    }
}
fn main() -> Result<(), Fault> {
    serve(Leaf)
}
