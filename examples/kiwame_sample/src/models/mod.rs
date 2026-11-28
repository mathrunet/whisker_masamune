//! Data models: serde structs and the requests that read and write them.
//!
//! Pages and controllers go through these types and the stores of `backend.rs`; they never call
//! Firebase or HTTP clients directly.

pub mod counter;
