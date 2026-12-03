#![doc = include_str!("../README.md")]

mod adapter;
mod parse;

pub use adapter::{AttributionMasamuneAdapter, AttributionOutcome};
pub use masamune_whisker_bridge::{NativeError, NativeResult};
pub use parse::{
    APPLE_ADS_SOURCE, Attribution, MAX_VALUE_LEN, VALUE_PREFIX, parse_apple_ads,
    parse_install_referrer,
};

use masamune_whisker_bridge::NativeModule;
use serde_json::json;

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "Attribution")
}

/// The store whose attribution source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributionPlatform {
    /// Google Play Install Referrer.
    Android,
    /// Apple Ads through AdServices.
    Ios,
}

impl AttributionPlatform {
    /// The running platform, or `None` where no attribution source exists.
    pub fn current() -> Option<Self> {
        if cfg!(target_os = "android") {
            Some(Self::Android)
        } else if cfg!(target_os = "ios") {
            Some(Self::Ios)
        } else {
            None
        }
    }
}

/// Reads the raw Google Play install referrer (`utm_source=..&utm_campaign=..`).
///
/// Android only. `None` when the device has no Play Store or the store gave no referrer. Fails
/// while the Play Store service is unavailable or disconnected; ask again on a later launch.
pub async fn install_referrer() -> NativeResult<Option<String>> {
    module().call_async("installReferrer", &json!({})).await
}

/// Reads the raw Apple Ads attribution record (the JSON of Apple's AdServices Attribution API).
///
/// iOS 14.3 or later only. `None` when the platform does not support AdServices. The request is
/// retried up to three times, five seconds apart, while Apple has no record yet (HTTP 404). Other
/// failures (network, invalid token, server errors) fail; ask again on a later launch.
pub async fn apple_ads_attribution() -> NativeResult<Option<String>> {
    module().call_async("appleAdsAttribution", &json!({})).await
}

/// Reads and parses the attribution of this install on `platform`.
///
/// `Ok(None)` means the install has no campaign: organic, other stores, or (on iOS) ads other
/// than Apple Ads, which only App Store Connect can attribute.
pub async fn fetch_attribution(platform: AttributionPlatform) -> NativeResult<Option<Attribution>> {
    Ok(match platform {
        AttributionPlatform::Android => install_referrer()
            .await?
            .as_deref()
            .and_then(parse_install_referrer),
        AttributionPlatform::Ios => apple_ads_attribution()
            .await?
            .as_deref()
            .and_then(parse_apple_ads),
    })
}
