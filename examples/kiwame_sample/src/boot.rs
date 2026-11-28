//! Boot screen. Restores what the first screen needs (auth session, remote config, saved data)
//! in `boot_task`, then opens the returned path. Pages never restore it themselves.

use masamune_whisker_appearance::{TextKind, text};
use masamune_whisker_boot::{BootConfig, BootError, BootScreen, boot_task};
use masamune_whisker_ui::Scaffold;
use whisker::prelude::*;

use crate::i18n::l;
use crate::models::counter::LoadCount;
use crate::router::HOME;
use crate::use_app;
use crate::widgets::body_style;

/// Loads the counter through the flavor's backend, then opens [`HOME`].
#[component]
pub fn boot_page() -> Element {
    let app = use_app();
    let task = boot_task(move || async move {
        let functions = app.functions.get();
        match functions.execute(LoadCount).await {
            Ok(response) => app.count.set(response.count),
            // The counter is not essential: start from zero instead of blocking the app.
            Err(_) => log::warn!("load_count failed: code=backend_unavailable"),
        }
        Ok::<_, BootError>(HOME.to_owned())
    });
    let config = BootConfig::new(task, app.overlay);
    render! {
        BootScreen(config: config) {
            Scaffold {
                View(style: body_style()) {
                    Text(value: l().app_name(), style: text(TextKind::HeadlineMedium))
                }
            }
        }
    }
}
