//! Detail screen.

use masamune_whisker_appearance::{TextKind, text};
use masamune_whisker_ui::{AppBar, Scaffold, TextButton};
use whisker::prelude::*;
use whisker_router::use_navigator;

use crate::i18n::l;
use crate::widgets::{body_style, text_semantics};

#[component]
pub fn detail_page() -> Element {
    let nav = use_navigator();
    let message = computed(|| l().detail_message().to_owned());
    let back = Callback::new(move |_: ()| {
        let _ = nav.back();
    });
    render! {
        Scaffold(app_bar: move || render! { AppBar(title: l().detail_title(), identifier: "detail_app_bar") {} }) {
            View(style: body_style()) {
                View(accessibility: text_semantics("detail_message", message)) {
                    Text(value: message, style: text(TextKind::BodyLarge))
                }
                TextButton(
                    label: l().back(),
                    identifier: "detail_back",
                    on_tap: back,
                )
            }
        }
    }
}
