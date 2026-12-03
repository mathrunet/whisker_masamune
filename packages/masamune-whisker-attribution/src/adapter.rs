use std::cell::Cell;

use masamune_whisker_adapter::{AdapterError, MasamuneAdapter, StartFuture};
use whisker_local_store::WhiskerLocalStore;

use crate::{Attribution, AttributionPlatform, fetch_attribution};

/// Stored once the attribution was read (sent or not).
const DONE: &str = "done";
/// Prefix of the stored failure count (`failed:2`).
const FAILED: &str = "failed:";

/// Sends the install attribution to analytics once (Shinogi's ad attribution).
///
/// On the first launch [`MasamuneAdapter::start`] reads the campaign of the install (see
/// [`crate::fetch_attribution`]), sets the user property `user_property` to `ad:<campaign>` and
/// sends the event `event` with the parameters `source` and `campaign` through
/// `masamune-whisker-logger` (register `FirebaseLoggerAdapter` to reach Firebase Analytics / GA4).
/// Installs without a campaign send nothing. Either way the result is stored under `storage_key`
/// and later launches do nothing. Failures are retried on the next launches, up to `max_attempts`.
#[derive(Debug, Clone)]
pub struct AttributionMasamuneAdapter {
    /// User property holding `ad:<campaign>` (Shinogi's `attribution.ga4_user_property`).
    pub user_property: String,
    /// Event sent once with `source` and `campaign` (Shinogi's `attribution.ga4_event`).
    pub event: String,
    /// Local store key of the progress.
    pub storage_key: String,
    /// Launches that may try to read the attribution before giving up.
    pub max_attempts: u32,
    /// Attribution source. `None` uses the running platform and does nothing elsewhere.
    pub platform: Option<AttributionPlatform>,
}

impl Default for AttributionMasamuneAdapter {
    fn default() -> Self {
        Self {
            user_property: "shinogi_campaign".into(),
            event: "shinogi_attribution".into(),
            storage_key: "masamune.attribution".into(),
            max_attempts: 3,
            platform: None,
        }
    }
}

impl AttributionMasamuneAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the attribution unless already done, then sends it and stores the progress.
    pub async fn record(&self) -> AttributionOutcome {
        let Some(platform) = self.platform.or_else(AttributionPlatform::current) else {
            return AttributionOutcome::Unsupported;
        };
        if RUNNING.replace(true) {
            return AttributionOutcome::Skipped;
        }
        // Cleared even when the owner drops the work mid-way (activity recreation).
        let _running = RunningGuard;
        self.record_on(platform).await
    }

    async fn record_on(&self, platform: AttributionPlatform) -> AttributionOutcome {
        let failures = match WhiskerLocalStore::load(self.storage_key.clone()) {
            Ok(None) => 0,
            Ok(Some(state)) if state == DONE => return AttributionOutcome::Skipped,
            Ok(Some(state)) => state
                .strip_prefix(FAILED)
                .and_then(|count| count.parse::<u32>().ok())
                .unwrap_or(0),
            Err(error) => {
                // Without the progress a broken store would send on every launch.
                log::warn!("attribution progress unreadable: {error}");
                return AttributionOutcome::Skipped;
            }
        };
        let outcome = match fetch_attribution(platform).await {
            Ok(Some(attribution)) if attribution.fits() => {
                self.send(&attribution);
                AttributionOutcome::Sent(attribution)
            }
            Ok(Some(_)) => {
                log::warn!("attribution campaign longer than an analytics user property");
                AttributionOutcome::NotAttributed
            }
            Ok(None) => AttributionOutcome::NotAttributed,
            Err(error) => {
                log::warn!("attribution unavailable: {error}");
                let failures = failures + 1;
                if failures < self.max_attempts {
                    self.save(&format!("{FAILED}{failures}"));
                    return AttributionOutcome::Failed;
                }
                AttributionOutcome::GaveUp
            }
        };
        self.save(DONE);
        outcome
    }

    fn send(&self, attribution: &Attribution) {
        masamune_whisker_logger::set_user_property(&self.user_property, Some(&attribution.value()));
        masamune_whisker_logger::send_event(
            &self.event,
            [
                ("source", attribution.source.as_str()),
                ("campaign", attribution.campaign.as_str()),
            ],
        );
    }

    fn save(&self, state: &str) {
        if let Err(error) = WhiskerLocalStore::save(self.storage_key.clone(), state.to_owned()) {
            log::warn!("attribution progress save failed: {error}");
        }
    }
}

impl MasamuneAdapter for AttributionMasamuneAdapter {
    fn start(&self) -> Option<StartFuture> {
        self.platform.or_else(AttributionPlatform::current)?;
        let adapter = self.clone();
        Some(Box::pin(async move {
            adapter.record().await;
            Ok::<(), AdapterError>(())
        }))
    }
}

/// Result of [`AttributionMasamuneAdapter::record`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributionOutcome {
    /// The user property and the event were sent.
    Sent(Attribution),
    /// The install has no usable campaign; nothing was sent.
    NotAttributed,
    /// Already done, already running, or the progress could not be read.
    Skipped,
    /// Reading failed; a later launch tries again.
    Failed,
    /// Reading failed `max_attempts` times; later launches do nothing.
    GaveUp,
    /// No attribution source on this platform.
    Unsupported,
}

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

struct RunningGuard;

impl Drop for RunningGuard {
    fn drop(&mut self) {
        RUNNING.set(false);
    }
}
