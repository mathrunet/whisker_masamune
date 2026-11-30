//! Short, low-latency sound effects (button sounds, stamps, jingles) that follow the device's
//! silent setting.
//!
//! [`SoundEffects`] is a clonable handle over a [`SoundEffectAdapter`]. Preload the bundled
//! sounds once (for example in the boot task), then [`SoundEffects::play`] them by id from event
//! handlers; `play` returns immediately and playing a sound again restarts it.
//!
//! [`SoundEffects::native`] plays through the platform:
//!
//! - iOS: `AVAudioSession` category `.ambient` (silenced by the Ring/Silent switch and the
//!   screen lock, mixes with other apps' audio) and one prepared `AVAudioPlayer` per sound.
//! - Android: `SoundPool` with `AudioAttributes.USAGE_ASSISTANCE_SONIFICATION` (silenced in
//!   silent / vibrate mode).
//!
//! Other platforms return [`SoundEffectError::NativeUnavailable`]. Tests and the `test` flavor use
//! [`RuntimeSoundEffectAdapter`], which plays nothing and records what was played.
//!
//! The native adapter sets the iOS audio session category when sounds are preloaded. Apps that
//! also play media in the `.playback` category (for example with masamune-whisker-audio-session)
//! share one session per process; the last category set wins.

mod native;
mod runtime;

use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

pub use native::NativeSoundEffectAdapter;
pub use runtime::RuntimeSoundEffectAdapter;
use serde::{Deserialize, Serialize};

/// A bundled sound.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SoundAsset {
    /// Name passed to [`SoundEffects::play`].
    pub id: String,
    /// File of the sound: the path returned by `whisker_asset::asset!` / `resolve` (an absolute
    /// path on iOS, `file:///android_asset/...` on Android), an absolute path or a `file://` URL.
    /// A relative path is looked up under the app's bundled `whisker_assets`.
    pub path: String,
}

impl SoundAsset {
    pub fn new(id: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            path: path.into(),
        }
    }
}

/// A failed sound effect operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundEffectError {
    /// The platform has no native sound effect module (desktop, Web, unit tests).
    NativeUnavailable,
    /// `play` was called with an id that was not preloaded.
    UnknownSound(String),
    /// The platform reported an error (file missing, unsupported format, audio session error).
    Native(String),
}

impl std::fmt::Display for SoundEffectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NativeUnavailable => {
                f.write_str("sound effects are not available on this platform")
            }
            Self::UnknownSound(id) => write!(f, "sound is not preloaded: {id}"),
            Self::Native(message) => write!(f, "sound effect error: {message}"),
        }
    }
}

impl std::error::Error for SoundEffectError {}

pub type SoundEffectResult<T> = Result<T, SoundEffectError>;

/// Future returned by [`SoundEffectAdapter::preload`].
pub type SoundEffectFuture<'a, T> = Pin<Box<dyn Future<Output = SoundEffectResult<T>> + 'a>>;

/// Backend of [`SoundEffects`].
pub trait SoundEffectAdapter {
    /// Loads and prepares `assets` so they start without delay. Sounds with an id that is already
    /// loaded are replaced.
    fn preload<'a>(&'a self, assets: &'a [SoundAsset]) -> SoundEffectFuture<'a, ()>;

    /// Starts the sound `id` from the beginning without waiting for it to finish. If it is still
    /// playing, it restarts.
    fn play(&self, id: &str) -> SoundEffectResult<()>;
}

struct Inner {
    adapter: Box<dyn SoundEffectAdapter>,
    muted: Cell<bool>,
}

/// Clonable handle that plays preloaded sound effects. Clones share the adapter and the muted
/// state.
#[derive(Clone)]
pub struct SoundEffects(Rc<Inner>);

impl std::fmt::Debug for SoundEffects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundEffects")
            .field("muted", &self.0.muted.get())
            .finish_non_exhaustive()
    }
}

impl SoundEffects {
    pub fn new(adapter: impl SoundEffectAdapter + 'static) -> Self {
        Self(Rc::new(Inner {
            adapter: Box::new(adapter),
            muted: Cell::new(false),
        }))
    }

    /// Sound effects played by the platform ([`NativeSoundEffectAdapter`]).
    pub fn native() -> Self {
        Self::new(NativeSoundEffectAdapter::new())
    }

    /// Loads and prepares `assets`. Await it before the first [`play`](Self::play) of them.
    pub async fn preload(&self, assets: &[SoundAsset]) -> SoundEffectResult<()> {
        self.0.adapter.preload(assets).await
    }

    /// Plays the preloaded sound `id` from the beginning and returns at once. Does nothing while
    /// muted. Fails with [`SoundEffectError::UnknownSound`] if `id` was not preloaded.
    pub fn play(&self, id: &str) -> SoundEffectResult<()> {
        if self.0.muted.get() {
            return Ok(());
        }
        self.0.adapter.play(id)
    }

    /// Silences [`play`](Self::play) in the app (for an in-app sound setting). The device's
    /// silent setting applies independently.
    pub fn set_muted(&self, muted: bool) {
        self.0.muted.set(muted);
    }

    pub fn is_muted(&self) -> bool {
        self.0.muted.get()
    }
}
