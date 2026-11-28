//! Strings. Write every text shown on screen here and read it with `l()`; never inline text in
//! pages. The first language of `localize!` is the fallback.
//!
//! An app that shares localize YAML files with a Flutter version uses `LocalizeBuilder` in
//! `build.rs` instead (see masamune-whisker-localize).

use masamune_whisker_localize::localize;

/// Every string of the app, one method per text.
pub trait Strings {
    fn app_name(&self) -> &'static str;
    fn home_title(&self) -> &'static str;
    fn count(&self, count: u32) -> String;
    fn increment(&self) -> &'static str;
    fn open_detail(&self) -> &'static str;
    fn detail_title(&self) -> &'static str;
    fn detail_message(&self) -> &'static str;
    fn back(&self) -> &'static str;
}

/// English (`en_US`).
pub struct En;

impl Strings for En {
    fn app_name(&self) -> &'static str {
        "Kiwame Sample"
    }
    fn home_title(&self) -> &'static str {
        "Home"
    }
    fn count(&self, count: u32) -> String {
        format!("Count: {count}")
    }
    fn increment(&self) -> &'static str {
        "Increment"
    }
    fn open_detail(&self) -> &'static str {
        "Detail"
    }
    fn detail_title(&self) -> &'static str {
        "Detail"
    }
    fn detail_message(&self) -> &'static str {
        "This is the detail screen."
    }
    fn back(&self) -> &'static str {
        "Back"
    }
}

/// Japanese (`ja_JP`).
pub struct Ja;

impl Strings for Ja {
    fn app_name(&self) -> &'static str {
        "極サンプル"
    }
    fn home_title(&self) -> &'static str {
        "ホーム"
    }
    fn count(&self, count: u32) -> String {
        format!("カウント: {count}")
    }
    fn increment(&self) -> &'static str {
        "増やす"
    }
    fn open_detail(&self) -> &'static str {
        "詳細"
    }
    fn detail_title(&self) -> &'static str {
        "詳細"
    }
    fn detail_message(&self) -> &'static str {
        "これは詳細画面です。"
    }
    fn back(&self) -> &'static str {
        "戻る"
    }
}

localize! { Strings; "en_US" => En, "ja_JP" => Ja }
