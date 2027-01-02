# Changelog

## 0.14.28

- **NEW** `masamune-whisker-ai-debugger`: the button and the panel are placed like the AI debugger built into SamuraiAI. The button starts at the top right (it was at the top left) and stays while the panel is open; the panel opens below it (above it in the lower half of the screen), and tapping the button again closes it. Drag the button to move both; the title row no longer drags. Both have a shadow.
- **NEW** `masamune-whisker-ai-debugger`: the on-screen keyboard no longer covers the panel (adds `whisker-keyboard`).
- **BREAKING** `masamune-whisker-ai-debugger`: while the panel is open the button has the identifier `ai_debugger_toggle` and the label `AI Debuggerを折りたたむ` instead of `ai_debugger_open` / `AI Debuggerを開く`. UI tests that swipe the button away from the top left corner no longer need to.

## 0.14.27

- **NEW** `masamune-whisker-file-picker`: pick files of any type with the system document picker (iOS `UIDocumentPickerViewController`, Android Storage Access Framework). Copies go to the app's cache, files above `max_bytes` are skipped and reported, and no permission is needed.
- **NEW** `masamune-whisker-ai-debugger`: the button, the panel and its login, purchase, camera and settings views now look like the AI debugger built into SamuraiAI. The panel shows the project the session is created in (a disabled selector) and picks the AI directly. Accessibility identifiers and existing labels are unchanged.
- **NEW** `masamune-whisker-ai-debugger`: attach files of any type (100 MB each, 10 attachments per request including screenshots). `AiDebugController` gains `send_with_files`, `upload_file` and `project_name`; `AiDebugTransport` gains `upload` with a default that reports it as unsupported.
- **FIX** `masamune-whisker-ai-debugger`: opening the panel near a screen edge no longer moves the floating button.

## 0.14.26

- **NEW** `masamune-whisker-webview`: `navigation_origins` (component prop and adapter default) lists extra origins the view may navigate to without trusting them, such as a sign-in page the app redirects through. Their pages get neither the native bridge nor camera / microphone access. It has no effect while `allowed_origins` is empty.

## 0.14.25

- **FIX** `masamune-whisker-location`: defer stopping a pending Android foreground service until it has been promoted to the foreground, and consolidate overlapping starts.
- **FIX** `masamune-whisker-google-sign-in` / `masamune-whisker-apple-sign-in`: preserve recognized Firebase web authentication error codes and handle browser resolution failures and network exceptions.

## 0.14.24

- **FIX** `masamune-whisker-apple-sign-in` / `masamune-whisker-google-sign-in`: Android no longer crashes when the device has no enabled browser. Firebase Auth's web flow (`GenericIdpActivity`) threw `ActivityNotFoundException` and killed the process when no app could open the provider page. `sign_in`, `link` and `reauthenticate` now check for a browser first and reject with `no-browser` (`is_no_browser`) without starting the flow; a pending sign-in result is still used as before. Each module declares a `<queries>` entry for `https` VIEW intents so the check works on Android 11+.

## 0.14.23

- **FIX** `masamune-whisker-ui`: correct bottom sheet behavior.

## 0.14.22

- **NEW** `masamune-whisker-manga-reader`: pinch zoom and pan of the page. Two fingers enlarge the page up to `max_zoom` (3x by default; 1 or less turns it off) around their midpoint. On an enlarged page one finger pans instead of swiping and the page always covers the reader; a pinch or pan never counts as a tap, a pinch released below 1.05x returns to the fitted page, and every page change starts fitted. The math is exposed as `Zoom` (`pinch` / `pan` / `settled`) and `span`.

## 0.14.21

- **FIX** `masamune-whisker-manga-reader`: balloons now appear together with their page image. They used to be drawn as soon as the page changed, before the image finished loading, so the dialogue showed over an empty page first. The balloons of the shown page wait for its image `load` event and fade in over 200 ms, matching the image cross-fade. If the image fails to load, the balloons stay hidden.

## 0.14.20

- **FIX** Android: Google Play Console no longer reports `androidx.fragment:fragment:1.1.0` as an outdated SDK. Play Services (`play-services-basement` / `play-services-base`) still declares fragment 1.1.0, so every module that pulls Play Services or the Firebase BoM (`activity`, `admob`, `apple-sign-in`, `firebase-ai`, `firebase-app-check`, `firebase-firestore-db`, `firebase-remote-config`, `google-maps`, `google-sign-in`, `messaging-firebase`) now adds a dependency constraint that raises it to 1.8.9. No direct dependency is added.

## 0.14.19

- **NEW** `masamune-whisker-ai-debugger`: the Settings dialog has a `この起動中は非表示` button (`ai_debugger_hide`) that hides the floating button, the panel, notifications and the preview until the app restarts, so store screenshots and screen recordings can be taken from dev builds. Incident detection and automatic sessions keep running. The flag is kept only in memory and never saved; `hide_for_launch()` and `is_hidden_for_launch()` expose it to apps.

## 0.14.18

- **FIX** `masamune-whisker-messaging-firebase`: tapping a push notification now reaches the app. iOS installs a `UNUserNotificationCenterDelegate` that forwards taps as `messageOpened` (a cold-start tap is returned by `getInitialMessage()` or, if it arrives later, delivered once `messageOpened` is observed), and Android reads the launch intent for `getInitialMessage()` and emits `messageOpened` from `onNewIntent`. Before this, `latest_opened_message()` never changed and apps could not open the screen a notification pointed to.

## 0.14.17

- **NEW** `masamune-whisker-model`: `CacheOptions::with_memory_limit(n)` caps the in-memory layer of `CachedStore`. When it grows past `n` rows, the least recently stored or peeked rows are dropped at once down to 90% of the limit; they are still served from the on-device cache or the server. `CachedStore::clear_memory()` empties the in-memory layer without starting a new session (for example on a memory warning), and `memory_len()` returns its size. Stores that write many rows over a long session no longer grow without bound.
- **FIX** `masamune-whisker-messaging-firebase`: requests the notification permission and fetches FCM tokens correctly.

## 0.14.16

- **NEW** `masamune-whisker-attribution`: install attribution sent once to analytics. `AttributionMasamuneAdapter` reads the campaign of the install on the first launch, from the Google Play Install Referrer (`utm_source` / `utm_campaign`) on Android and from Apple Ads through AdServices (Attribution API, retried on 404) on iOS 14.3+. When there is a campaign, it sets the user property `shinogi_campaign` to `ad:<campaign>` and sends the event `shinogi_attribution` (`source`, `campaign`) through `masamune-whisker-logger`. Both names are configurable. Installs without a campaign, or whose value would exceed 36 characters, send nothing. The progress is stored in the local store. Read failures are retried on later launches up to `max_attempts` (default 3). The raw readers are `install_referrer`, `apple_ads_attribution` and `fetch_attribution`.
- **NEW** `masamune-whisker-logger`: `set_user_property(name, value)` sends a user property to every adapter through the new `LoggerAdapter::set_user_property`, which ignores it by default. `FirebaseLoggerAdapter` sets it as a Firebase Analytics user property.

## 0.14.15

- **CHANGE** Scroll indicators are hidden by default. The whisker fork (992dc968) hides the native indicator of `ScrollView` and `List` on every Host unless `show_scroll_indicator: true` is set, and `RefreshScrollView` (and `SliverAppBarScrollView`, which uses it) defaults `show_scroll_indicator` to `false`. Pass `show_scroll_indicator: true` where an indicator is wanted.

## 0.14.14

- **FIX** `masamune-whisker-ai-debugger`: configuration errors no longer name the `MASAMUNE_AI_DEBUGGER_*` variables. Since hosted mode (0.14.11) keeps the request code reachable in release builds, those names were linked into prod binaries and tripped release secret scans that treat them as debugger-config markers.
- **FIX** Apple and Google reauthentication on Android now report `user-mismatch` when Firebase rejects a different account with `ERROR_USER_MISMATCH`.

## 0.14.13

- **NEW** `masamune-whisker-apple-sign-in`: `reauthenticate()` signs the current user in to Apple again (Firebase `reauthenticate`) and returns the Apple token to revoke before deleting the account (`AppleReauthResult` with `token` and `token_type`: the authorization code of the native sheet on iOS, `AppleTokenType::Code`; the access token of Firebase's web flow on Android, `AppleTokenType::AccessToken`). Pass it with the user's fresh ID token to Identity Toolkit `accounts:revokeToken` on a server. Rejects with `user-mismatch` (`is_user_mismatch`) when another Apple ID is chosen.
- **NEW** `masamune-whisker-google-sign-in`: `reauthenticate()` signs the current user in to Google again so sensitive operations such as account deletion see a recent sign-in; `is_user_mismatch` for another Google account.

## 0.14.12

- **FIX** `masamune-whisker-local-notification`: no longer declares `android.permission.USE_EXACT_ALARM`. Google Play restricts it to alarm clock and calendar apps and rejects releases that carry it without the exact alarm declaration. Schedules stay exact on Android 12L and earlier (`SCHEDULE_EXACT_ALARM`, `maxSdkVersion=32`) and fall back to inexact alarms on Android 13 and later unless the app declares `USE_EXACT_ALARM` itself.
- **NEW** `masamune-whisker-ai-debugger`: third request type `基準改善` (workflow improvement) that prefixes the improve command (`AiDebuggerConfig::improve_command`, derived from an edit command ending in `:edit`, e.g. `/dev:habaki:edit` gives `/dev:habaki:improve`; default `/dev:kiwame:improve`). The request type selector cycles `不具合修正` → `要件修正` → `基準改善`.

## 0.14.11

- **NEW** `masamune-whisker-ai-debugger`: hosted mode. `AiDebuggerConfig::hosted(endpoint, project_id, run_id, token)` enables the debugger at runtime in any build profile for host apps (such as the SamuraiAI app overlaying the panel on a deployed website) that receive a short-lived, run-scoped token from the SamuraiAI server. The controller registers the server-issued run id and keeps it when the run is registered again after 404/410; the token is sent as `x-api-key`. Compile-time keys and `ai_debugger_config!` are unchanged, and non-hosted configurations keep the debug + dev/test boundary. Adds `AiDebuggerConfig::is_hosted`.
- **NEW** `masamune-whisker-ai-debugger`: `AiDebuggerConfig::edit_command` sets the command prefixed to `要件修正` requests (default `/dev:kiwame:edit`, e.g. `/dev:habaki:edit`).

## 0.14.10

- **FIX** `masamune-whisker-ai-debugger`: voice input works when SamuraiAI's provider is Google Cloud Vertex AI (`gemini-3.5-transcribe-live`). The app now reads `provider` of the speech token and, for `vertex`, streams 16 kHz `realtimeInput` audio to SamuraiAI's `/ws/speech-live` relay, ends with `audioStreamEnd`, follows the `SMART` / `VERBATIM` transcription modes, skips silence and drops standalone made-up sentences. Before, it always spoke the OpenAI Realtime protocol, so the relay closed the socket with "音声認識サーバーとの接続が切れました". Adds `AiDebugSpeechToken::provider` (`AiDebugSpeechProvider`, `AiDebugTranscriptionMode`).
- **FIX** Android notifications fall back to a system small icon when the app has no icon.

## 0.14.9

- **NEW** `masamune-whisker-manga-reader`: `MangaReader` component that draws dialogue into the blank balloons of manga pages (vertical Japanese with vertical punctuation forms or horizontal text), shrinks text in `step` increments down to `min_scale` and reports `BalloonOverflow`, turns pages by edge taps and swipes following the binding (`ReadingDirection::Rtl` / `Ltr`) with a short slide, prefetches the next pages, exposes the page and balloons to screen readers in reading order and takes identifiers for UI automation. The layout rules (`fit_font_size`, `vertical_form`, `vertical_columns`, `contain_rect`, `zone_action`, `swipe_action`) are public and unit-tested.
- **NEW** `masamune-whisker-sound-effect`: short low-latency sound effects that follow the silent switch. `SoundEffectAdapter`, clonable `SoundEffects` handle (`preload`, fire-and-forget `play` that restarts, `set_muted`), `RuntimeSoundEffectAdapter` with play `history()`, and the native adapter (iOS `.ambient` session with prepared `AVAudioPlayer`s, Android `SoundPool` with `USAGE_ASSISTANCE_SONIFICATION`).

## 0.14.8

- **NEW** `examples/kiwame_sample` is now the template of new apps: whisker 0.19 with the workspace's `[patch.crates-io]` lines (plus `whisker-cng`), the standard layout (`boot`, `router`, `backend`, `i18n` with `localize!`, `theme`, `assets`, `fixtures`, `pages/`, `widgets/`, `models/`, `controllers/`), `env/prod.env`, `scripts/whisker-fork.sh`, `rust-analyzer.toml` and a README listing the placeholders to replace. CI builds it.

## 0.14.7

- **NEW** `masamune-whisker-audio-playlist`: add monotonic sleep-aware `output_clock_ns()`, output deadlines (`QueueItem::with_output_before_ns`, `InterruptOptions::with_output_before_ns`, `AudioPlaylist::set_output_deadline`, `EndReason::Expired`) enforced on iOS and Android before playback latency bounds, and output boundary events (`PlaylistEvent::OutputStarted`, `PlaylistEvent::OutputEnded`).
- **NEW** `masamune-whisker-experiment`: add experiment framework crate with Firebase Remote Config source, reactive evaluation, and exposure logging.
- **FIX** `masamune-whisker-billing` and `masamune-whisker-ui`: extend billing adapter tests and improve Material bottom sheet behavior.

## 0.14.6

- **NEW** `masamune-whisker-messaging` and `masamune-whisker-messaging-firebase`: push messaging adapter interface, `RuntimeMessagingAdapter`, `MessagingMasamuneAdapter`, native FCM module (iOS/Android) and `MasamuneFirebaseMessaging` CNG plugin (`aps-environment`).
- **NEW** `masamune-whisker-billing`: one-time / consumable purchase APIs (`ProductKind`, `query_inapp_products`, `purchase_consumable`, `purchase_with_account`, `query_inapp_purchases`, `consume`, `RuntimeBillingAdapter`) and `BillingMasamuneAdapter::consumables`.
- **NEW** `masamune-whisker-functions` and `masamune-whisker-functions-cloudflare`: `with_app_check(Auth)` to attach `X-Firebase-AppCheck` headers on REST / Cloudflare edge & region requests.

## 0.14.5

- **NEW** (whisker fork `3aec2029`) Follow upstream whisker `v0.19.2` (`whisker-map`, `whisker-scene`, `wheel` events) and add engine sub-pixel motion deferral, idle background wake suppression, Android backdrop blur caching, and iOS box path / shadow / SVG redraw optimizations.
- **NEW** `DatePickerDialog` in `masamune-whisker-ui` supports smooth horizontal drag/fling month switching (`MonthDrag`).
- **FIX** Improve local notification scheduling/handling on Android and iOS and refine Material bottom sheet behavior.

## 0.14.4

- **FIX** Android Google Maps applies the requested background before creating the map view.
- **FIX** AI debugger controller coverage and Android audio session wiring.

## 0.14.3

- **NEW** `DatePickerDialog` in masamune-whisker-ui: a Material 3 date picker ported from Flutter's
  `showDatePicker`, drawn in Whisker so it looks the same on iOS and Android. Tapping the month
  title opens a year grid, the previous / next buttons and a horizontal swipe turn the month, and
  the pencil button switches to typing the date with the number keyboard (separators are inserted
  while typing; invalid and out-of-range dates show an error). Texts and date formats come from
  `DatePickerLabels`.

## 0.14.2

- **NEW** (whisker fork `6bfdb24f`) Builds read cargo's output from the target directory `cargo
  metadata` reports, so `CARGO_TARGET_DIR` / `build.target-dir` can share one target directory
  between apps. iOS hot reload no longer compiles every dependency twice, and each successful
  build deletes stale build artifacts no app still uses (`whisker clean` runs it on demand).
  iOS and Android dev servers of one workspace keep separate hot reload state, and Android keeps a
  retained runtime alive after its Activity is destroyed.
  Apps run `cargo update -p whisker` and reinstall the CLI. The Swift Host SDKs are pinned to the
  same revision.

## 0.14.1

- **FIX** Android audio sessions keep answering media controls after the app task is removed.
- **NEW** Google Maps accepts a background color on Android and iOS to avoid a light flash
  before dark map tiles are drawn.
- **NEW** `masamune-whisker-network`: `interfaces` returns the IPv4 / IPv6 addresses of the active
  network interfaces (loopback and link-local excluded, VPNs marked `point_to_point`);
  `discover_services` browses a DNS-SD service type for a fixed time and resolves what it finds
  (Android `NsdManager`; iOS returns an error for now).
- **NEW** `masamune-whisker-device-info`: `developer_options` reads whether developer options, USB
  debugging and Wireless debugging are on (Android; always `false` on iOS).
- **NEW** `masamune-whisker-app-control`: `open_settings` opens a system settings screen
  (`SettingsPage::App` / `System` / `Developer` / `WirelessDebugging`). On iOS only the app's own
  page can be opened; the Android-only pages return `false`.

## 0.14.0

- **BREAKING** All crates follow the `mathrunet/whisker` fork at whisker 0.19 (fork revision
  `e5545391`). Apps raise their `whisker` / `whisker-plugin` requirements to `0.19` and run
  `cargo update -p whisker`. The Swift Host SDKs are pinned to the same revision.
- **FIX** (whisker fork) iOS `scroll_snap_stop: Always` paging no longer moves back one page when
  the user swipes again past the first or last page while the content is still bouncing.

## 0.13.1

- **NEW** `masamune-whisker-ui`: `ModalBottomSheet` gains `backdrop_blur`, which blurs whatever is
  behind the sheet surface (Flutter's `BackdropFilter` under a translucent sheet). Pair it with a
  translucent `color`. The default `0.0` keeps the previous opaque look.

## 0.13.0

- **NEW** `masamune-whisker-barcode-scanner`: `BarcodeScanner` camera preview element that reports
  QR codes (iOS `AVCaptureSession` + `AVCaptureMetadataOutput`, Android CameraX 1.4.2 + ZXing core
  3.5.3) with `active` start / stop, torch, front camera, the camera permission flow
  (`on_permission`, `camera_permission`, `request_camera_permission`, `open_camera_settings`),
  duplicate filtering (`ScanDebouncer`) and accessibility `identifier` / `label`;
  `decode_qr_from_image` / `decode_qr_from_bytes` / `decode_qr_codes` read QR codes from PNG / JPEG
  images in pure Rust (`image` + `rqrr`); `RuntimeBarcodeScannerAdapter` feeds scans in tests and
  the `test` flavor; a CNG plugin writes `NSCameraUsageDescription`.
- **NEW** `masamune-whisker-local-notification`: `NotificationChannel` / `create_channel` /
  `delete_channel` with `NotificationImportance` (including `High`) and
  `LocalNotificationMasamuneAdapter::channel`; `schedule_daily_with_options` /
  `schedule_once_with_options` with `NotificationOptions` (Android channel and full-screen intent,
  iOS `InterruptionLevel` passive / active / time sensitive); `channel_status` / `channel_enabled`,
  `time_sensitive_setting`, `can_use_full_screen_intent` and `open_full_screen_intent_settings`.
  Calls without options behave as before. iOS passive notifications go to the list only while
  the app is in the foreground. The app declares `USE_FULL_SCREEN_INTENT` and the Time Sensitive
  entitlement itself.
- **NEW** `masamune-whisker-audio-playlist`: gapless queue playback (iOS `AVQueuePlayer`, Android
  Media3 ExoPlayer 1.9.4) of `https://` URLs and local files with item / drain / error events,
  skip, remove, volume and announcement interrupts that pause or duck the queue and restore it at
  the same position. `RuntimeAudioPlaylistAdapter` simulates the queue for tests.
- **NEW** `masamune-whisker-wakelock`: keep the screen awake (iOS `isIdleTimerDisabled`, Android
  `FLAG_KEEP_SCREEN_ON`) with `RuntimeWakelockAdapter` for tests.

## 0.12.0

- **NEW** `masamune-whisker-local-notification`: `schedule_once` schedules a notification once at a
  time in UTC milliseconds (past times are rejected; the schedule is removed after it fires and
  dropped on re-arm once its time has passed), and `schedule_daily_with_payload` adds a payload to
  daily schedules (`schedule_daily` is unchanged). `Schedule` gains `payload`, `once` and `at_ms`.
- **NEW** `masamune-whisker-local-notification`: notification taps. `initial_tap` returns the tap
  that launched the app once, `on_tap` receives taps while the app runs (queued until the first
  subscription), and `LocalNotificationMasamuneAdapter` publishes both to `latest_tap` /
  `take_pending_tap`. iOS reports taps from its notification center delegate, which is also
  installed again after launch, when a scene connects and when the app becomes active so it stays
  in front of a delegate set later (Firebase Messaging); other notifications are still forwarded.
  Android opens the launch activity with `FLAG_ACTIVITY_SINGLE_TOP` and the ID and payload as
  extras, reads the launch intent and `onNewIntent`, delivers each tap once and ignores intents
  relaunched from the recent apps.

## 0.11.0

- **NEW** `masamune-whisker-app-control`: `on_lifecycle` receives foreground / background changes
  (iOS `didBecomeActive` / `didEnterBackground`, Android `ProcessLifecycleOwner` `ON_START` /
  `ON_STOP`) and `current_lifecycle` reads the current state. Android now depends on
  `androidx.lifecycle:lifecycle-process`.
- **NEW** `masamune-whisker-photo-library`: `open_asset` shows an asset in the gallery app on
  Android (`ACTION_VIEW` on its MediaStore URI with read permission). iOS has no public API for
  this and returns `false`.
- **NEW** `masamune-whisker-deeplink`: the CNG plugin restricts a custom scheme to hosts on Android
  (`scheme_hosts`, one `<data android:scheme android:host>` per host) and targets an app link at
  one platform (`android_app_link`, `ios_app_link`, `AppLink::ios` / `AppLink::android`; both
  default to `true`).
- **NEW** `masamune-whisker-logger-firebase`: `set_user_id` sets or clears the Analytics user ID.
- **FIX** `masamune-whisker-functions` / `-functions-cloudflare` / `-functions-firebase`: requests
  with bearer tokens, App Check tokens or credential headers require HTTPS (loopback HTTP only
  through `allow_local_http()`), authenticated requests no longer follow redirects, and error
  Display / Debug output uses fixed descriptions.
- **FIX** `masamune-whisker-logger-firebase`: handled errors are reported to Crashlytics as
  `HandledError` with the fixed reason `handled_error`, without the error text, cause chain or
  context.
- **FIX** `masamune-whisker-firebase-app-check`: iOS Release builds use App Attest and reject the
  `debug` provider override.

## 0.10.0

- **NEW** `masamune-whisker-audio-session`: audio session configuration and activation (audio
  focus on Android), interruption and route change events, Now Playing info, lock screen / Control
  Center / media notification controls with custom actions, remote commands, and a `mediaPlayback`
  foreground service with a wake lock on Android.
- **NEW** `masamune-whisker-location`: location permission (when in use / always, precise),
  current and last known position, position streams with accuracy, distance filter and background
  updates (a `location` foreground service on Android that can reuse an existing notification).
- **NEW** `masamune-whisker-activity`: motion activity permission and stream
  (`CMMotionActivityManager`, Activity Recognition Transition API).
- **NEW** `masamune-whisker-deeplink`: custom scheme, Universal Link and App Link reception at
  launch and while running, `DeeplinkMasamuneAdapter` with filtering, `parse_link`, and a CNG
  plugin for URL schemes, associated domains and intent filters.
- **NEW** `masamune-whisker-photo-library`: photo library permission (including limited access),
  assets by creation date with locations, thumbnails and scaled images.
- **NEW** `masamune-whisker-geocoding`: reverse geocoding with `CLGeocoder` /
  `android.location.Geocoder`.
- **NEW** `masamune-whisker-google-maps`: `GoogleMap` element (Google Maps SDK for iOS 10.x /
  `play-services-maps` 20.1.0) with markers, polylines, map styles, camera moves and events, and a
  CNG plugin for the API keys.

## 0.9.7

- **NEW** `masamune-whisker-admob`: preload an interstitial on Android and iOS,
  then show it if ready without waiting for a network request. Cached ads are
  single-use and expire after one hour.

## 0.9.6

- **FIX** `masamune-whisker-ai-debugger`: the buttons and inputs inside the panel
  (`ai_debugger_close`, `ai_debugger_auth_login` / `ai_debugger_auth_logout`, the login, purchase,
  camera and settings controls) are back in the iOS accessibility hierarchy, so Maestro can target
  them with `id:` / `text:`. The panel container carried the `AI Debugger auth …` label; on iOS a
  labeled view is an accessibility element that hides every descendant. Group labels
  (`AI Debugger auth …`, `デバッグ課金 商品選択`, `デバッグカメラ 画像選択`, the timeout field titles)
  are now 1×1 marker nodes next to the unlabeled container, like the auth observation nodes.

## 0.9.5

- **NEW** `masamune-whisker-firebase-ai`: `GenerationConfig::thinking_level` (`minimal` / `low` /
  `medium` / `high`) sets the model's thinking depth through the host SDK's `ThinkingConfig`.
  Gemini 4 models think at `high` by default and reject `minimal`.
- **NEW** `masamune-whisker-firebase-ai`: `Usage::thoughts_token_count`, the thinking tokens
  (billed at the output rate and not included in `candidates_token_count`).

## 0.9.4

- **FIX** `masamune-whisker-ui`: `TabBarView` no longer shows the horizontal scroll indicator while
  swiping between pages (the tab bar already shows the current page).
- **NEW** `masamune-whisker-webview`: `MasamuneWebView` takes `avoid_keyboard` (default `true`).
  Pass `false` when the host already shrinks the view for the keyboard (a `Scaffold` with
  `resize_to_avoid_bottom_inset`); on iOS the web view then stops avoiding the keyboard by itself.
- **FIX** `masamune-whisker-webview`: on iOS the scroll view no longer adjusts its content insets
  (`contentInsetAdjustmentBehavior = .never`), since the host lays the view out.

## 0.9.3

- **NEW** `masamune-whisker-ui`: `SliverAppBarScrollView` and `AvatarSliverAppBarScrollView`,
  collapsing app bars over a scroll view (Flutter's `SliverAppBar` + `FlexibleSpaceBar`, masamune's
  `UniversalSliverAppBar` / `UniversalAvatarSliverAppBar`). The background stays almost still
  (parallax at a quarter of the scroll) while the content scrolls over it, fades into `bar_color`
  over the last toolbar height, and a toolbar-high bar with the leading button and the actions stays
  pinned. The avatar variant adds a band below the background whose avatar shrinks with the scroll
  and moves behind the bar at half size, plus `under_bottom_actions`. The layout is computed by
  `SliverAppBarLayout::compute` from the scroll offset.
- **NEW** `masamune-whisker-ui`: `RefreshScrollView` takes `on_scroll`.
- **FIX** `masamune-whisker-youtube`: improve the Android player view behavior.

## 0.9.2

- **NEW** `masamune-whisker-ui`: `RefreshScrollView`, pull to refresh (Flutter's `RefreshIndicator`
  / `UniversalListView.onRefresh`). A vertical `ScrollView` whose native control (iOS
  `UIRefreshControl`, Android `SwipeRefreshLayout`) runs the async `on_refresh`
  (`RefreshCallback`, made from `move || async move { … }`) and keeps the spinner up until its
  future finishes; pulls while it runs are ignored, and a `masamune.indicator.show|refresh` trace
  is held meanwhile so the AI debugger can spot spinners that never stop. The children sit in a
  column (`content_style`) at least as tall as the viewport, so empty states stay pullable.
  Without `on_refresh`, and on other hosts, it is a plain `ScrollView`. Requires the whisker fork
  main with `ScrollView::on_refresh` / `refreshing` (whiskerrs/whisker#847); the lock and the
  Swift Host SDK pins now point to fork revision `72840203`.

## 0.9.1

- **Breaking** `masamune-whisker-ai-debugger`: the `voice` input speaks the OpenAI Realtime
  transcription protocol (`gpt-live-transcribe`, 24 kHz PCM16) that SamuraiAI's
  `POST /api/app-debug/runs/{runId}/speech-token` now returns, instead of ElevenLabs Scribe, which
  OpenAI rejected with `invalid_request_error`. `AiDebugSpeechToken` loses `keyterm_library` and
  gains `protocols` (the ephemeral key travels as the `openai-insecure-api-key.…` WebSocket
  subprotocol), `session_update` and `client` (the new `AiDebugSpeechClientConfig`); the default
  `sample_rate` is 24000 and the type no longer implements `Eq`. Like SamuraiAI's web client the app
  sends `session.update` after connecting, ends turns with client-side silence detection, applies
  the noise gate, the automatic stop and the reading → spelling replacements, and commits the
  transcripts in turn order. Register the OpenAI API key in SamuraiAI (Settings → Voice input).
- **FIX** `masamune-whisker-ai-debugger`: `redact` also masks OpenAI ephemeral keys
  (`openai-insecure-api-key.…`, `ek_…`).
- **FIX** `masamune-whisker-ai-debugger`: `HttpTransport` no longer fails with a bare
  `error sending request for url (…)` after the app sat idle behind a tunnel such as Tailscale
  Serve. Idle connections are dropped after 15 s, a request that fails before it is sent is sent
  once more, and transport errors carry the whole cause chain (connection closed, DNS, TLS, …).
- **FIX** `masamune-whisker-youtube`: on Android the player no longer takes focus, so the first tap
  on the video no longer scrolls an enclosing `ScrollView`.

- **NEW** `masamune-whisker-speech-recognition`: streaming speech recognition with partial results
  on Android (`SpeechRecognizer`, preferring `createOnDeviceSpeechRecognizer` and falling back to
  the default service when the on-device model lacks the language). A session listens to the
  microphone, or on Android 13+ to PCM16 mono audio passed with `feed` (`EXTRA_AUDIO_SOURCE`, one
  segmented session) so that an app that already records the microphone does not start a second
  capture. Each `Text` event carries the whole text so far. iOS ships a stub that reports the
  recognizer as unavailable. Function-only native module without a CNG plugin; the app declares
  `RECORD_AUDIO`.
- **NEW** `masamune-whisker-form`: form widgets modeled on katana_form. `FormController` runs every
  field's validator (each field shows its own error) and then each field's `on_saved`, which turns
  the field value into the new form value (`form.field(move |v| …)`); `reset`, `value` and
  `set_value` are included. One `FormStyle` (`provide_form_style` / `use_form_style`) styles every
  field: border (outline / underline / none), paddings, colors, text roles and a floating or top
  label. `FormTextField` sizes itself from the line height of its text style (one line,
  `min_lines`…`max_lines` growing then scrolling, or `expands`), so apps no longer set input
  heights. Also `FormFieldFrame`, `SelectSheet`, `FormEnumModalField` / `FormMapModalField` (and
  the same widgets as `FormEnumDropdownField` / `FormMapDropdownField`), `FormNumModalField`,
  `FormDateField` (year / month / day columns), `FormDateTimeField` (OS pickers),
  `FormCheckbox`, `FormSwitch`, `FormButton`, `FormLabel`, `FormMonthModalField` (year / month
  columns), `FormDurationField` (day / hour / minute / second columns), `FormDateTimeRangeField`
  (the OS date picker for the start, then the end), `FormChipsField` (free-text chips with
  `max_chips` and suggestions), `FormMapTagDropdownField` (multi-select `SelectSheet`, keys shown as
  chips), `FormMedia` / `FormMultiMedia` (URI + media type, picked by the app through the ref's
  `update`), `FormRatingBar`, `FormPinField`, `FormFutureField` (async `on_tap`), `FormBuilder`,
  `FormContainer` and `FormListBuilder`.

## 0.9.0

- **NEW** `masamune-whisker-audio-capture`: microphone capture as PCM16 little-endian mono chunks
  (default 16 kHz, 100 ms) on iOS (`AVAudioEngine` + `AVAudioConverter`), Android (`AudioRecord`
  `VOICE_RECOGNITION`) and the web (`getUserMedia` + `ScriptProcessorNode`). Function-only native
  module without a CNG plugin; the app declares the microphone permission.
- **NEW** `masamune-whisker-ai-debugger`: real-time voice input for the instruction field behind
  the `voice` feature (ElevenLabs Scribe v3 Live through a single-use token from
  `POST /api/app-debug/runs/{runId}/speech-token`, accessibility label `AI debugger voice input`).
  Enable the feature for development builds only; without it neither the recording code nor the
  native module is linked. `AiDebugController::speech_token` / `voice_input_available`,
  `AiDebuggerConfig::voice_input` and `insert_transcript` are new. Like `reqwest` since 0.7.2, the
  WebSocket uses the OS TLS stack (`native-tls`, Security.framework) on iOS and macOS and rustls
  elsewhere, so Apple builds with the feature contain no rustls.
- **NEW** `masamune-whisker-ai-debugger`: CNG plugin `cng::MasamuneAiDebuggerPlugin`
  (`app.plugin::<MasamuneAiDebuggerPlugin>(|c| c.voice_input(true) …)`) writes iOS
  `NSMicrophoneUsageDescription` and Android `RECORD_AUDIO`. It writes nothing by default.
- **FIX** `masamune-whisker-ai-debugger`: builds for `wasm32-unknown-unknown` again (reqwest's
  wasm client has no connect / overall timeouts).

## 0.8.0

- **Breaking** All crates: require whisker 0.18 on the mathrunet/whisker fork main (`1fe19969`), and pin the Swift Host SDKs to the same revision. Apps must raise their `whisker` requirements to `0.18`. Upstream 0.18 removes the wgpu Desktop Host and the `desktop` module platform. The fork revision adds opt-in managed image caching with sized decoding (whiskerrs/whisker#784), the ScrollView `show_scroll_indicator` option (whiskerrs/whisker#839), correct layout paths after `routes!` spreads (whiskerrs/whisker#838) and Android first frames that wait for window insets (whiskerrs/whisker#840).
- **Breaking** `masamune-whisker-ai-debugger`: automatic error and performance incidents default to the `bypassPermissions` mode, so they investigate and fix without waiting for plan approval. Choose another mode in the settings dialog to keep plan approval.
- **FIX** `masamune-whisker-functions`, `masamune-whisker-ai-debugger`: include the 0.7.2 Apple TLS change (the OS TLS stack on iOS and macOS).

## 0.7.2

- **FIX** `masamune-whisker-functions`, `masamune-whisker-ai-debugger`: use the OS TLS stack (`native-tls`, Security.framework) on iOS and macOS instead of rustls, so Apple builds contain no non-OS encryption. Other targets keep rustls. The workspace `reqwest` dependency no longer enables a TLS backend.

## 0.7.1

- **FIX** `masamune-whisker-billing`: preserve Android store failures as versioned status/code errors without SDK debug messages. Startup product loading tolerates unavailable stores and temporary connectivity failures while still reporting invalid requests and unknown errors. Existing native API signatures are unchanged; `StoreFailure` lets apps classify failures and retry product loading after recovery.

## 0.7.0

- **Breaking** `masamune-whisker-screen`: the CNG plugin uses the project protocol. Register it
  with `app.project_plugin::<MasamuneScreen>(|c| …)` instead of `app.plugin`. It sets
  `android:configChanges` (and `android:screenOrientation`) on `MainActivity` in the generated
  `AndroidManifest.xml` instead of writing `app/src/debug` / `app/src/release` manifest overlays,
  which collided with the debug manifest whisker-cng 0.17 generates ("multiple owners for
  generated output app/src/debug/AndroidManifest.xml"). It now also runs with the defaults
  (`RESIZE | KEYBOARD`) when whisker.rs does not mention it. `android_main_activity_overlay` is
  removed.

## 0.6.0

- `masamune-whisker-billing`: upgrade Google Play Billing from 7.1.1 to the Java-only Billing 8.3.0 artifact and adapt product queries to `QueryProductDetailsResult`, preserving the subscription bridge API.

- `masamune-whisker-ui`: added `InkWell` (Flutter's `InkWell`): a tappable box that shows a
  highlight and an ink splash growing from the touch point. `FilledButton`, `OutlinedButton`,
  `TextButton`, the `AppBar` back/close button, `AppBarAction`, `BottomNavigationBar`, `TabBar`,
  `SegmentedTabBar` and the dialog buttons now use it, so they show tap feedback.
- **Breaking** whisker requirements are raised to 0.17 (mathrunet/whisker fork main), which
  reports the pointer position inside the tapped element (`TouchEvent::offset` / `size`) and
  lets a route transition be translucent with a fading barrier
  (`RouteTransition::modal().barrier(color)`, whiskerrs/whisker#834). Swift Host SDK pins follow
  the same fork revision.
- `masamune-whisker-ui`: full-screen pages can be declared explicitly (Flutter's
  `TransitionQuery.fullscreen`). Open the route with `fullscreen_transition()` and wrap the page
  in `Fullscreen` (or call `provide_fullscreen()`); every `AppBar` inside shows a close button (X)
  at the top start by default, also while the page is loading and even with `back: true`.
  `use_fullscreen()` tells custom headers whether they are in a full-screen page, and the new
  `AppBar` prop `hide_leading` hides the leading button.
- **Breaking** `masamune-whisker-logger`: added `Flavor::Test` for automated test builds (E2E
  runs such as Maestro). `Flavor::from_env(Some("test"))` returns it and it logs at Debug like
  dev; `InvalidFlavor` now reads "expected dev, test or prod flavor". Exhaustive `match`es on
  `Flavor` need a `Test` arm.
- **Breaking** `masamune-whisker-ai-debugger`: the debugger is also enabled in debug builds with
  `Flavor::Test`. Emit the `masamune_ai_debugger` cfg from `build.rs` for every flavor except prod
  (dev and test).
- **Breaking** `masamune-whisker-ui`: `BottomNavigationBarItem` and `TabItem` have a new
  `identifier: Option<String>` field (set it with `.identifier(..)`); struct literals need it.
- **Breaking** `masamune-whisker-ui`: `TabScaffold` is removed. Build the tab layout like
  Flutter: create a `TabController` with `use_tab_controller(tabs)` (or `use_tab_controller_with`
  and `TabOptions`), pass `BottomNavigationBar(items: tabs.items(), selected: tabs.selected(),
  on_tap: tabs.on_tap())` to the `bottom_navigation_bar` of a `Scaffold` with
  `ModalLayerHost(layer: tabs.modal_layer())` as its `overlay`, and put `TabView(controller:
  tabs) { Outlet {} }` in its body. `TabItem::new` takes the URL of the tab's root screen as its
  second argument. Selecting a tab now always shows its root screen, also when switching from
  another tab (`TabOptions { reset_on_tab_change: false, .. }` keeps the screens left open in
  the tab).
- `masamune-whisker-ui`: widgets expose accessibility semantics for screen readers and UI
  automation. `FilledButton`, `OutlinedButton` and `TextButton` take `identifier: Option<String>`
  and are labelled with their text, with the button role and the disabled state. `AppBar` takes
  `identifier` (the title is a header; the back button is `<identifier>_back`, labelled "Back"),
  `AppBarAction` takes `identifier` and `label: Option<String>`, bottom navigation destinations
  are tabs with their selected state, and the dialog buttons are `dialog_submit` /
  `dialog_cancel` (`DIALOG_SUBMIT_IDENTIFIER` / `DIALOG_CANCEL_IDENTIFIER`).
- `masamune-whisker-ui`: a `ModalBottomSheet` on a tab screen now slides up over
  the bottom navigation bar instead of above it, and closes when the tab changes. Added
  `ModalLayer`, `provide_modal_layer` and `ModalLayerHost` to draw sheets over a larger area.
- `masamune-whisker-ui`: `Scaffold` takes `bottom_sheet_radius` to round the top corners of
  `bottom_sheet` (with its background and the safe area below it), and the sheet now shrinks
  when the body has no room left (for example with the keyboard open), so a sheet shown as a page
  can scroll its content instead of overflowing the top of the screen.
- `masamune-whisker-ui`: added `fade_upwards_transition()` (`FadeUpwardsTransition`), a
  full-screen page transition for `whisker-router` routes like Flutter's
  `FadeUpwardsPageTransitionsBuilder`: the screen rises slightly from below while fading in, and
  the screen beneath it stays still.
- Added `examples/kiwame_sample`: a minimal app with a test flavor, runtime adapters and
  accessibility identifiers for Maestro E2E flows.

## 0.5.0

- **Breaking** `masamune-whisker-ai-debugger`: `ai_debugger_config!` reads the
  `MASAMUNE_AI_DEBUGGER_*` values only when the app crate is compiled with the
  `masamune_ai_debugger` cfg. Emit it from `build.rs` for dev builds only; without it the
  debugger is disabled. Production debug builds no longer embed the API key or the accounts when
  the variables are set in the build environment.
- `masamune-whisker-ai-debugger`: when disabled, `AiDebugger` wraps its children in a flex
  container instead of a fragment, so it can stay the app root in production builds (a fragment
  root left the screen blank).
- `Scaffold`: added `safe_area_horizontal` (default `true`). With `false` the body runs edge to
  edge in landscape and the side safe areas are handed down through `use_scaffold_insets`.
- `TabScaffold`: tab screens are no longer padded by the side safe areas; each screen's own
  `Scaffold` keeps its content clear of them, so tab backgrounds reach the screen edges.

## 0.4.0

- Added `masamune-whisker-webview`: `MasamuneWebView` (`WKWebView` / `android.webkit.WebView`)
  for app shells around a web app, with scripts injected at document start (`user_scripts`),
  navigation restricted to `allowed_origins` (other links go to `on_external_navigation`),
  `window.open` / `target="_blank"` handed to `on_open_window`, camera / microphone grants for
  `getUserMedia`, `<input type="file">` on Android, recovery when the web content process ends,
  page messaging through `MasamuneWebViewRef` and `WebViewMasamuneAdapter` for app defaults
  (including `max_download_bytes`).
- Added `masamune-whisker-share-receive`: receives text, URLs and images shared by other apps
  (Android `ACTION_SEND` / `ACTION_SEND_MULTIPLE`; iOS Share Extension writing into an App Group),
  delivered once through `take_pending` / `latest_share`, with the `MasamuneShareReceive` CNG
  plugin and `ShareReceiveMasamuneAdapter`.

- Added `masamune-whisker-auth0`: Auth0 Universal Login (Auth0.swift 2.x / Auth0.Android 3.x)
  with credentials stored and renewed by the native credentials managers. `Auth0Adapter` with
  `NativeAuth0Adapter` and `RuntimeAuth0Adapter`, the `Auth0` session handle (`login`, `restore`,
  `access_token`, `logout`, `user_id`; implements `AuthAdapter`), `Auth0MasamuneAdapter` /
  `auth0_auth()`, `Auth0FunctionsAdapter` (adds `auth0_domain` / `auth0_access_token` to request
  bodies) and the `MasamuneAuth0` CNG plugin (iOS URL scheme, Android `auth0Scheme` /
  `auth0Domain` manifest placeholders).
- Added `masamune-whisker-auth0-firebase`: signs in to Firebase Auth with the Auth0 session through
  the `auth0_custom_token` callable (`Auth0CustomTokenAction`); `login`, `restore`, `logout`,
  `sign_in_firebase` and `Auth0FirebaseAuthAdapter`. The Functions backend is passed in by the app.

- Added `masamune-whisker-youtube`: `YouTubePlayer` hosts the YouTube IFrame Player API in a
  native web view (`WKWebView` / `android.webkit.WebView`) with `video_id`, `autoplay`,
  `loop_video` and `origin` props, ready / state / error events and a `YouTubePlayerRef`
  (play, pause, cue, load, seek, mute, unmute); `YouTube` is the 16:9 box of Masamune's
  `VideoWidget` (black until the ID is set and the page transition ended).
- Added `masamune-whisker-model-functions`: `FunctionsStore` reads and writes Firestore documents
  and collections through the `document_model_firestore` / `collection_model_firestore` /
  `aggregate_model_firestore` callables (Masamune's `FunctionsModelAdapter`) as a `RemoteStore`,
  with on-device query evaluation and `field_value` helpers for Masamune timestamps, references
  and counters.
- Added `masamune-whisker-storage-functions`: `FunctionsStorageAdapter` uploads, downloads and
  deletes files through the `storage_firebase` callable (Masamune's `FunctionsStorageAdapter`;
  `{method, path: "{bucket}/{path}", binary (base64), meta}`) as a `StorageAdapter`, with the
  public and download URLs and downloaded bytes cached in memory like `FunctionsStorageDatabase`.
- `masamune-whisker-model`: `CachedStore` keeps an in-memory layer for the current session
  (Masamune's `ref.app.model`). Cacheable rows are served from memory before the on-device cache,
  `CachedStore::peek` returns the last known value of any row synchronously (including rows
  rejected by the cache filter, and `Some(None)` for rows known not to exist), and
  `CacheOptions::with_memory(false)` turns the layer off. The memory is cleared by
  `set_session`, `clear_cache` and `clear_database`.

## 0.3.1

- Added `masamune-whisker-shimmer`: `ShimmerBox` and `ShimmerMultiLine` loading placeholders
  (katana_ui's shimmer widgets), plus `use_shimmer` / `shimmer_gradient` for custom ones.

## 0.3.0

- Added `masamune-whisker-adapter`: `MasamuneAdapter` / `MasamuneAdapters` register plugin
  settings and startup work in one place (Masamune's `masamuneAdapters`). `install` prepares the
  adapters in order and spawns their start work under the installing owner; `primary()` reads
  the installed settings.
- `masamune-whisker-local-notification`: added `LocalNotificationMasamuneAdapter`, which
  configures the channel while the app prepares and re-arms the saved schedules after startup.
- `masamune-whisker-billing`: added `BillingMasamuneAdapter` with the app's product ids;
  `load_products` (run after startup by the adapter) fills `products()` in the configured order.
  On Android, calls made while the store connection is being set up now wait for it instead of
  failing with `billing setup failed`.
- Added adapters to more crates (all existing functions keep working without them):
  - `AdmobMasamuneAdapter`: default banner and interstitial units (`default_banner_ad_unit_id`,
    `show_default_interstitial`) and an optional App Tracking Transparency request after startup.
  - `AiDebuggerMasamuneAdapter`: installs the panic hook once and hands the controller to the root.
  - `AppleSignInMasamuneAdapter` / `GoogleSignInMasamuneAdapter`: the scopes `sign_in` and `link`
    request (unchanged defaults).
  - `FirebaseAiMasamuneAdapter`: the model used by requests whose `model` is empty.
  - `FirebaseAppCheckMasamuneAdapter`: activates App Check while the app prepares.
  - `FirebaseRemoteConfigMasamuneAdapter`: the intervals `fetch` uses, optionally fetched after
    startup.
  - `ImagePickerMasamuneAdapter`: the size `pick` scales images down to.
  - `InAppReviewMasamuneAdapter`: the store pages `review` falls back to.
- `masamune-whisker-appearance`: `ThemeConfig` is now the app-wide theme, like Masamune's
  `AppThemeData`.
  - `Palette` adds `tertiary`, the `*_container` colors, `on_error`, `on_warning`, `success`,
    `info` (with `on_*`) and `shadow`. `Palette::with_brand` swaps the brand colors of a baseline
    and `ColorExt::with_alpha` makes translucent variants.
  - `Typography` (`ThemeConfig::typography`) configures the 15 text roles (size, weight, line
    height, letter spacing) plus `font_size_factor` / `font_size_delta`. `text()` / `bold()` now
    set line height and letter spacing from the Material 3 type scale.
  - `ThemeConfig::font_family` sets the default font family resolver (like
    `defaultFontFamilyResolver`) and `TextStyle::with_family` gives one role its own family.
    Font files are still registered with `masamune-whisker-fonts`.
  - `Shape` / `shape()`, `Spacing` / `spacing()` and `elevation(level)` add corner radius, gap and
    shadow tokens. `set_font_family_resolver` / `font_family` are exported from the crate root.
  - Breaking: `Palette` and `ThemeConfig` have new fields. Build them with struct update syntax:
    `Palette { primary: .., ..Palette::MATERIAL_DARK }` (or `Palette::MATERIAL_DARK.with_brand(..)`)
    and `ThemeConfig { light, dark, storage_key, ..Default::default() }`. Text gets the Material 3
    line heights, so multi-line text may become taller.
- `masamune-whisker-ui`: buttons, dialogs and bottom sheets take their corner radii from
  `shape()`.
- `masamune-whisker-ui`: added `TimePickerDialog`, the Material 3 time picker (Flutter's
  `showTimePicker`) drawn in Whisker, so it looks the same on iOS and Android. It has the dial
  (with the 24-hour double ring) and the keyboard input mode. `HourFormat` picks `HH` / `H` / `h`,
  `TimePickerLabels` takes the localized texts and `TimeOfDay` is the picked value. The crate now
  depends on `whisker-input`.
- `masamune-whisker-appearance`: `Palette` adds `surface_container_highest` (Material's
  `surfaceContainerHighest`).
- Added `masamune-whisker-localize`, which holds everything about languages:
  - `localize!` declares typed strings written as a Rust trait with one implementation per
    language (generates `LANGUAGES`, `register()` and `l()`).
  - `system_languages()` / `on_system_languages_changed()` / `follow_system()` read and follow the
    system languages on Android, iOS and the Web (`navigator.languages`, `languagechange`).
  - `language_name()` gives the native name of a language for language pickers.
  - Breaking: the language selection moved from `masamune-whisker-appearance`
    (`appearance::{LanguagePref, init_locale, change_language, …}` →
    `masamune_whisker_localize::…`), and `appearance::follow_system` no longer follows languages
    (call `masamune_whisker_localize::follow_system` as well). Saved preferences keep working.
  - Breaking: `masamune-whisker-localize-build` became the `build` feature
    (`masamune_whisker_localize::LocalizeBuilder`); generated code now reads
    `::masamune_whisker_localize`.
  - Breaking: `masamune-whisker-device-info` no longer reports `locales`; use
    `masamune_whisker_localize::system_languages()`.
- iOS: every native module now has an iOS implementation (a Swift package next to the Android
  sources; iOS 15 or later): admob, app-control, apple-sign-in, billing, date-picker,
  device-info, firebase-ai, firebase-app-check, firebase-firestore-db, firebase-remote-config,
  fonts, google-sign-in, image-picker, in-app-review, local-notification, share and
  view-capture. Firebase modules use firebase-ios-sdk 12.19.2 like `whisker-firebase`.
  - CNG plugins write the iOS `Info.plist` keys and entitlements: `MasamuneAdmob`
    (`GADApplicationIdentifier`, `SKAdNetworkItems`, tracking usage), `MasamuneImagePicker`
    (camera / photo library usage), `MasamuneFirebaseAppCheck` (App Attest),
    `MasamuneAppleSignIn` (Sign in with Apple), `MasamuneGoogleSignIn` (URL scheme from
    `REVERSED_CLIENT_ID`), `MasamuneAppControl` (`LSApplicationQueriesSchemes`) and
    `MasamuneLocalize` (`CFBundleLocalizations` and localized `InfoPlist.strings`).
  - `masamune-whisker-screen`: `ios_orientations` / `ipad_orientations` set the supported
    orientations; `configChanges` stay Android-only.
  - `masamune-whisker-admob`: added `request_tracking_authorization` (App Tracking
    Transparency; Android reports `Authorized`).
  - `masamune-whisker-local-notification`: added `permission_status()` /
    `PermissionStatus::NotDetermined` so apps can ask on iOS before showing a "blocked" state.
  - `masamune-whisker-boot`: iOS shows no "quit" button (apps must not close themselves there);
    failures offer only "retry" and the update dialog stays up after opening the store.
  - `masamune-whisker-ui`: `Scaffold`, `AppBar`, bottom sheets and `SafeArea` keep clear of the
    side safe areas (landscape iPhones).
- Breaking: `masamune-whisker-billing` has one API for Google Play Billing and StoreKit 2:
  `Product` / `Offer` / `PricingPhase`, `Purchase` (`token` is the purchase token on Android and
  the StoreKit 2 JWS on iOS), `purchase(product_id, offer, replacing)`, `query_purchases`,
  `finish` (acknowledge / `Transaction.finish`) and `on_purchases`. `ProductDetails`,
  `acknowledge` and the response-code constants were removed.
- Whisker comes from the [mathrunet/whisker](https://github.com/mathrunet/whisker) fork `main`
  through `[patch.crates-io]`; `scripts/whisker-fork.sh` checks the lock and installs the
  matching CLI. Added `scripts/check-ios.sh` and an iOS CI job.
- Added `masamune-whisker-logger`: flavor-aware `log` output (dev: Debug+, prod: Warn+)
  with `LoggerAdapter`s that receive records, `send` events and `report_error` errors at
  once, plus `ConsoleLoggerAdapter` and `RuntimeLoggerAdapter`.
- Added `masamune-whisker-logger-firebase`: `FirebaseLoggerAdapter` sends events to
  Analytics and warnings, handled errors and panics to Crashlytics.
- Added `masamune-whisker-cached-image` with URL-keyed temporary files, physical-pixel
  decode bounds, a configurable 64 MiB decoded-image LRU, and cache removal APIs.
- Added `masamune-whisker-functions`, `masamune-whisker-functions-cloudflare` and
  `masamune-whisker-functions-firebase`: typed actions, injectable adapters, JSON REST,
  edge/region routing, callable error details, and runtime stubs.
- **Breaking:** removed `masamune-whisker-workers`. Its parts moved to base crates
  modeled after Flutter Masamune's `katana_auth` / `katana_functions`, so backend
  crates depend only on interfaces:
  - Added `masamune-whisker-auth` (`AuthAdapter`, `Auth`, `RuntimeAuthAdapter`,
    `AuthError`) and `masamune-whisker-auth-firebase` (`FirebaseAuthAdapter`,
    `firebase_auth()`, `current_uid()`).
  - `masamune-whisker-functions` now owns `ApiError`, `ApiResult`, `RetryPolicy`,
    `retry`, `with_timeout`, `client()`, `read_json` and `CallableFailure`, and adds
    `Functions::send`, `FunctionRequest::with_segments` and builder helpers, and
    `ApiError: From<FunctionsError>`.
  - `CallableClient` moved to `masamune-whisker-functions-firebase`; its `firebase`
    feature provides `with_firebase_providers()` and `firebase_app_check_auth()`.
    The legacy `Callable` was removed; use `FirebaseFunctionsAdapter`.
  - `masamune-whisker-functions-cloudflare` dropped its `firebase-auth` feature;
    inject `firebase_auth()` (or any `AuthAdapter`) with `with_auth`.
  - `RestDatabase::new`, `Turso::new` / `with_config`, `Tidb::new` / `with_config` and
    `CloudflareStorageAdapter::new` take a `Functions` handle instead of `Workers`;
    `RestDatabase::workers()` became `functions()` / `request()` / `send()`.
    `masamune-whisker-storage-cloudflare::map_error` accepts `FunctionsError` too.
  - `masamune-whisker-model` re-exports `ApiError`, `ApiResult`, `RetryPolicy`,
    `retry` and `with_timeout`. `masamune-whisker-boot`'s `workers` feature is now
    `functions`.
  - Migration: `Workers::new(url).with_auth(AuthProvider::firebase())` →
    `Functions::new(CloudflareFunctionsAdapter::new(url).with_auth(firebase_auth()))`;
    `AuthProvider::new` / `fixed` / `none` → `Auth::from_fn` / `fixed` / `none`;
    `Callable::new(project, region)` →
    `FirebaseFunctionsAdapter::new(project, region).with_firebase_providers()`.
- Added `masamune-whisker-storage` (`StorageAdapter`, `LocalFile`, `RemoteFile`, `RuntimeStorageAdapter`),
  `masamune-whisker-storage-firebase` (Cloud Storage for Firebase) and
  `masamune-whisker-storage-cloudflare` (Cloudflare R2 through the `storage_cloudflare` worker).
- Added `masamune-whisker-ai-debugger`, the Whisker port of `masamune_ai_debugger`: a dev-only
  floating panel that sends instructions and screenshots to SamuraiAI, reports panics, handled
  errors and slow model loads / progress indicators as AI sessions, and offers debug login,
  forced purchases and debug camera pictures. It uses the same `/api/app-debug/*` API and Maestro
  identifiers as the Flutter package and does nothing in prod.
- `masamune-whisker-logger`: `start_trace` returns a guard that reports `trace_start` /
  `trace_stop` to adapters (default no-op methods); `RuntimeLoggerAdapter` records them as
  `LogEntry::TraceStart` / `TraceStop`.
- `masamune-whisker-model`: `CachedStore::load` / `query` run inside
  `masamune.model.load|<document|collection>|<load|query>|<database>.<table>` traces.
- `masamune-whisker-ui`: `CircularProgressIndicator` runs a `masamune.indicator.show|<trace_name>`
  trace while shown (new `trace_name` prop; `BusyHost` uses `busy`).
- `masamune-whisker-billing`: `debug_force_purchase` / `debug_force_unpurchase` simulate purchases
  for development; they reach `on_purchases` and `query_purchases`.
- `masamune-whisker-image-picker`: `set_debug_picture` makes the camera return a prepared image.
- `masamune-whisker-bridge`: `Subscription::new` wraps a value whose drop ends a subscription.

## 0.2.1

- `masamune-whisker-ui`: `Scaffold` paints the bottom safe area with the color of the bar above it
  (`bottom_navigation_bar_color`, `bottom_sheet_color`). `TabScaffold` takes `bar_color`.

## 0.1.0

- Initial release. Moved the native modules built for NANSURU into `masamune-whisker-*` crates:
  bridge, fonts, device-info, app-control, date-picker, view-capture, share, image-picker,
  local-notification, in-app-review, billing, admob, google-sign-in, apple-sign-in,
  firebase-app-check, firebase-remote-config, firebase-firestore-db, firebase-ai.
- Added the `whisker-router` fix that keeps tabs mounted when switching tabs inside a `Stack`.
