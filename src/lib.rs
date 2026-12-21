//! COM — Command Manager core library.
//!
//! The crate exposes the building blocks used by the `com` binary:
//! library loading, template rendering, distribution detection, validation,
//! persistent category context, shell integration snippets and the TUI.

pub mod distro;
pub mod install;
pub mod library;
pub mod shell_init;
pub mod state;
pub mod template;
pub mod tui;
pub mod validate;
