use futures_executor::block_on;
use masamune_whisker_sound_effect::{
    NativeSoundEffectAdapter, RuntimeSoundEffectAdapter, SoundAsset, SoundEffectError, SoundEffects,
};

fn assets() -> Vec<SoundAsset> {
    vec![
        SoundAsset::new("page_flip", "sounds/page_flip.m4a"),
        SoundAsset::new("stamp", "sounds/stamp.m4a"),
    ]
}

#[test]
fn runtime_adapter_records_plays_in_order() {
    let adapter = RuntimeSoundEffectAdapter::new();
    let sounds = SoundEffects::new(adapter.clone());
    block_on(sounds.preload(&assets())).unwrap();
    sounds.play("stamp").unwrap();
    sounds.clone().play("page_flip").unwrap();
    sounds.play("stamp").unwrap();
    assert_eq!(adapter.history(), vec!["stamp", "page_flip", "stamp"]);
    assert_eq!(adapter.loaded().len(), 2);
    adapter.clear_history();
    assert!(adapter.history().is_empty());
}

#[test]
fn unknown_sounds_fail() {
    let adapter = RuntimeSoundEffectAdapter::new();
    let sounds = SoundEffects::new(adapter.clone());
    assert_eq!(
        sounds.play("taiko"),
        Err(SoundEffectError::UnknownSound("taiko".into()))
    );
    assert!(adapter.history().is_empty());
}

#[test]
fn preloading_again_replaces_the_sound() {
    let adapter = RuntimeSoundEffectAdapter::new();
    let sounds = SoundEffects::new(adapter.clone());
    block_on(sounds.preload(&assets())).unwrap();
    block_on(sounds.preload(&[SoundAsset::new("stamp", "sounds/stamp2.m4a")])).unwrap();
    let loaded = adapter.loaded();
    assert_eq!(loaded.len(), 2);
    assert!(loaded.contains(&SoundAsset::new("stamp", "sounds/stamp2.m4a")));
}

#[test]
fn muted_handles_play_nothing() {
    let adapter = RuntimeSoundEffectAdapter::new();
    let sounds = SoundEffects::new(adapter.clone());
    block_on(sounds.preload(&assets())).unwrap();
    let clone = sounds.clone();
    clone.set_muted(true);
    assert!(sounds.is_muted());
    sounds.play("stamp").unwrap();
    assert!(adapter.history().is_empty());
    sounds.set_muted(false);
    sounds.play("stamp").unwrap();
    assert_eq!(adapter.history(), vec!["stamp"]);
}

#[test]
fn native_adapter_is_unavailable_on_the_host() {
    let sounds = SoundEffects::new(NativeSoundEffectAdapter::new());
    assert_eq!(
        block_on(sounds.preload(&assets())),
        Err(SoundEffectError::NativeUnavailable)
    );
    assert_eq!(
        sounds.play("stamp"),
        Err(SoundEffectError::NativeUnavailable)
    );
}
