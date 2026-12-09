//! basalt-tui — a terminal dashboard for Basalt inference servers.
//!
//! Single binary, small modules: [`config`] (TOML instances + key resolution),
//! [`api`] (reqwest/rustls client mirroring the Basalt HTTP surface), [`state`]
//! (app state, ring buffers, snapshot extraction), [`format`] (display
//! formatters), [`ui`] (ratatui views/widgets/theme).

pub mod api;
pub mod config;
pub mod format;
pub mod state;
pub mod ui;
