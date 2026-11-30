use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::{
    SoundAsset, SoundEffectAdapter, SoundEffectError, SoundEffectFuture, SoundEffectResult,
};

/// Whether this target has the native module (iOS and Android).
const SUPPORTED: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// Adapter that plays through the platform module (see the crate documentation).
///
/// On other targets every call fails with [`SoundEffectError::NativeUnavailable`].
#[derive(Clone, Default)]
pub struct NativeSoundEffectAdapter {
    /// Ids preloaded through this adapter, so unknown ids fail without a native call.
    loaded: Rc<RefCell<HashSet<String>>>,
}

impl NativeSoundEffectAdapter {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn module() -> masamune_whisker_bridge::NativeModule {
    masamune_whisker_bridge::NativeModule::new(env!("CARGO_PKG_NAME"), "SoundEffect")
}

impl SoundEffectAdapter for NativeSoundEffectAdapter {
    fn preload<'a>(&'a self, assets: &'a [SoundAsset]) -> SoundEffectFuture<'a, ()> {
        Box::pin(async move {
            #[cfg(any(target_os = "ios", target_os = "android"))]
            {
                module()
                    .call_async::<_, serde_json::Value>(
                        "preload",
                        &serde_json::json!({ "sounds": assets }),
                    )
                    .await
                    .map_err(|e| SoundEffectError::Native(e.0))?;
                let mut loaded = self.loaded.borrow_mut();
                loaded.extend(assets.iter().map(|asset| asset.id.clone()));
                Ok(())
            }
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            {
                let _ = (assets, &self.loaded);
                Err(SoundEffectError::NativeUnavailable)
            }
        })
    }

    fn play(&self, id: &str) -> SoundEffectResult<()> {
        if !SUPPORTED {
            return Err(SoundEffectError::NativeUnavailable);
        }
        if !self.loaded.borrow().contains(id) {
            return Err(SoundEffectError::UnknownSound(id.to_string()));
        }
        #[cfg(any(target_os = "ios", target_os = "android"))]
        module()
            .call::<_, serde_json::Value>("play", &serde_json::json!({ "id": id }))
            .map_err(|e| SoundEffectError::Native(e.0))?;
        Ok(())
    }
}
