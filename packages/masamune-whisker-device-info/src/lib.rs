//! Device screen size, time zone, app version and appearance settings. System languages are in
//! masamune-whisker-localize.

use masamune_whisker_bridge::NativeModule;
pub use masamune_whisker_bridge::{NativeError, NativeResult, Subscription};

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "DeviceInfo")
}

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub offset_minutes: i32,
    /// Android package name; the bundle identifier on iOS.
    #[serde(default)]
    pub package_name: Option<String>,
    /// `versionName`; `CFBundleShortVersionString` on iOS.
    #[serde(default)]
    pub version_name: Option<String>,
    /// `versionCode`; `CFBundleVersion` on iOS (`None` when it is not a plain integer such as `"1.2"`).
    #[serde(default)]
    pub version_code: Option<i64>,
    /// Android API level (`Build.VERSION.SDK_INT`). Android only: always `0` on iOS.
    #[serde(default)]
    pub sdk_int: i32,
    /// The app is a debuggable build (`FLAG_DEBUGGABLE`); on iOS, whether the module was compiled
    /// with the `DEBUG` condition (debug configuration).
    #[serde(default)]
    pub debuggable: bool,
    /// Window width in dp (points on iOS).
    #[serde(default)]
    pub width_dp: f64,
    /// Window height in dp (points on iOS).
    #[serde(default)]
    pub height_dp: f64,
    /// Pixels per dp (the screen scale on iOS).
    #[serde(default)]
    pub density: f64,
    /// System dark mode is on.
    #[serde(default)]
    pub night_mode: bool,
    /// `"portrait"` or `"landscape"`.
    #[serde(default)]
    pub orientation: String,
    /// System font scale (1.0 = default).
    #[serde(default)]
    pub font_scale: f64,
    /// The user asked the OS to reduce motion: iOS "Reduce Motion"
    /// (`UIAccessibility.isReduceMotionEnabled`); Android "Remove animations" (the animator
    /// duration scale is 0).
    #[serde(default)]
    pub reduce_motion: bool,
}

pub fn info() -> NativeResult<DeviceInfo> {
    module().call("info", &serde_json::json!({}))
}

/// State of the system developer options.
///
/// Android only: on iOS every field is `false`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeveloperOptions {
    /// Developer options are turned on (`Settings.Global.DEVELOPMENT_SETTINGS_ENABLED`).
    #[serde(default)]
    pub enabled: bool,
    /// USB debugging is on (`Settings.Global.ADB_ENABLED`).
    #[serde(default)]
    pub adb_enabled: bool,
    /// Wireless debugging is on (`adb_wifi_enabled`, Android 11 and later).
    #[serde(default)]
    pub adb_wifi_enabled: bool,
}

/// Reads the developer options state. See [`DeveloperOptions`].
pub fn developer_options() -> NativeResult<DeveloperOptions> {
    module().call("developerOptions", &serde_json::json!({}))
}

/// Size of the screen (the app window).
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenMetrics {
    #[serde(default)]
    pub width_dp: f64,
    #[serde(default)]
    pub height_dp: f64,
    #[serde(default)]
    pub density: f64,
}

/// Receives screen size changes (rotation, multi-window). The current value is also delivered right after subscribing.
pub fn on_metrics_changed(handler: impl Fn(ScreenMetrics) + 'static) -> Subscription {
    module().subscribe("metricsChanged", handler)
}

/// Device configuration that can change while the app runs (dark mode, orientation, font scale
/// and window size).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConfiguration {
    #[serde(default)]
    pub night_mode: bool,
    /// `"portrait"` or `"landscape"`.
    #[serde(default)]
    pub orientation: String,
    #[serde(default)]
    pub font_scale: f64,
    /// See [`DeviceInfo::reduce_motion`].
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub width_dp: f64,
    #[serde(default)]
    pub height_dp: f64,
    #[serde(default)]
    pub density: f64,
}

/// Receives configuration changes (dark mode, orientation, font scale, reduce motion). The current value is
/// delivered right after subscribing.
///
/// On Android this requires `uiMode` in the activity's `configChanges`, otherwise Android
/// recreates the activity instead. On iOS it works without any setup (window size, trait and
/// Dynamic Type changes are observed directly).
pub fn on_configuration_changed(handler: impl Fn(DeviceConfiguration) + 'static) -> Subscription {
    module().subscribe("configurationChanged", handler)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduce_motion_is_read_and_defaults_to_false() {
        let info: DeviceInfo =
            serde_json::from_str(r#"{"reduceMotion":true,"fontScale":1.3}"#).unwrap();
        assert!(info.reduce_motion);
        let config: DeviceConfiguration = serde_json::from_str(r#"{"nightMode":false}"#).unwrap();
        assert!(!config.reduce_motion);
    }
}
