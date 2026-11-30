use std::cell::RefCell;
use std::rc::Rc;

use crate::{
    SoundAsset, SoundEffectAdapter, SoundEffectError, SoundEffectFuture, SoundEffectResult,
};

#[derive(Default)]
struct State {
    loaded: Vec<SoundAsset>,
    history: Vec<String>,
}

/// Adapter for tests and the `test` flavor: plays nothing and records what was played.
///
/// Clones share their state, so keep a clone to inspect what the app played.
///
/// ```
/// use masamune_whisker_sound_effect::{RuntimeSoundEffectAdapter, SoundAsset, SoundEffects};
///
/// let adapter = RuntimeSoundEffectAdapter::new();
/// let sounds = SoundEffects::new(adapter.clone());
/// futures_executor::block_on(sounds.preload(&[SoundAsset::new("stamp", "sounds/stamp.m4a")]))
///     .unwrap();
/// sounds.play("stamp").unwrap();
/// assert_eq!(adapter.history(), vec!["stamp".to_string()]);
/// ```
#[derive(Clone, Default)]
pub struct RuntimeSoundEffectAdapter {
    state: Rc<RefCell<State>>,
}

impl RuntimeSoundEffectAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ids passed to `play`, oldest first.
    pub fn history(&self) -> Vec<String> {
        self.state.borrow().history.clone()
    }

    /// Sounds preloaded so far.
    pub fn loaded(&self) -> Vec<SoundAsset> {
        self.state.borrow().loaded.clone()
    }

    pub fn clear_history(&self) {
        self.state.borrow_mut().history.clear();
    }
}

impl SoundEffectAdapter for RuntimeSoundEffectAdapter {
    fn preload<'a>(&'a self, assets: &'a [SoundAsset]) -> SoundEffectFuture<'a, ()> {
        Box::pin(async move {
            let mut state = self.state.borrow_mut();
            for asset in assets {
                state.loaded.retain(|loaded| loaded.id != asset.id);
                state.loaded.push(asset.clone());
            }
            Ok(())
        })
    }

    fn play(&self, id: &str) -> SoundEffectResult<()> {
        let mut state = self.state.borrow_mut();
        if !state.loaded.iter().any(|asset| asset.id == id) {
            return Err(SoundEffectError::UnknownSound(id.to_string()));
        }
        state.history.push(id.to_string());
        Ok(())
    }
}
