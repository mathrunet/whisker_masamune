#![doc = include_str!("../README.md")]

use std::cell::RefCell;
use std::rc::Rc;

use masamune_whisker_bridge::NativeModule;
pub use masamune_whisker_bridge::{NativeError, NativeResult};
use serde_json::json;

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "Haptics")
}

/// A kind of haptic feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Haptic {
    /// A light tap (small UI elements, minor state changes).
    LightImpact,
    /// A medium tap.
    MediumImpact,
    /// A strong tap (large UI elements, important actions).
    HeavyImpact,
    /// A selection change tick (pickers, toggles).
    Selection,
    /// A task succeeded.
    Success,
    /// A task produced a warning.
    Warning,
    /// A task failed.
    Error,
}

impl Haptic {
    /// The name exchanged with the native module.
    pub fn as_str(self) -> &'static str {
        match self {
            Haptic::LightImpact => "lightImpact",
            Haptic::MediumImpact => "mediumImpact",
            Haptic::HeavyImpact => "heavyImpact",
            Haptic::Selection => "selection",
            Haptic::Success => "success",
            Haptic::Warning => "warning",
            Haptic::Error => "error",
        }
    }
}

/// Plays haptic feedback.
///
/// Implemented by [`NativeHapticsAdapter`] (the OS) and [`RuntimeHapticsAdapter`] (in memory, for
/// tests and previews). Use it through a [`Haptics`] handle.
pub trait HapticsAdapter {
    /// Plays `haptic`. Returns once the request is handed to the OS; devices without haptic
    /// hardware play nothing and still succeed.
    fn play(&self, haptic: Haptic) -> NativeResult<()>;
}

/// The OS haptics.
///
/// - iOS: UIKit feedback generators, played on the main thread.
/// - Android: `View.performHapticFeedback` on the current activity's window, played on the UI
///   thread (respects the system touch feedback setting; no permission).
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeHapticsAdapter;

impl HapticsAdapter for NativeHapticsAdapter {
    fn play(&self, haptic: Haptic) -> NativeResult<()> {
        module()
            .call::<_, bool>("play", &json!({ "kind": haptic.as_str() }))
            .map(drop)
    }
}

/// In-memory haptics for tests and previews.
///
/// Clones share the same state. [`RuntimeHapticsAdapter::history`] records every played feedback
/// in order.
#[derive(Debug, Clone, Default)]
pub struct RuntimeHapticsAdapter {
    history: Rc<RefCell<Vec<Haptic>>>,
}

impl RuntimeHapticsAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// The feedback passed to [`HapticsAdapter::play`], oldest first.
    pub fn history(&self) -> Vec<Haptic> {
        self.history.borrow().clone()
    }

    /// Forgets the recorded history.
    pub fn clear(&self) {
        self.history.borrow_mut().clear();
    }
}

impl HapticsAdapter for RuntimeHapticsAdapter {
    fn play(&self, haptic: Haptic) -> NativeResult<()> {
        self.history.borrow_mut().push(haptic);
        Ok(())
    }
}

/// Handle to a [`HapticsAdapter`]. Cheap to clone; clones share the adapter.
#[derive(Clone)]
pub struct Haptics {
    adapter: Rc<dyn HapticsAdapter>,
}

impl Haptics {
    /// A handle to `adapter`.
    pub fn new(adapter: impl HapticsAdapter + 'static) -> Self {
        Self {
            adapter: Rc::new(adapter),
        }
    }

    /// A handle to the OS haptics ([`NativeHapticsAdapter`]).
    pub fn native() -> Self {
        Self::new(NativeHapticsAdapter)
    }

    /// Plays `haptic`.
    pub fn play(&self, haptic: Haptic) -> NativeResult<()> {
        self.adapter.play(haptic)
    }
}

impl Default for Haptics {
    fn default() -> Self {
        Self::native()
    }
}

impl std::fmt::Debug for Haptics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Haptics").finish_non_exhaustive()
    }
}

/// Plays `haptic` with the OS haptics.
pub fn play(haptic: Haptic) -> NativeResult<()> {
    NativeHapticsAdapter.play(haptic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_records_history() {
        let runtime = RuntimeHapticsAdapter::new();
        let haptics = Haptics::new(runtime.clone());
        haptics.play(Haptic::HeavyImpact).unwrap();
        haptics.play(Haptic::Success).unwrap();
        assert_eq!(
            runtime.history(),
            vec![Haptic::HeavyImpact, Haptic::Success]
        );
        runtime.clear();
        assert!(runtime.history().is_empty());
    }

    #[test]
    fn kind_names_are_stable() {
        assert_eq!(Haptic::LightImpact.as_str(), "lightImpact");
        assert_eq!(Haptic::Error.as_str(), "error");
    }
}
