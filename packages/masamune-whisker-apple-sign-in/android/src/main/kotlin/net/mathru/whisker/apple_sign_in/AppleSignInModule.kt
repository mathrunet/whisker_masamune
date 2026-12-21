// Sign in with Apple. Android has no OS-level support, so this signs in with Firebase Auth's OAuthProvider (web screen).
// Linking to an anonymous user (link) and reauthentication before deleting an account use the same screen.

package net.mathru.whisker.apple_sign_in

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import com.google.android.gms.tasks.Task
import com.google.firebase.FirebaseNetworkException
import com.google.firebase.auth.AuthResult
import com.google.firebase.auth.FirebaseAuth
import com.google.firebase.auth.FirebaseAuthException
import com.google.firebase.auth.FirebaseAuthUserCollisionException
import com.google.firebase.auth.FirebaseAuthWebException
import com.google.firebase.auth.OAuthCredential
import com.google.firebase.auth.OAuthProvider
import rs.whisker.runtime.Module
import rs.whisker.runtime.ModuleDefinition
import rs.whisker.runtime.WhiskerModule

@WhiskerModule
class AppleSignInModule : Module() {
    override fun definition() = ModuleDefinition {
        Name("AppleSignIn")

        // signIn({ scopes? }) -> { uid, isNewUser } / rejects with "cancelled" on cancel
        AsyncFunction("signIn") { args, promise ->
            val activity: Activity? = appContext.currentActivity
            if (activity == null) {
                Bridge.reject(promise, "no activity")
                return@AsyncFunction
            }
            val auth = FirebaseAuth.getInstance()
            val pending = auth.pendingAuthResult
            if (pending != null) {
                complete(pending, promise)
                return@AsyncFunction
            }
            if (!hasBrowser(activity)) {
                Bridge.reject(promise, "no-browser")
                return@AsyncFunction
            }
            complete(auth.startActivityForSignInWithProvider(activity, provider(Bridge.args(args))), promise)
        }

        // link({ scopes? }) -> { uid, isNewUser } — links Apple to the current user.
        // Rejects with "already-registered" if the account belongs to another user, or "cancelled" on cancel.
        AsyncFunction("link") { args, promise ->
            val activity: Activity? = appContext.currentActivity
            val user = FirebaseAuth.getInstance().currentUser
            if (activity == null || user == null) {
                Bridge.reject(promise, if (activity == null) "no activity" else "no user")
                return@AsyncFunction
            }
            if (!hasBrowser(activity)) {
                Bridge.reject(promise, "no-browser")
                return@AsyncFunction
            }
            complete(user.startActivityForLinkWithProvider(activity, provider(Bridge.args(args))), promise)
        }

        // reauthenticate({ scopes? }) -> { uid, token, tokenType: "ACCESS_TOKEN" } — signs the current user in to
        // Apple again and returns the Apple access token to revoke. Rejects with "user-mismatch" for another
        // Apple ID, "cancelled" on cancel or "no user".
        AsyncFunction("reauthenticate") { args, promise ->
            val activity: Activity? = appContext.currentActivity
            val user = FirebaseAuth.getInstance().currentUser
            if (activity == null || user == null) {
                Bridge.reject(promise, if (activity == null) "no activity" else "no user")
                return@AsyncFunction
            }
            if (!hasBrowser(activity)) {
                Bridge.reject(promise, "no-browser")
                return@AsyncFunction
            }
            user.startActivityForReauthenticateWithProvider(activity, provider(Bridge.args(args)))
                .addOnSuccessListener { result ->
                    val token = (result.credential as? OAuthCredential)?.accessToken
                    Bridge.resolve(
                        promise,
                        mapOf(
                            "uid" to result.user?.uid,
                            "token" to token,
                            "tokenType" to if (token == null) null else "ACCESS_TOKEN",
                        ),
                    )
                }.addOnFailureListener { error ->
                    if (error is FirebaseAuthException && error.errorCode == "ERROR_USER_MISMATCH") {
                        Bridge.reject(promise, "user-mismatch")
                    } else {
                        fail(error, promise)
                    }
                }
        }
    }

    // Firebase's web flow opens the provider page in a browser (Custom Tabs or the default browser).
    // GenericIdpActivity crashes the process with ActivityNotFoundException when no browser is installed
    // or enabled, so check first and reject with "no-browser" instead.
    private fun hasBrowser(activity: Activity): Boolean =
        Intent(Intent.ACTION_VIEW, Uri.parse("https://"))
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .resolveActivity(activity.packageManager) != null

    private fun provider(args: org.json.JSONObject): OAuthProvider {
        val scopesJson = args.optJSONArray("scopes")
        val scopes = if (scopesJson == null) listOf("email", "name") else (0 until scopesJson.length()).map { scopesJson.getString(it) }
        return OAuthProvider.newBuilder("apple.com").setScopes(scopes).build()
    }

    private fun complete(task: Task<AuthResult>, promise: rs.whisker.runtime.WhiskerPromise) {
        task.addOnSuccessListener { result ->
            Bridge.resolve(
                promise,
                mapOf(
                    "uid" to result.user?.uid,
                    "isNewUser" to (result.additionalUserInfo?.isNewUser ?: false),
                ),
            )
        }.addOnFailureListener { error -> fail(error, promise) }
    }

    private fun fail(error: Exception, promise: rs.whisker.runtime.WhiskerPromise) {
        val message = error.message ?: ""
        when {
            error is FirebaseAuthUserCollisionException -> Bridge.reject(promise, "already-registered")
            message.contains("canceled", ignoreCase = true) || message.contains("cancelled", ignoreCase = true) ->
                Bridge.reject(promise, "cancelled")
            error is ActivityNotFoundException -> Bridge.reject(promise, "no-browser")
            error is FirebaseNetworkException -> Bridge.reject(promise, "network-request-failed")
            // Use the SDK code even when the message is localized or absent.
            error is FirebaseAuthWebException -> Bridge.reject(
                promise,
                if (error.errorCode == "ERROR_WEB_CONTEXT_CANCELED") "cancelled" else error.errorCode,
            )
            else -> Bridge.reject(promise, error)
        }
    }
}
