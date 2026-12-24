//! Search, references and client boundaries shared by BRN and its live evaluations.
#[cfg(target_os = "macos")]
pub mod codex;
pub mod mail;
pub mod references;
#[cfg(target_os = "macos")]
pub mod sandbox;
pub mod scope;
pub mod search;
pub mod storage;
pub mod text;
