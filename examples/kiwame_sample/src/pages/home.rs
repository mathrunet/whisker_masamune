//! Counter screen.

use masamune_whisker_appearance::{TextKind, text};
use masamune_whisker_ui::{AppBar, FilledButton, OutlinedButton, Scaffold};
use whisker::prelude::*;
use whisker_router::use_navigator;

use crate::i18n::l;
use crate::router::DETAIL;
use crate::use_app;
use crate::widgets::{body_style, text_semantics};

#[component]
pub fn home_page() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let count = app.count;
    let label = computed(move || l().count(count.get()));
    let go_detail = Callback::new(move |_: ()| {
        let _ = nav.navigate(DETAIL);
    });
    render! {
        Scaffold(app_bar: move || render! { AppBar(title: l().home_title(), identifier: "home_app_bar") {} }) {
            View(style: body_style()) {
                View(accessibility: text_semantics("home_count", label)) {
                    Text(value: label, style: text(TextKind::HeadlineMedium))
                }
                FilledButton(
                    label: l().increment(),
                    identifier: "home_increment",
                    on_tap: move |_| count.update(|count| *count += 1),
                )
                OutlinedButton(
                    label: l().open_detail(),
                    identifier: "home_go_detail",
                    on_tap: go_detail,
                )
            }
        }
    }
}
