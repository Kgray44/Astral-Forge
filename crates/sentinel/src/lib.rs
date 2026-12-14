//! Shared, read-only telemetry boundary. See docs/design/sentinel-v1.md.
pub mod admission;
pub mod arbitration;
pub mod hub;
pub mod phase1;
pub mod reference;
pub mod runtime;
pub mod schedule;
pub mod sdk;
pub mod topology;
pub mod v1;
pub mod validate;
pub mod worker;
