//! Background workers for orthic-console.
//!
//! This module contains background task runners that perform periodic operations.

pub mod synthetic;

pub use synthetic::{SyntheticTrafficWorker, WorkerHandle};
