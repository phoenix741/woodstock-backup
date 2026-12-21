//! The Updater: keeps the Woodstock software of a Windows Host up to date (see
//! ADR 0001). The Agent contains no update code.

pub mod commands;
pub mod config_import;
pub mod release;
pub mod runner;
pub mod state;
pub mod version;
#[cfg(windows)]
pub mod windows;
