//! Hiding the debugger UI for the rest of the launch.
//!
//! The flag lives only in memory: it is never written to the settings store, so the debugger
//! shows again after the app restarts.

use std::sync::atomic::{AtomicBool, Ordering};

static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Hides the debugger UI (floating button, panel, notifications, preview and settings) until the
/// app restarts. Incident detection and automatic sessions keep running.
///
/// The Settings dialog calls this from its "この起動中は非表示" button (`ai_debugger_hide`); apps
/// can call it too, for example before taking store screenshots.
pub fn hide_for_launch() {
    HIDDEN.store(true, Ordering::Relaxed);
}

/// Whether [`hide_for_launch`] has been called during this launch.
pub fn is_hidden_for_launch() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}
