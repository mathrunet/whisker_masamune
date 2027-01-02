# masamune-whisker-ai-debugger

AI debugger for dev and test builds of Whisker apps, ported from Flutter's `masamune_ai_debugger`. A floating
button opens a panel that sends instructions, screenshots and files to SamuraiAI, and unexpected errors,
panics and slow operations become AI sessions automatically. It speaks the same
`/api/app-debug/*` API and exposes the same accessibility identifiers and labels as the Flutter
package, so the existing SamuraiAI backend and Maestro flows work unchanged.

Only debug builds with `Flavor::Dev` or `Flavor::Test` enable it (test builds keep it so automated
E2E runs can report to SamuraiAI). In release builds or prod the overlay renders only its children, the logger adapter
and panic hook drop everything, and nothing is sent. The only exception is [hosted mode](#hosted-mode),
an explicit runtime opt-in for host apps such as SamuraiAI.

## Setup

Compile-time values, read in the app crate by `ai_debugger_config!`:

| Variable | Value |
|---|---|
| `MASAMUNE_AI_DEBUGGER_PROJECT_ID` | SamuraiAI project id (the app path with `/` replaced by `-`) |
| `MASAMUNE_AI_DEBUGGER_ENDPOINT` | SamuraiAI base URL (`/api/app-debug/…` is appended) |
| `MASAMUNE_AI_DEBUGGER_API_KEY` | Sent as `x-api-key` |
| `MASAMUNE_AI_DEBUGGER_ACCOUNTS` | Optional `id1:pass1,id2:pass2` debug accounts |

The values are read only when the app crate opts in with the `masamune_ai_debugger` cfg in a
debug build. Emit it from the app's `build.rs` for every flavor except prod (dev and test), so production binaries never
contain the API key or the accounts, even when the variables are set in the build environment:

```rust,ignore
// build.rs
println!("cargo::rustc-check-cfg=cfg(masamune_ai_debugger)");
println!("cargo::rerun-if-env-changed=MY_APP_FLAVOR");
// Unset means prod, so only an explicit dev or test flavor opts in.
if matches!(std::env::var("MY_APP_FLAVOR").as_deref(), Ok("dev" | "test")) {
    println!("cargo::rustc-cfg=masamune_ai_debugger");
}
```

The API key is compiled into dev and test builds: never distribute them. Set `<APP>_FLAVOR=prod` for
production builds. Development requires an explicit `<APP>_FLAVOR=dev` (or `test` for automated
test builds).

```rust,ignore
use masamune_whisker_ai_debugger::{AiDebugController, AiDebugger, ai_debugger_config};
use masamune_whisker_logger::{ConsoleLoggerAdapter, Flavor, LoggerConfig};
use whisker::prelude::*;

thread_local! {
    static DEBUGGER: AiDebugController = {
        let flavor = Flavor::from_env(option_env!("MY_APP_FLAVOR")).expect("flavor");
        AiDebugController::new(ai_debugger_config!(flavor)).expect("ai debugger")
    };
}

fn prepare() {
    let debugger = DEBUGGER.with(Clone::clone);
    let flavor = Flavor::from_env(option_env!("MY_APP_FLAVOR")).expect("flavor");
    LoggerConfig::new(flavor)
        .adapter(ConsoleLoggerAdapter::new())
        .adapter(debugger.logger_adapter())
        .init()
        .expect("logger");
    // After other hooks (such as Crashlytics' `record_panics`), so every hook runs.
    debugger.install_panic_hook();
}

#[whisker::main]
fn app() -> Element {
    prepare();
    let debugger = DEBUGGER.with(Clone::clone);
    render! {
        AiDebugger(controller: debugger) {
            Root {}
        }
    }
}
```

Put `AiDebugger` at the root, outside `AppRoot` and the router, so it survives rebuilds and
captures the whole app. Screenshots use `masamune-whisker-view-capture` (Android and iOS).

## What it does

- **Panel**: tap the button to open or close it, long-press to take a screenshot and open it, drag
  the button to move both. The button starts at the top right; the panel opens below it, or above
  it in the lower half of the screen. The panel looks like the AI debugger built into
  SamuraiAI. Its first selector shows the project the session is created in; it is always disabled
  because the server decides the project (`AiDebugController::project_name`). The second one picks
  the AI (`自動` or one of `providers`) and is saved with the settings. Type an instruction, attach
  screenshots (up to six) and files (up to 100 MB each; 10 attachments in total), and pick the request type (`不具合修正` / `要件修正`, which prefixes the edit command,
  `/dev:kiwame:edit` by default; see `edit_command` / `基準改善`, which prefixes the improve
  command, `/dev:kiwame:improve` by default; see `improve_command`), the mode
  (`Plan` / `bypassPermissions`, defaulting to `bypassPermissions`) and the model (`Astra` / `Sol` / `Terra` / `Luna`) with the
  bottom-row icon buttons (each selector shows its value as a tinted Lucide icon; the accessibility
  labels keep the text names, e.g. `Mode Plan`, `Model Sol`). The settings
  dialog chooses the provider, the model and mode for error and performance incidents (the mode
  defaults to `bypassPermissions`, so automatic sessions investigate and fix without waiting for
  plan approval), and the slow-operation thresholds. Settings are saved per project with `whisker-local-store`.
  The `この起動中は非表示` button at the bottom of the dialog hides the whole debugger UI (button,
  panel, notifications) until the app restarts, for example before taking store screenshots;
  incidents are still detected and sent. Nothing is saved, so the debugger shows again on the next
  launch. Apps can do the same with `hide_for_launch()` and read it with `is_hidden_for_launch()`.
- **Unexpected errors**: panics (`install_panic_hook`) and `report_error` calls (through the
  logger adapter) become `exception` incidents with a screenshot. Set
  `report_handled_errors(false)` to send handled errors as `error` breadcrumbs only.
- **Slow operations**: `masamune-whisker-model` traces `CachedStore::load` / `query` and
  `masamune-whisker-ui` traces visible progress indicators. Model loads over 5 seconds and
  indicators over 10 seconds become `performance` incidents (thresholds are adjustable).
- **Breadcrumbs**: `send_event`, log records (Info and above) and finished traces are batched to
  `/events` before requests and incidents.
- **Run lifecycle**: the run registers once, sends a heartbeat every 30 seconds, and is recreated
  when the server answers 404/410 (with a new run id, or the same id in hosted mode).

`要件修正` requests start with the edit command unless the text already starts with it. Set it for
apps developed with another framework:

```rust,ignore
let config = ai_debugger_config!(flavor).edit_command("/dev:habaki:edit");
```

`基準改善` (workflow improvement) requests start with the improve command in the same way. It
asks the framework to fix its own review and generation criteria so the reported issue does not
recur, and to fix the same issue across the current project. Without `improve_command`, an edit
command ending in `:edit` gives the one ending in `:improve` (`/dev:habaki:edit` gives
`/dev:habaki:improve`); other edit commands give none, and the text is sent as is.

Identical incidents (digits ignored) are sent once per launch, and incidents less than one second
apart are dropped. Instructions, messages, stack traces and context values are redacted (bearer
tokens, `token=` / `password=`-style assignments and email addresses) and truncated before sending.

## Hosted mode

A host app that overlays the panel on content it does not build itself (for example the SamuraiAI
app opening a deployed website in a WebView) has no compile-time key and may be a release build.
It enables the debugger at runtime with credentials the SamuraiAI server issues for a single run:

```rust,ignore
// `run_id` and `token` (`wdt_…`) come from the SamuraiAI server for this run only.
let config = AiDebuggerConfig::hosted(endpoint, project_id, run_id, token)
    .edit_command("/dev:habaki:edit");
let debugger = AiDebugController::new(config)?;
assert!(debugger.config().is_hosted());
```

- `hosted` uses the defaults of `AiDebuggerConfig::new(Flavor::Dev)` and is enabled in any build
  profile and flavor. `enabled()` of non-hosted configurations is unchanged.
- The controller registers the server-issued run id instead of generating one, and keeps it when
  the run is registered again after 404/410, because the token is bound to that run.
- The token is sent as `x-api-key`. It is a short-lived, run-scoped token; never pass a general
  API key to `hosted`.
- Hosted mode does not read the `MASAMUNE_AI_DEBUGGER_*` compile-time values; `ai_debugger_config!`
  is unchanged.
- Install the logger adapter and `install_panic_hook` (or `AiDebuggerMasamuneAdapter`) only for the
  app being debugged. A host app should not route its own logs, handled errors and panics to the
  hosted run, so it normally registers neither.

## Files

On Android and iOS the paperclip button opens the system document picker
(`masamune-whisker-file-picker`; no permission or setup needed). The picked files are copied to
the app's cache, uploaded with the request (`POST /api/app-debug/runs/{runId}/files`, the raw
content with its type and an `X-Asset-Filename` header) and deleted when they are sent or removed.
`AiDebugController::send_with_files` does the same without the panel. A custom `AiDebugTransport`
has to implement `upload` to support files.

## Voice input (development builds only)

With the `voice` feature the prompt panel gets a microphone button (accessibility label
`AI debugger voice input`, shared with the Flutter package). Tap it to dictate into the
instruction field and tap again to stop. SamuraiAI answers
`POST /api/app-debug/runs/{runId}/speech-token` with the provider chosen in Settings → Voice input:

- **Google Cloud Vertex AI** (`provider: "vertex"`, `gemini-3.5-transcribe-live`): a one-time
  ticket for SamuraiAI's `speech-live` relay. The app streams 16 kHz PCM16 as `realtimeInput`
  and sends `audioStreamEnd` when stopped. Vertex AI detects the turns itself; the app sends audio
  only around speech (silence is skipped after 2 seconds, with 300 ms of pre-roll when speech
  resumes) and drops well-known made-up sentences that stand alone ("ご視聴ありがとうございました").
  In `SMART` mode the committed text covers the whole session and is inserted when you stop; in
  `VERBATIM` mode each turn is inserted as it completes.
- **OpenAI** (`provider: "openai"`, `gpt-live-transcribe`): an ephemeral key. The app connects to
  OpenAI with the key as a WebSocket subprotocol and streams 24 kHz PCM16 straight to it.

- **Browser** (the default of SamuraiAI) has no counterpart in apps: the server answers 409 and the
  panel asks to choose Gemini or OpenAI in Settings → Voice input.

The interim transcript is shown faintly under the field and committed sentences are appended to it
(a space is added only between ASCII words). Register the provider's credentials in SamuraiAI
(Settings → Voice input) first; without them the panel says so.

With OpenAI the app ends each turn itself (`gpt-live-transcribe` has no server VAD): after speech,
a silence of `commitSilenceMs` sends `input_audio_buffer.commit`. The other settings of SamuraiAI's
voice input apply to both providers: the noise gate (`noiseGateDb`), the automatic stop when the
text has not changed for `autoStopSilenceSec` seconds (0 disables it) and the reading → spelling
replacements of the key terms (`Flutter = フラッター`). Stopping waits up to 3 seconds for the
outstanding transcripts; with Vertex AI the text shown so far is kept if none arrives.

The feature pulls in `masamune-whisker-audio-capture` (the microphone native module) and a
WebSocket client (tokio-tungstenite on iOS / Android, `web_sys::WebSocket` on the web).
whisker-cng links native modules only for crates in the app's dependency graph, so enable the
feature for development builds only and production builds contain neither the recording code nor
the native module.

1. Forward an app feature to the debugger's `voice` feature:

   ```toml
   # Cargo.toml of the app
   [features]
   voice = ["masamune-whisker-ai-debugger/voice"]
   ```

   SamuraiAI enables this feature by itself for on-device builds of the dev and test flavors.

2. Run development builds with it (`whisker run ios --features voice`, the same for `android`;
   `cargo run --bin whisker-config --features whisker-config -- ios --features voice` to only
   generate `gen/`). Build prod without it.

3. Declare the microphone permission for the same flavors in `whisker.rs`. The CNG plugin of this
   crate writes iOS `NSMicrophoneUsageDescription` and Android `RECORD_AUDIO`; it writes nothing
   unless `voice_input(true)` is set:

   ```rust,ignore
   use masamune_whisker_ai_debugger::cng::MasamuneAiDebuggerPlugin;

   let flavor = std::env::var("MY_APP_FLAVOR").unwrap_or_default();
   if matches!(flavor.as_str(), "dev" | "test") {
       app.plugin::<MasamuneAiDebuggerPlugin>(|c| {
           c.voice_input(true)
               .microphone_usage("Used for voice input of the AI debugger (development builds only).");
       });
   }
   ```

   The plugin belongs to this crate rather than `masamune-whisker-audio-capture` because
   whisker-cng builds plugin binaries without the app's features.

The button appears only when the crate is built with the feature, the debugger is enabled (debug
build with the dev or test flavor and the `masamune_ai_debugger` cfg) and
`AiDebuggerConfig::voice_input` was not set to false. The whisker-input field does not expose its
selection, so transcripts are appended at the end of the instruction.

| | Without `voice` | With `voice` |
|---|---|---|
| Microphone button, recording and WebSocket code | not compiled | compiled |
| `masamune-whisker-audio-capture` native module (iOS `WhiskerModules`, Android `native-graph.json`) | not linked | linked |
| Microphone permission | only if `whisker.rs` enables the plugin | written by the plugin (dev / test) |

## Context

Whisker has no widget tree to walk; supply the page, route and selected state yourself:

```rust,ignore
let config = ai_debugger_config!(flavor).context_provider(|| async {
    Some(AiDebugContextSnapshot {
        page_name: Some("Home".into()),
        route: Some(current_path()),
        ..Default::default()
    })
});
```

## Debug login, purchase and camera

Each panel appears when its callbacks are given. Callbacks return `Result<_, String>`; the error
text is shown in the panel.

```rust,ignore
use whisker_firebase::auth::Auth;

let config = ai_debugger_config!(flavor)
    .auth(
        AiDebugAuth::new(
            |email, password| async move {
                let auth = Auth::instance().map_err(|e| e.to_string())?;
                auth.sign_in_with_email_and_password(&email, &password)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            },
            || async { Auth::instance().and_then(|a| a.sign_out()).map_err(|e| e.to_string()) },
            // Read inside a reactive computation: reading a signal keeps the panel current.
            || Ok(Auth::instance().map_err(|e| e.to_string())?.user_signal().get().is_some()),
        )
        .anonymous_login(|| async {
            let auth = Auth::instance().map_err(|e| e.to_string())?;
            auth.sign_in_anonymously().await.map(|_| ()).map_err(|e| e.to_string())
        }),
    )
    .auth_snapshot(|| Ok(app_auth_snapshot()))
    // Features `billing` / `image-picker`:
    .purchase(AiDebugPurchase::billing(vec![
        AiDebugPurchaseProduct::new("premium_monthly", "Premium (monthly)"),
    ]))
    .camera(AiDebugCamera::image_picker(vec![(
        AiDebugCameraPicture::new("receipt", "Receipt"),
        PickedImage { path: receipt_path(), width: 1080, height: 1440 },
    )]));
```

- `AiDebugPurchase::billing` (feature `billing`) uses `masamune_whisker_billing::debug_force_purchase`:
  the forced purchase reaches `on_purchases` and `query_purchases` without the store, with the
  token `DEBUG_PURCHASE_TOKEN`.
- `AiDebugCamera::image_picker` (feature `image-picker`) uses
  `masamune_whisker_image_picker::set_debug_picture`: the camera returns the prepared image.
- With `MASAMUNE_AI_DEBUGGER_ACCOUNTS`, the login panel lists the accounts (alias or id, never the
  password) instead of the email/password form.
- `auth_snapshot` exposes the real auth state to Maestro. Never derive `identity` from the debug
  account; use a stable non-secret token of the signed-in user.

## Maestro

| Identifier / label | Element |
|---|---|
| `ai_debugger_open` / `AI Debuggerを開く` | Floating button while the panel is closed |
| `ai_debugger_toggle` / `AI Debuggerを折りたたむ` | Floating button while the panel is open |
| `ai_debugger_close` / `閉じる` | Close button of the panel |
| `ai_debugger_auth_login` / `ai_debugger_auth_logout` (label `AIデバッガー認証`) | Login / logout button |
| `ai_debugger_auth_account_<alias or account_N>` | Account row (left out for invalid or duplicate aliases) |
| `ai_debugger_auth_{schema_version,state,identity,restore_state,boot_state,boot_id,login_count}` | 1×1 observation nodes whose label is the value, present while collapsed |
| `AI Debugger auth unknown\|authenticated\|unauthenticated` | 1×1 node inside the panel when debug login is configured |
| `AIデバッガー指示入力`, `スクリーンショット`, `設定`, `送信`, `Mode <mode>`, `Model <model>` | Prompt panel |
| `プロジェクト <name>` (disabled), `AIの選択 <name>`, `AI <name>` | Project, AI selector and the rows of its open list |
| `ファイルを添付`, `スクリーンショットを削除`, `<file name>を削除` | Attachments |
| `AI debugger voice input` | Microphone button (feature `voice`) |
| `デバッグログイン メールアドレス` / `パスワード` / `実行`, `デバッグ匿名ログイン実行`, `デバッグアカウントログイン <alias or id>` | Login panel |
| `デバッグ課金 商品選択` (1×1 node before the product chips), `デバッグ強制課金実行`, `課金解除 <id>` | Purchase panel |
| `デバッグカメラ 画像選択` (1×1 node before the picture chips), `デバッグカメラ画像設定実行`, `カメラ画像解除 <id>` | Camera panel |
| `AI Debugger provider <name or automatic>`, `設定を閉じる`, `プレビューを閉じる`, `AI入力へ戻る` | Settings, preview and back buttons |
| `ai_debugger_hide` / `AI Debuggerを非表示` | Settings button that hides the debugger until the app restarts |

## Testing

`AiDebuggerConfig::transport` replaces the HTTP client and `settings_store` the saved settings
(`MemorySettingsStore`). `AiDebugController::attach` takes the task spawner; tests can pass
`tokio::task::spawn_local` inside a `LocalSet`.

## Differences from the Flutter package

- Assignment redaction keeps the key (`password=[REDACTED]`) instead of a literal `$1`.
- No automatic widget tree; use `context_provider`.
- No app lifecycle events in Whisker: the run stays alive with heartbeats and the server expires
  it after the app stops.
- Purchase and camera pictures are chosen from chips instead of drop-downs.

## Security boundary

The debugger runs only in debug builds with an explicit `dev` or `test` flavor. Unset flavor is
production. Release builds disable the controller, overlay, settings I/O and reporting
even when passed `Flavor::Dev` or `Flavor::Test`. The configuration macro does not read compile-time API
keys or test accounts in release builds. Do not distribute development builds or pass
credentials through separate literals in application code.

Hosted mode (`AiDebuggerConfig::hosted`) is the only way to enable the debugger outside that
boundary. It is an explicit runtime opt-in for host apps (such as SamuraiAI) that receive a
short-lived, run-scoped token from the server for a single run. It does not read compile-time keys,
and the token only authorizes that run. Never pass general API keys to it, and never create a
hosted configuration from values compiled into the app.
