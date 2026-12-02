//! Fenestra: a light launcher for FreeRDP's SDL3 client (`freerdp-sdl3.exe`) on Windows.
//!
//! The connections are profiles in a TOML file ([`config`]); their passwords are in the Windows
//! Credential Manager ([`credentials`]). A connection starts FreeRDP with its arguments on stdin
//! ([`args`], [`session`]), and a toolbar sits over the session window ([`ui`]). Fenestra updates
//! itself from its GitHub releases ([`update`]).
//!
//! Everything but [`ui`] and [`platform`] is plain logic, tested without a window.

pub mod args;
pub mod config;
pub mod credentials;
pub mod exit_code;
pub mod freerdp;
pub mod import;
pub mod monitors;
pub mod platform;
pub mod secret;
pub mod session;
pub mod ui;
pub mod update;
pub mod validate;
