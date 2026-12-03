use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

use masamune_whisker_adapter::MasamuneAdapters;
use masamune_whisker_attribution::{
    Attribution, AttributionMasamuneAdapter, AttributionOutcome, AttributionPlatform,
};
use masamune_whisker_logger::{Flavor, LogEvent, LogValue, LoggerAdapter, LoggerConfig};
use whisker::runtime::module::{ModuleHost, with_module_host};
use whisker::runtime::{RuntimeContext, RuntimeWakeHandle};
use whisker::{Owner, WhiskerValue, spawn_local};

/// What the analytics backend received, in order.
#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<String>>>);

impl LoggerAdapter for Recorder {
    fn record(&self, _: &log::Record<'_>) {}

    fn send(&self, event: &LogEvent) {
        let params: Vec<String> = event
            .params()
            .iter()
            .map(|(key, value)| match value {
                LogValue::String(value) => format!("{key}={value}"),
                other => format!("{key}={other}"),
            })
            .collect();
        self.0
            .lock()
            .unwrap()
            .push(format!("event {} {}", event.name(), params.join(",")));
    }

    fn set_user_property(&self, name: &str, value: Option<&str>) {
        self.0
            .lock()
            .unwrap()
            .push(format!("property {name}={}", value.unwrap_or("-")));
    }
}

/// The logger is global, so the tests run one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

/// A device: the persisted local store and the native answer of the attribution methods
/// (`Ok(json)` resolves `{"value": json}`, `Err` rejects).
struct Device {
    store: Rc<RefCell<HashMap<String, String>>>,
    answer: Result<&'static str, &'static str>,
    calls: Rc<RefCell<Vec<String>>>,
}

impl Device {
    fn new(answer: Result<&'static str, &'static str>) -> Self {
        Self {
            store: Rc::default(),
            answer,
            calls: Rc::default(),
        }
    }

    /// Launches the app once, calling [`AttributionMasamuneAdapter::record`], and returns what
    /// analytics received and the outcome.
    fn launch(
        &self,
        adapter: AttributionMasamuneAdapter,
    ) -> (Vec<String>, Option<AttributionOutcome>) {
        self.run(adapter, false)
    }

    /// Launches the app once with `adapter` installed, so that its `start()` does the work.
    fn launch_installed(&self, adapter: AttributionMasamuneAdapter) -> Vec<String> {
        self.run(adapter, true).0
    }

    fn run(
        &self,
        adapter: AttributionMasamuneAdapter,
        installed: bool,
    ) -> (Vec<String>, Option<AttributionOutcome>) {
        let recorder = Recorder::default();
        LoggerConfig::new(Flavor::Test)
            .adapter(recorder.clone())
            .init()
            .unwrap();
        let store = self.store.clone();
        let calls = self.calls.clone();
        let answer = self.answer;
        let host = ModuleHost::new(
            move |_, method, args, _, result| {
                let text = |index: usize| match args.get(index) {
                    Some(WhiskerValue::String(text)) => text.clone(),
                    _ => String::new(),
                };
                match method {
                    "load" => result(
                        store
                            .borrow()
                            .get(&text(0))
                            .cloned()
                            .map_or(WhiskerValue::Null, WhiskerValue::String),
                    ),
                    "save" => {
                        store.borrow_mut().insert(text(0), text(1));
                        result(WhiskerValue::Bool(true));
                    }
                    _ => {
                        calls.borrow_mut().push(method.to_owned());
                        result(match answer {
                            Ok(value) => WhiskerValue::String(format!(r#"{{"value":{value}}}"#)),
                            Err(message) => WhiskerValue::Error(message.to_owned()),
                        });
                    }
                }
                true
            },
            |_, _, _| {},
        );
        let outcome = Rc::new(RefCell::new(None));
        let recorded = outcome.clone();
        let runtime = RuntimeContext::new(RuntimeWakeHandle::new(|| {}));
        runtime.enter(|| {
            with_module_host(&host, || {
                let root = Owner::new(None);
                root.with(|| {
                    if installed {
                        MasamuneAdapters::new().adapter(adapter).install();
                    } else {
                        spawn_local(async move {
                            *recorded.borrow_mut() = Some(adapter.record().await);
                        });
                    }
                });
                whisker::run_until_stalled();
                root.dispose();
            })
        });
        runtime.shutdown();
        let received = recorder.0.lock().unwrap().clone();
        (received, outcome.take())
    }
}

fn on(platform: AttributionPlatform) -> AttributionMasamuneAdapter {
    AttributionMasamuneAdapter {
        platform: Some(platform),
        ..AttributionMasamuneAdapter::new()
    }
}

#[test]
fn sends_an_android_campaign_once() {
    let _serial = serial();
    let device = Device::new(Ok(
        r#""utm_source=google_ads&utm_medium=paid&utm_campaign=P-12""#,
    ));
    let received = device.launch_installed(on(AttributionPlatform::Android));
    assert_eq!(
        received,
        [
            "property shinogi_campaign=ad:P-12",
            "event shinogi_attribution source=google_ads,campaign=P-12",
        ]
    );
    assert_eq!(*device.calls.borrow(), ["installReferrer"]);

    let received = device.launch_installed(on(AttributionPlatform::Android));
    assert!(received.is_empty());
    assert_eq!(*device.calls.borrow(), ["installReferrer"]);

    let (_, outcome) = device.launch(on(AttributionPlatform::Android));
    assert_eq!(outcome, Some(AttributionOutcome::Skipped));
}

#[test]
fn sends_an_apple_ads_campaign_with_custom_names() {
    let _serial = serial();
    let device = Device::new(Ok(r#""{\"attribution\":true,\"campaignId\":1234567890}""#));
    let adapter = AttributionMasamuneAdapter {
        user_property: "campaign".into(),
        event: "install_attribution".into(),
        ..on(AttributionPlatform::Ios)
    };
    let (received, _) = device.launch(adapter);
    assert_eq!(
        received,
        [
            "property campaign=ad:1234567890",
            "event install_attribution source=apple_ads,campaign=1234567890",
        ]
    );
    assert_eq!(*device.calls.borrow(), ["appleAdsAttribution"]);
}

#[test]
fn sends_nothing_for_organic_installs() {
    let _serial = serial();
    let device = Device::new(Ok(r#""utm_source=google-play&utm_medium=organic""#));
    let (received, _) = device.launch(on(AttributionPlatform::Android));
    assert!(received.is_empty());
    assert_eq!(device.store.borrow()["masamune.attribution"], "done");

    let device = Device::new(Ok("null"));
    let (received, _) = device.launch(on(AttributionPlatform::Ios));
    assert!(received.is_empty());
    assert_eq!(device.store.borrow()["masamune.attribution"], "done");
}

#[test]
fn retries_failures_on_later_launches_then_gives_up() {
    let _serial = serial();
    let device = Device::new(Err("install referrer unavailable: 1"));
    let adapter = AttributionMasamuneAdapter {
        max_attempts: 2,
        ..on(AttributionPlatform::Android)
    };
    let (received, _) = device.launch(adapter.clone());
    assert!(received.is_empty());
    assert_eq!(device.store.borrow()["masamune.attribution"], "failed:1");

    let (received, _) = device.launch(adapter.clone());
    assert!(received.is_empty());
    assert_eq!(device.store.borrow()["masamune.attribution"], "done");

    let (_, outcome) = device.launch(adapter);
    assert_eq!(outcome, Some(AttributionOutcome::Skipped));
    assert_eq!(device.calls.borrow().len(), 2);
}

#[test]
fn a_failure_then_success_sends_the_campaign() {
    let _serial = serial();
    let mut device = Device::new(Err("install referrer service disconnected"));
    let _ = device.launch(on(AttributionPlatform::Android));
    device.answer = Ok(r#""utm_source=meta_ads&utm_campaign=P-3""#);
    let (received, _) = device.launch(on(AttributionPlatform::Android));
    assert_eq!(
        received,
        [
            "property shinogi_campaign=ad:P-3",
            "event shinogi_attribution source=meta_ads,campaign=P-3",
        ]
    );
}

#[test]
fn record_reports_the_outcome() {
    let _serial = serial();
    let device = Device::new(Ok(r#""utm_source=x_ads&utm_campaign=P-9""#));
    let (_, outcome) = device.launch(on(AttributionPlatform::Android));
    assert_eq!(
        outcome,
        Some(AttributionOutcome::Sent(Attribution {
            source: "x_ads".into(),
            campaign: "P-9".into(),
        }))
    );
    let device = Device::new(Ok(
        r#""utm_campaign=a-campaign-name-longer-than-thirty-three""#,
    ));
    let (received, outcome) = device.launch(on(AttributionPlatform::Android));
    assert!(received.is_empty());
    assert_eq!(outcome, Some(AttributionOutcome::NotAttributed));
}

#[test]
fn does_nothing_without_an_attribution_source() {
    let _serial = serial();
    if AttributionPlatform::current().is_some() {
        return;
    }
    let device = Device::new(Ok("null"));
    let (received, outcome) = device.launch(AttributionMasamuneAdapter::new());
    assert!(received.is_empty());
    assert_eq!(outcome, Some(AttributionOutcome::Unsupported));
    assert!(device.calls.borrow().is_empty());
}
