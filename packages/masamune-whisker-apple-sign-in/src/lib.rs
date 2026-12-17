//! Sign in with Apple (Firebase Auth `apple.com` provider).
//!
//! Android uses Firebase Auth's web flow. iOS uses the native Sign in with Apple sheet
//! (AuthenticationServices, with a SHA-256 nonce) and signs in to Firebase Auth with the Apple ID
//! token, so the result and the `cancelled` / `already-registered` errors are the same. On iOS add
//! the [`cng::MasamuneAppleSignIn`] plugin to whisker.rs for the entitlement; the error raised when
//! no window can present the sheet is still `no activity`.
//!
//! Before deleting an account, [`reauthenticate`] signs the current user in to Apple again and
//! returns the Apple token Firebase Auth revokes with `accounts:revokeToken` (Apple requires the
//! revocation, and Firebase does not keep the user's Apple tokens).
//!
//! Android opens the provider page in a browser. When no browser is installed or enabled, `sign_in`,
//! `link` and `reauthenticate` reject with `no-browser` ([`is_no_browser`]) without starting Firebase's
//! web flow, which would otherwise crash the app with `ActivityNotFoundException`. iOS never raises it.

pub mod cng;

mod adapter;

pub use adapter::{AppleSignInMasamuneAdapter, DEFAULT_SCOPES};
use masamune_whisker_bridge::NativeModule;
pub use masamune_whisker_bridge::{NativeError, NativeResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "AppleSignIn")
}

/// Result of a sign-in.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppleSignInResult {
    pub uid: Option<String>,
    #[serde(default)]
    pub is_new_user: bool,
}

/// Kind of the Apple token returned by [`reauthenticate`], named like the `tokenType` of
/// Identity Toolkit's `accounts:revokeToken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppleTokenType {
    /// Authorization code of the native sheet (iOS).
    Code,
    /// Apple OAuth access token of Firebase's web flow (Android).
    AccessToken,
}

impl AppleTokenType {
    /// The `tokenType` value of `accounts:revokeToken`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Code => "CODE",
            Self::AccessToken => "ACCESS_TOKEN",
        }
    }
}

/// Result of [`reauthenticate`].
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppleReauthResult {
    pub uid: Option<String>,
    /// Apple token to revoke. `None` when Apple returned none.
    pub token: Option<String>,
    pub token_type: Option<AppleTokenType>,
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

/// Whether reauthentication failed because the Apple ID differs from the one linked to the user.
pub fn is_user_mismatch(error: &NativeError) -> bool {
    error.0 == "user-mismatch"
}

/// Signs in with Apple and makes it the current Firebase Auth user (scopes:
/// [`AppleSignInMasamuneAdapter::scopes`], email and name by default).
pub async fn sign_in() -> NativeResult<AppleSignInResult> {
    module()
        .call_async("signIn", &json!({ "scopes": adapter::scopes() }))
        .await
}

/// Links Apple to the current user (e.g. anonymous). The uid and data are kept.
pub async fn link() -> NativeResult<AppleSignInResult> {
    module()
        .call_async("link", &json!({ "scopes": adapter::scopes() }))
        .await
}

/// Signs the current user in to Apple again (rejects with `user-mismatch` for another Apple ID,
/// `cancelled` on cancel and `no user` without a user) and returns the token to revoke before
/// the account is deleted. iOS returns the authorization code of the sheet ([`AppleTokenType::Code`]),
/// Android the access token of Firebase's web flow ([`AppleTokenType::AccessToken`]).
///
/// Revoke it on a server with `POST https://identitytoolkit.googleapis.com/v2/accounts:revokeToken`
/// (`providerId: "apple.com"`, `tokenType`, `token` and the user's fresh ID token) so the deletion
/// does not rely on what the app reports. It needs the Services ID and the OAuth code flow settings
/// of the Apple provider in Firebase.
pub async fn reauthenticate() -> NativeResult<AppleReauthResult> {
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
