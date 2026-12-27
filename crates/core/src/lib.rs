//! DevTally's engine: everything here is read-only and knows nothing about the UI.

pub mod clean;
pub mod config;
pub mod discover;
pub mod network;
pub mod project;
pub mod scan;
pub mod size;
pub mod status;

pub use config::Config;
