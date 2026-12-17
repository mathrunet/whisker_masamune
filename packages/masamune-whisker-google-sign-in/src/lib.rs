//! Sign in with Google (Firebase Auth `google.com` provider). Like the Flutter version, sign-in runs in a web screen.
//!
//! On iOS sign-in uses the Google Sign-In SDK (in an `ASWebAuthenticationSession` sheet) and signs
//! in to Firebase Auth with its tokens; results and the `cancelled` / `already-registered` errors are
//! the same as on Android. The client id comes from `GoogleService-Info.plist` (`CLIENT_ID`), and
//! the [`cng::MasamuneGoogleSignIn`] plugin must register its `REVERSED_CLIENT_ID` URL scheme. The
//! account picker is the SDK's own (Android passes `prompt=select_account`), and the error raised when
//! no view controller can present the screen is still `no activity`.
//!
//! Android opens the provider page in a browser. When no browser is installed or enabled, `sign_in`,
//! `link` and `reauthenticate` reject with `no-browser` ([`is_no_browser`]) without starting Firebase's
//! web flow, which would otherwise crash the app with `ActivityNotFoundException`. iOS never raises it.

pub mod cng;

mod adapter;

pub use adapter::{DEFAULT_SCOPES, GoogleSignInMasamuneAdapter};
use masamune_whisker_bridge::NativeModule;
pub use masamune_whisker_bridge::{NativeError, NativeResult};
use serde::Deserialize;
use serde_json::json;

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "GoogleSignIn")
}

/// Result of a sign-in.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleSignInResult {
    pub uid: Option<String>,
    #[serde(default)]
    pub is_new_user: bool,
}

/// Whether the user closed the screen.
pub fn is_cancelled(error: &NativeError) -> bool {
    error.0 == "cancelled"
}

/// Whether the screen could not open because the device has no enabled browser (Android only).
/// Ask the user to enable a browser such as Chrome and try again.
pub fn is_no_browser(error: &NativeError) -> bool {
    error.0 == "no-browser"
}

/// Whether linking failed because the account is already registered to another user.
pub fn is_already_registered(error: &NativeError) -> bool {
    error.0 == "already-registered"
}

/// Whether reauthentication failed because the Google account differs from the one linked to the user.
pub fn is_user_mismatch(error: &NativeError) -> bool {
    error.0 == "user-mismatch"
}

/// Signs in with Google and makes it the current Firebase Auth user (scopes:
/// [`GoogleSignInMasamuneAdapter::scopes`], email and profile by default).
pub async fn sign_in() -> NativeResult<GoogleSignInResult> {
    module()
        .call_async("signIn", &json!({ "scopes": adapter::scopes() }))
        .await
}

/// Links Google to the current user (e.g. anonymous). The uid and data are kept.
pub async fn link() -> NativeResult<GoogleSignInResult> {
    module()
        .call_async("link", &json!({ "scopes": adapter::scopes() }))
        .await
}

/// Signs the current user in to Google again so sensitive operations (such as deleting the
/// account) see a recent sign-in time. Rejects with `user-mismatch` for another Google account,
/// `cancelled` on cancel and `no user` without a user.
pub async fn reauthenticate() -> NativeResult<GoogleSignInResult> {
    module()
        .call_async("reauthenticate", &json!({ "scopes": adapter::scopes() }))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_browser_is_detected() {
        assert!(is_no_browser(&NativeError("no-browser".into())));
        assert!(!is_no_browser(&NativeError("cancelled".into())));
        assert!(!is_cancelled(&NativeError("no-browser".into())));
    }
}
