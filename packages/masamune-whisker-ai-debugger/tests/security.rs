//! Profile and flavor security boundary, including a caller using the exported macro.
use std::rc::Rc;

use futures_util::future::LocalBoxFuture;
use masamune_whisker_ai_debugger::{
    AiDebugController, AiDebugError, AiDebugSettings, AiDebugSettingsStore, AiDebugTransport,
    AiDebuggerConfig, ai_debugger_config,
};
use masamune_whisker_logger::Flavor;
use serde_json::{Map, Value};

struct ForbiddenIo;
impl AiDebugTransport for ForbiddenIo {
    fn post(
        &self,
        _: String,
        _: Vec<(String, String)>,
        _: Value,
    ) -> LocalBoxFuture<'static, Result<Map<String, Value>, AiDebugError>> {
        panic!("disabled debugger must not send requests")
    }
}
impl AiDebugSettingsStore for ForbiddenIo {
    fn load(&self, _: &str) -> Result<Option<String>, String> {
        panic!("disabled settings read")
    }
    fn save(&self, _: &str, _: &str) -> Result<(), String> {
        panic!("disabled settings write")
    }
}

#[test]
fn requires_both_debug_profile_and_explicit_dev_or_test_flavor() {
    assert!(!ai_debugger_config!(Flavor::Prod).enabled());
    assert!(!ai_debugger_config!(Flavor::from_env(None).unwrap()).enabled());
    // The macro reads the values only when the app crate opts in with the cfg; this test crate
    // does not, so even a debug dev build stays disabled.
    assert!(!ai_debugger_config!(Flavor::Dev).enabled());
    assert!(!ai_debugger_config!(Flavor::Test).enabled());
    assert_eq!(
        AiDebuggerConfig::from_values(Flavor::Dev, None, None, None, None).enabled(),
        cfg!(debug_assertions)
    );
    assert_eq!(
        AiDebuggerConfig::from_values(Flavor::Test, None, None, None, None).enabled(),
        cfg!(debug_assertions)
    );
    assert!(!AiDebuggerConfig::from_values(Flavor::Prod, None, None, None, None).enabled());
}

#[tokio::test]
async fn disabled_controller_does_not_start_tasks_or_access_io() {
    for flavor in [Flavor::Prod, Flavor::Dev, Flavor::Test] {
        if cfg!(debug_assertions) && flavor != Flavor::Prod {
            continue;
        }
        let controller = AiDebugController::new(
            AiDebuggerConfig::from_values(
                flavor,
                Some("p"),
                Some("https://unused.test"),
                Some("key"),
                Some("u:p"),
            )
            .transport(ForbiddenIo)
            .settings_store(ForbiddenIo),
        )
        .unwrap();
        assert!(!controller.enabled());
        controller.attach(Rc::new(|_| panic!("disabled task spawn")));
        controller.settings();
        controller
            .update_settings(AiDebugSettings::default())
            .unwrap();
        controller.register().await.unwrap();
        controller.resume().await.unwrap();
        controller.heartbeat().await.unwrap();
        controller.report_error("error", "stack").await;
        controller.add_log("message", Value::Null, "error");
        controller.flush_logs().await;
        controller.end().await;
        assert_eq!(controller.pending_logs(), 0);
    }
}

#[test]
fn hosted_mode_is_enabled_in_any_build_profile() {
    let config = AiDebuggerConfig::hosted(
        "https://samurai.test",
        "Users-me-site",
        "web-run-1",
        "wdt_0123abcd",
    );
    // Enabled in both debug and release test builds: hosted mode is an explicit runtime opt-in.
    assert!(config.is_hosted());
    assert!(config.enabled());
    let controller = AiDebugController::new(config).unwrap();
    assert!(controller.enabled());
    assert_eq!(controller.run_id(), "web-run-1");

    // Non-hosted configurations keep the profile and flavor boundary.
    assert!(!AiDebuggerConfig::new(Flavor::Prod).is_hosted());
    assert!(!AiDebuggerConfig::new(Flavor::Prod).enabled());
    assert!(!ai_debugger_config!(Flavor::Prod).is_hosted());
    assert_eq!(
        AiDebuggerConfig::new(Flavor::Dev).enabled(),
        cfg!(debug_assertions)
    );
}
