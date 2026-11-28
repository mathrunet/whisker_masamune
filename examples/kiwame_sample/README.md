# kiwame_sample

The template of a new Whisker app on whisker_masamune, and the minimal app of Kiwame's Maestro
E2E flow: a counter screen and a detail screen, a `test` flavor with in-memory runtime adapters,
and an accessibility identifier, label and role on every control.

It is a standalone cargo workspace (excluded from the whisker_masamune workspace) with its own
`Cargo.lock`. CI runs `cargo check` on it so the template keeps building.

## Layout

| Path | Role |
|---|---|
| `Cargo.toml` | Dependencies, `[[bin]] whisker-config`, `[patch.crates-io]` to the whisker fork `main` |
| `whisker.rs` | CNG app configuration (name, bundle id, scheme, version, CNG plugins) |
| `build.rs` | AI debugger cfg and settings for the dev and test flavors only |
| `env/{dev,test,prod}.env` | Build environment exported before building each flavor (`${VAR}` references only) |
| `scripts/whisker-fork.sh` | Copy of whisker_masamune's script: `check` the lock, install the fork `cli` |
| `rust-analyzer.toml` | Format on save with `whisker fmt` |
| `src/lib.rs` | `app()`: preparation (logger, fonts, theme, fixtures, language, adapters) and `render! { Root }` |
| `src/config.rs` | Flavor, version, storage keys, endpoints |
| `src/debugger.rs` | `ai_debugger_config!` controller (logger adapter, `AiDebuggerMasamuneAdapter`, root `AiDebugger`) |
| `src/boot.rs` | `BootScreen` with the app's `boot_task` at route `""` |
| `src/router.rs` | Paths and `routes!` |
| `src/backend.rs` | Stores chosen by flavor (runtime adapters in `test`) |
| `src/i18n.rs` | `localize!` strings (`en_US`, `ja_JP`) |
| `src/theme.rs` | `ThemeConfig` / `init_theme` |
| `src/assets.rs` | Bundled asset paths and font registration |
| `src/fixtures/` | Initial data of the `test` flavor, applied only in that flavor |
| `src/{pages,widgets,models,controllers}/` | Screens, shared widgets, data models, shared state |

`gen/` (generated native projects), `target/`, `.cargo/` and `.tmp/` are git-ignored.

## Using it as a template

1. Install the fork CLI and create the app: `scripts/whisker-fork.sh cli`, then
   `whisker new <name>`.
2. Copy over the new app: `Cargo.toml`, `whisker.rs`, `build.rs`, `env/`, `src/`, `scripts/`,
   `rust-analyzer.toml` and `.gitignore` (not `Cargo.lock`, `gen/` or `target/`).
3. In `Cargo.toml`, replace every `path = "../../packages/..."` dependency with the git form
   written in the comment above it, pinned to a release tag:
   `{ git = "https://github.com/mathrunet/whisker_masamune", tag = "vX.Y.Z" }`.
   Keep `[patch.crates-io]` as is (every line has the same source string).
4. Replace the placeholders below.
5. Verify: `cargo generate-lockfile`, `scripts/whisker-fork.sh check`, `whisker doctor`,
   `cargo check`, `cargo clippy --all-targets`, `cargo fmt --check` (`whisker fmt` to fix), and
   `cargo check --features whisker-config --bin whisker-config`.

## Placeholders

Every app-specific value uses one of these spellings, so a case-sensitive replace of each token
covers the template:

| Token | Meaning | Example |
|---|---|---|
| `kiwame_sample` | crate name (snake_case) and storage key prefix | `my_app` |
| `KIWAME_SAMPLE` | prefix of the build variables (`_FLAVOR`, `_BUILD_NUMBER`, `_API_ENDPOINT`) | `MY_APP` |
| `net.mathru.kiwamesample` | iOS bundle id and Android application id / package | `net.mathru.myapp` |
| `KiwameSample` | Xcode scheme (`gen/ios/<scheme>.xcodeproj`) | `MyApp` |
| `Kiwame Sample` | display name (English) | `My App` |
| `極サンプル` | display name (Japanese) | `マイアプリ` |

Where they appear:

| File | Place |
|---|---|
| `Cargo.toml` | `[package] name` |
| `whisker.rs` | constants `FLAVOR_ENV`, `BUILD_NUMBER_ENV`, `DISPLAY_NAME`, `DISPLAY_NAME_JA`, `BUNDLE_ID`, `IOS_SCHEME` (and `VERSION`) |
| `build.rs` | constant `FLAVOR_ENV` |
| `src/config.rs` | `FLAVOR` (`option_env!` needs the literal), `THEME_STORAGE_KEY`, `LANGUAGE_STORAGE_KEY`, `API_ENDPOINT` variable |
| `src/i18n.rs` | `app_name` of `En` and `Ja` |
| `src/lib.rs` | message of the flavor `expect` in `prepare`, crate doc |
| `src/fixtures/mod.rs` | module doc |
| `env/{dev,test,prod}.env` | header comments |

The flavor variable must be the same in `whisker.rs`, `build.rs` and `src/config.rs`. Kiwame
records it as `flavor_env` and sets it (`<APP>_FLAVOR=test`) when it builds for Maestro.

After replacing, remove the counter and detail screens and their Maestro identifiers, and
write the app's own `boot_task`, routes, models, strings and theme.

## Environment files

`env/<flavor>.env` is exported before building that flavor. The template commits only `${VAR}`
references; values come from the environment (Samurai Passwords). If an app writes literal
secrets into these files, git-ignore them (`/env/*.env`). The AI debugger keys are needed only
for dev and test: `build.rs` compiles the debugger out of prod builds.
