//! Theme: colors, text styles, corner radii and spacing of the whole app.
//!
//! Screens read `palette()`, `text()` / `bold()`, `shape()` and `spacing()` and never inline
//! colors or sizes. Change the brand colors and tokens here.

use masamune_whisker_appearance::{Palette, ThemeConfig, init_theme};
use whisker::css::Color;

/// Brand colors (`primary`, `on_primary`, `secondary`, `on_secondary`).
const PRIMARY: Color = Color::hex(0x6750A4);
const ON_PRIMARY: Color = Color::hex(0xFFFFFF);
const SECONDARY: Color = Color::hex(0x625B71);
const ON_SECONDARY: Color = Color::hex(0xFFFFFF);

/// Light palette.
pub const LIGHT: Palette =
    Palette::MATERIAL_LIGHT.with_brand(PRIMARY, ON_PRIMARY, SECONDARY, ON_SECONDARY);

/// Dark palette.
pub const DARK: Palette = Palette::MATERIAL_DARK;

/// The theme of the app. Override only what the app needs.
pub fn config() -> ThemeConfig {
    ThemeConfig {
        light: LIGHT,
        dark: DARK,
        storage_key: crate::config::THEME_STORAGE_KEY,
        ..Default::default()
    }
}

/// Applies [`config`]. Call once while preparing the app, after [`crate::assets::register`].
pub fn init() {
    init_theme(config());
}
