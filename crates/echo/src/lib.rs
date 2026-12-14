//! Echo consumes the host's Sentinel v1 stream. It never polls hardware.
pub use astral_sentinel::v1;
pub mod derived;
pub mod diagnostic;
pub mod runtime;
pub mod store;
pub mod summary;
pub mod track;
pub mod workload;
