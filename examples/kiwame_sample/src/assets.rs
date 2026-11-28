//! Bundled assets (fonts, images, sounds) under `assets/`.
//!
//! The template bundles none. To add some:
//!
//! 1. Put the files under `assets/` and bundle the directory in `whisker.rs` with
//!    `app.project_plugin::<whisker_asset::WhiskerAsset>(|assets| { assets.dir("assets"); })`
//!    (add `whisker-asset = "0.14"` and its `[patch.crates-io]` line).
//! 2. Declare each path here as a constant (`pub const LOGO: &str = "logo/logo.png";`) and
//!    resolve it with `whisker_asset::resolve`.
//! 3. Register bundled fonts in [`register`] with `masamune_whisker_fonts::register` and name the
//!    family in `theme.rs` (`ThemeConfig.font_family` or `TextStyle::with_family`).

/// Registers bundled fonts. Call once while preparing the app, before `theme::init`.
pub fn register() {}
