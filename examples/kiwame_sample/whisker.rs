//! App configuration (CNG). Generates the iOS and Android projects under `gen/`.
//!
//! App-specific values are the constants below (see README.md for the full list).

use masamune_whisker_localize::cng::MasamuneLocalize;

/// Flavor variable of the app (same name as `src/config.rs` and `build.rs`).
const FLAVOR_ENV: &str = "KIWAME_SAMPLE_FLAVOR";
/// Store build number variable (set by the release build; 1 for local runs).
const BUILD_NUMBER_ENV: &str = "KIWAME_SAMPLE_BUILD_NUMBER";
/// Home screen name (English, the development language).
const DISPLAY_NAME: &str = "Kiwame Sample";
/// Home screen name in Japanese.
const DISPLAY_NAME_JA: &str = "極サンプル";
/// iOS bundle id and Android application id / package.
const BUNDLE_ID: &str = "net.mathru.kiwamesample";
/// Xcode scheme (and `gen/ios/<scheme>.xcodeproj`).
const IOS_SCHEME: &str = "KiwameSample";
/// Marketing version shown in the stores.
const VERSION: &str = "0.1.0";

fn main() {
    // Fail fast on a typo instead of building another flavor. Unset means prod.
    match std::env::var(FLAVOR_ENV).as_deref() {
        Err(_) | Ok("dev" | "test" | "prod") => {}
        Ok(_) => panic!("{FLAVOR_ENV} must be dev, test or prod"),
    }
    let build_number = std::env::var(BUILD_NUMBER_ENV)
        .map(|value| {
            value
                .parse::<u32>()
                .ok()
                .filter(|number| *number > 0 && *number <= 2_100_000_000)
                .unwrap_or_else(|| panic!("{BUILD_NUMBER_ENV} must be a positive build number"))
        })
        .unwrap_or(1);
    whisker_cng::run(|app| {
        app.name(DISPLAY_NAME)
            .bundle_id(BUNDLE_ID)
            .version(VERSION)
            .build_number(build_number);
        app.android(|android| {
            android
                .package(BUNDLE_ID)
                .application_id(BUNDLE_ID)
                .launcher_activity(".MainActivity")
                .min_sdk(24)
                .target_sdk(36);
        });
        app.ios(|ios| {
            ios.bundle_id(BUNDLE_ID)
                .scheme(IOS_SCHEME)
                .deployment_target("15.0");
        });
        // Languages of `src/i18n.rs`, so iOS shows its system UI in the device language.
        app.project_plugin::<MasamuneLocalize>(|localize| {
            localize
                .strings("en", "CFBundleDisplayName", DISPLAY_NAME)
                .strings("ja", "CFBundleDisplayName", DISPLAY_NAME_JA);
        });
    });
}
