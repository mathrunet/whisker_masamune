# masamune-whisker-attribution

Install attribution for Whisker apps. On the first launch it reads which campaign the install
came from and sends it once to analytics through
[`masamune-whisker-logger`](../masamune-whisker-logger/README.md). Android and iOS only.

| Platform | Source | `source` / `campaign` |
|---|---|---|
| Android | Google Play Install Referrer (`utm_source`, `utm_campaign`) | `utm_source` / `utm_campaign` |
| iOS 14.3+ | Apple Ads through AdServices (Attribution API) | `apple_ads` / Apple Ads campaign ID |

```rust,ignore
use masamune_whisker_adapter::MasamuneAdapters;
use masamune_whisker_attribution::AttributionMasamuneAdapter;
use masamune_whisker_logger::{ConsoleLoggerAdapter, Flavor, LoggerConfig};
use masamune_whisker_logger_firebase::FirebaseLoggerAdapter;

fn prepare(flavor: Flavor) -> Result<(), Box<dyn std::error::Error>> {
    LoggerConfig::new(flavor)
        .adapter(ConsoleLoggerAdapter::new())
        .adapter(FirebaseLoggerAdapter::new()?)
        .init()?;
    MasamuneAdapters::new()
        .adapter(AttributionMasamuneAdapter::new())
        .install();
    Ok(())
}
```

When the install has a campaign, the adapter:

1. sets the user property `shinogi_campaign` to `ad:<campaign>`;
2. sends the event `shinogi_attribution` with the parameters `source` and `campaign`.

It sends nothing when there is no campaign: organic installs, other stores, a campaign longer
than an Analytics user property allows (36 characters including `ad:`), or, on iOS, ads other
than Apple Ads. The result is stored in the local store (`storage_key`), so later launches do
nothing. If reading fails (for example the Play Store service is unavailable or the network is
down), a later launch tries again, at most `max_attempts` times (default 3).

| Field | Default | Meaning |
|---|---|---|
| `user_property` | `shinogi_campaign` | User property that holds `ad:<campaign>` |
| `event` | `shinogi_attribution` | Event sent once with `source` and `campaign` |
| `storage_key` | `masamune.attribution` | Local store key of the progress |
| `max_attempts` | `3` | Launches that may try before giving up |
| `platform` | `None` (running platform) | Attribution source to read |

The defaults match the ad attribution of Shinogi (`growth.ads.attribution.ga4_user_property` and
`ga4_event`). The functions `install_referrer`, `apple_ads_attribution` and `fetch_attribution`
return the raw or parsed values without sending anything.

## Setup

- Register the user property as a user-scoped custom dimension in GA4 before the first campaign
  runs. GA4 does not report a user property for data collected before the dimension existed.
- Tag store links with the campaign:
  - Google Play: `&referrer=utm_source%3D<media>%26utm_medium%3Dpaid%26utm_campaign%3D<id>`.
  - App Store: `?pt=<provider token>&ct=<id>`. `ct` is reported only in App Store Connect App
    Analytics, and apps cannot read it.
- Android adds `com.android.installreferrer:installreferrer`, whose manifest declares the
  install referrer permission. iOS uses the AdServices system framework. It needs neither App
  Tracking Transparency nor an Info.plist entry.
- Declare the attribution data in the store privacy forms (Google Play Data safety, App Store
  App Privacy) together with the analytics data that the app already sends.
