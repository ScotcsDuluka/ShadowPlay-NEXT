pub mod config;
pub mod logging;
pub mod paths;
pub mod runtime;
#[cfg(windows)]
pub mod service;

// Owned by the per-user chain (user_chain); the service never starts workers.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod supervisor;

#[cfg(windows)]
pub mod user_chain;

#[cfg(windows)]
mod capture_owner;

// Loopback control API (127.0.0.1:59012), served by the per-user chain.
#[cfg(windows)]
pub mod api;

#[cfg(windows)]
mod overlay;

#[cfg(windows)]
mod control_pipe;

#[cfg(windows)]
mod build_gate;

#[cfg(windows)]
mod overlay_control;

#[cfg(windows)]
mod hotkey_config;

#[cfg(windows)]
mod install;
