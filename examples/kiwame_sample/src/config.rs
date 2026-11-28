//! Build-time settings: the flavor and the app's constants.
//!
//! App-specific values of the template live here (Rust side), in `build.rs` and in `whisker.rs`
//! (see README.md). `option_env!` needs a literal, so the flavor variable name is repeated in
//! those three files.

use masamune_whisker_logger::{Flavor, InvalidFlavor};

/// `KIWAME_SAMPLE_FLAVOR` at compile time: `dev`, `test` or `prod` (unset means prod).
pub const FLAVOR: Option<&str> = option_env!("KIWAME_SAMPLE_FLAVOR");

/// Semantic version of the app (`version` in `Cargo.toml`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// `whisker-local-store` key of the saved theme mode.
pub const THEME_STORAGE_KEY: &str = "kiwame_sample.theme_mode";

/// `whisker-local-store` key of the saved language.
pub const LANGUAGE_STORAGE_KEY: &str = "kiwame_sample.language";

/// The flavor of this build. An unknown value is an error (never falls back to dev).
pub fn flavor() -> Result<Flavor, InvalidFlavor> {
    Flavor::from_env(FLAVOR)
}

/// Whether backends are in-memory runtime adapters (`test`), so E2E runs need no Firebase
/// project, network or accounts and always start from the same state.
pub fn uses_runtime_adapters() -> bool {
    FLAVOR == Some("test")
}

/// REST endpoint of the backend for dev and prod builds (`KIWAME_SAMPLE_API_ENDPOINT` at build
/// time, a local server otherwise).
pub const API_ENDPOINT: &str = match option_env!("KIWAME_SAMPLE_API_ENDPOINT") {
    Some(endpoint) => endpoint,
    None => "http://127.0.0.1:8787",
};
