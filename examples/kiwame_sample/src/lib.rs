//! Kiwame app template: a minimal Whisker app on whisker_masamune.
//!
//! `KIWAME_SAMPLE_FLAVOR` is `dev`, `test` or `prod` (unset means prod). `test` is for Kiwame's
//! Maestro runs: in-memory runtime adapters seeded by `fixtures`, so no backend is needed. Every
//! control carries an accessibility identifier, a label and a role.

pub mod assets;
pub mod backend;
pub mod boot;
pub mod config;
pub mod controllers;
pub mod debugger;
pub mod fixtures;
pub mod i18n;
pub mod models;
pub mod pages;
pub mod router;
pub mod theme;
pub mod widgets;

use masamune_whisker_adapter::MasamuneAdapters;
use masamune_whisker_ai_debugger::{AiDebugger, AiDebuggerMasamuneAdapter};
use masamune_whisker_appearance::{AppRoot, palette};
use masamune_whisker_functions::Functions;
use masamune_whisker_localize::{follow_system, init_locale, system_languages};
use masamune_whisker_logger::{ConsoleLoggerAdapter, LoggerConfig};
use masamune_whisker_ui::{ModalLayerHost, Overlay, OverlayHost, provide_modal_layer};
use whisker::css::{Display, FlexDirection};
use whisker::prelude::*;
use whisker_router::{Outlet, Router};

pub use crate::router::{BOOT, DETAIL, HOME};

/// App-wide state, provided by [`Root`].
#[derive(Clone, Copy)]
pub struct AppState {
    pub count: RwSignal<u32>,
    pub overlay: Overlay,
    pub functions: StoredValue<Functions>,
}

/// The [`AppState`] provided by [`Root`]. Call it in a component body, not in a handler.
pub fn use_app() -> AppState {
    use_context::<AppState>().expect("AppState is provided by Root")
}

/// Plugin adapters, installed after the logger. Add each crate's `*MasamuneAdapter` here.
fn adapters() -> MasamuneAdapters {
    MasamuneAdapters::new().adapter(AiDebuggerMasamuneAdapter::new(debugger::controller()))
}

/// Startup work that runs once per launch: logger, fonts, theme, test data, language, adapters.
fn prepare() {
    let debugger = debugger::controller();
    // An unknown flavor is a build mistake: fail loudly instead of falling back to dev.
    let flavor = config::flavor().expect("KIWAME_SAMPLE_FLAVOR must be dev, test or prod");
    LoggerConfig::new(flavor)
        .adapter(ConsoleLoggerAdapter::new())
        .adapter(debugger.logger_adapter())
        .init()
        .expect("logger");
    assets::register();
    theme::init();
    fixtures::apply();
    i18n::register();
    init_locale(&system_languages(), Some(config::LANGUAGE_STORAGE_KEY));
    follow_system();
    // Also installs the AI debugger's panic hook.
    adapters().install();
    log::info!("{}: flavor={flavor:?}", env!("CARGO_PKG_NAME"));
}

#[whisker::main]
fn app() -> Element {
    prepare();
    // Outside the router and `AppRoot`, so the debugger survives rebuilds.
    render! {
        AiDebugger(controller: debugger::controller()) {
            Root {}
        }
    }
}

#[component]
fn root() -> Element {
    let app = AppState {
        count: signal(0),
        overlay: Overlay::new(),
        functions: StoredValue::new(backend::functions()),
    };
    let modal_layer = provide_modal_layer();
    provide_context(app);
    render! {
        View(style: css!(
            flex_grow: 1.0,
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            background_color: palette().background,
        )) {
            AppRoot {
                Router(routes: router::routes()) {
                    Outlet {}
                }
                ModalLayerHost(layer: modal_layer)
                OverlayHost(overlay: app.overlay)
            }
        }
    }
}
