//! CPAL device discovery, routing and duplex sweep transport.

pub mod devices;
mod hardware;
mod sample;

pub use hardware::{CpalBackend, CpalError, CpalStream, Failure as CpalFailure};
