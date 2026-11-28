//! Controllers: state and logic shared by several screens.
//!
//! App-wide state lives in `AppState` (`lib.rs`); put a feature's `RwSignal` state and its
//! operations in a module here. Use `spawn_app` for work that outlives a screen and
//! `spawn_local` for work inside one.
