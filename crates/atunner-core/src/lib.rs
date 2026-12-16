pub mod ai;
pub mod battery_threshold;
pub mod config;
pub mod error;
pub mod hardware;
pub mod health;
pub mod memory;
pub mod ports;
pub mod power;
pub mod screentime;
pub mod security;
pub mod service;
pub mod telemetry;
pub mod tweaks;
pub mod updater;
pub mod vendor;

pub const APP_NAME: &str = "ATunnerCode";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
