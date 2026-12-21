//! Domain types and framework-independent rules for AppHub.
//!
//! This crate must not depend on Axum, SQLx, or any I/O layer.

pub mod crypto;
pub mod error;
pub mod model;
pub mod scope;
pub mod totp;
pub mod version;

pub use error::CoreError;
pub use version::Version;
