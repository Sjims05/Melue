//! The share Melue syncs with: the kit's (kael_kit::share: one interface, `Share`, over the real SMB share and a plain
//! folder, files always written safely, failures sorted into `ShareError`s the UI can act on), with Melue's own parts:
//! setting it up ([`setup`], [`commands`]) and where its password is kept ([`secrets`]). Paths are relative to the
//! music folder on the share. The sync engine, uploads and synced playback only ever use the `Share` interface.

pub use kael_kit::share::*;

pub mod commands;
pub mod secrets;
pub mod setup;
#[cfg(test)]
mod setup_tests;
#[cfg(test)]
mod tests;
