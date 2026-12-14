use astral_sentinel::{reference::Reference, sdk::Session, worker::serve};
fn main() {
    if serve(Session::new(Reference)).is_err() {
        std::process::exit(1)
    }
}
