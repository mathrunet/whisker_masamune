# masamune-whisker-haptics

Haptic feedback for Whisker apps (the counterpart of Flutter's `HapticFeedback`): impacts,
selection ticks and success / warning / error notifications.

- **iOS**: `UIImpactFeedbackGenerator`, `UISelectionFeedbackGenerator` and
  `UINotificationFeedbackGenerator`. Devices without a Taptic Engine play nothing.
- **Android**: `View.performHapticFeedback` on the current activity's window (`CONFIRM` / `REJECT`
  on Android 11 and later, older constants before), so the system touch feedback setting is
  respected and no `VIBRATE` permission is needed.

No setup is needed.

## Usage

```rust,ignore
use masamune_whisker_haptics::{Haptic, Haptics};

// The OS.
let haptics = Haptics::native();
haptics.play(Haptic::Success)?;
haptics.play(Haptic::LightImpact)?;
```

Pass a `Haptics` handle built from `RuntimeHapticsAdapter` to code that should run in tests or in
the `test` flavor without the OS. It records every played feedback:

```rust,ignore
use masamune_whisker_haptics::{Haptic, Haptics, RuntimeHapticsAdapter};

let runtime = RuntimeHapticsAdapter::new();
let haptics = Haptics::new(runtime.clone());
haptics.play(Haptic::HeavyImpact)?;
assert_eq!(runtime.history(), vec![Haptic::HeavyImpact]);
```
