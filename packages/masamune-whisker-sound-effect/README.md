# masamune-whisker-sound-effect

Short, low-latency sound effects (taps, stamps, jingles of about 0.2 to 2 seconds) for Whisker
apps. They follow the device's silent setting, unlike media playback:

- **iOS**: `AVAudioSession` category `.ambient` (silenced by the Ring/Silent switch and the screen
  lock, mixes with other apps' audio) with one prepared `AVAudioPlayer` per sound.
- **Android**: `SoundPool` with `AudioAttributes.USAGE_ASSISTANCE_SONIFICATION` (silenced in
  silent and vibrate mode).
- Other platforms: `SoundEffectError::NativeUnavailable`.

Use `whisker-audio` or `masamune-whisker-audio-playlist` for music and speech; they use the
`.playback` category, which ignores the silent switch. All of them share one iOS audio session
per process and the last category set wins, so preload sound effects in apps that do not play
media in the background.

## Usage

Bundle the files with whisker-asset (`app.project_plugin::<WhiskerAsset>(|c| c.dir("assets"))`
in `whisker.rs`) and pass the resolved paths:

```rust,ignore
use masamune_whisker_sound_effect::{RuntimeSoundEffectAdapter, SoundAsset, SoundEffects};
use whisker_asset::asset;

// Prepare: the native adapter in dev / prod, the runtime adapter in the test flavor.
let sounds = if flavor == Flavor::Test {
    SoundEffects::new(RuntimeSoundEffectAdapter::new())
} else {
    SoundEffects::native()
};

// Boot task: load and prepare every sound once.
sounds
    .preload(&[
        SoundAsset::new("stamp", asset!("sounds/stamp.m4a")),
        SoundAsset::new("fanfare", asset!("sounds/fanfare.m4a")),
    ])
    .await?;

// Event handler: returns at once; playing again restarts the sound.
sounds.play("stamp")?;
```

- `SoundEffects` is a clonable handle (clones share the adapter). Keep it in the app state or
  pass it to controllers.
- `play` fails with `SoundEffectError::UnknownSound` for an id that was not preloaded.
- `set_muted(true)` silences `play` for an in-app sound setting; the device's silent setting
  applies on top of it.
- Paths can be the whisker-asset path (`asset!` / `whisker_asset::resolve`), an absolute path or
  a `file://` URL. On iOS a relative path is looked up under the bundled `whisker_assets`.
- Prefer short AAC (`.m4a`) or WAV files without leading silence. On Android, `SoundPool`
  decodes each sound into memory (keep each under about 1 MB decoded, a few seconds at most).

## Tests

`RuntimeSoundEffectAdapter` plays nothing and records the ids passed to `play`:

```rust
use masamune_whisker_sound_effect::{RuntimeSoundEffectAdapter, SoundAsset, SoundEffects};

let adapter = RuntimeSoundEffectAdapter::new();
let sounds = SoundEffects::new(adapter.clone());
futures_executor::block_on(sounds.preload(&[SoundAsset::new("stamp", "sounds/stamp.m4a")])).unwrap();
sounds.play("stamp").unwrap();
assert_eq!(adapter.history(), vec!["stamp".to_string()]);
```

Implement `SoundEffectAdapter` to plug in another backend.
