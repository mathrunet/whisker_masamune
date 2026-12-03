// Install attribution on Android (Google Play Install Referrer).

package net.mathru.whisker.attribution

import com.android.installreferrer.api.InstallReferrerClient
import com.android.installreferrer.api.InstallReferrerStateListener
import java.util.concurrent.atomic.AtomicBoolean
import rs.whisker.runtime.Module
import rs.whisker.runtime.ModuleDefinition
import rs.whisker.runtime.WhiskerModule

@WhiskerModule
class AttributionModule : Module() {
    override fun definition() = ModuleDefinition {
        Name("Attribution")

        // installReferrer() -> the raw referrer string, or null without a Play Store referrer
        AsyncFunction("installReferrer") { _, promise ->
            val context = appContext.currentActivity?.applicationContext
            if (context == null) {
                Bridge.reject(promise, "no activity")
                return@AsyncFunction
            }
            val client = InstallReferrerClient.newBuilder(context).build()
            val settled = AtomicBoolean(false)
            fun finish(block: () -> Unit) {
                if (!settled.compareAndSet(false, true)) return
                block()
                runCatching { client.endConnection() }
            }
            try {
                client.startConnection(object : InstallReferrerStateListener {
                    override fun onInstallReferrerSetupFinished(responseCode: Int) {
                        when (responseCode) {
                            InstallReferrerClient.InstallReferrerResponse.OK -> finish {
                                try {
                                    val referrer = client.installReferrer.installReferrer
                                    Bridge.resolve(promise, referrer?.takeIf { it.isNotBlank() })
                                } catch (error: Exception) {
                                    Bridge.reject(promise, error)
                                }
                            }
                            // No Play Store (or an old one): there will never be a referrer.
                            InstallReferrerClient.InstallReferrerResponse.FEATURE_NOT_SUPPORTED ->
                                finish { Bridge.resolve(promise, null) }
                            else -> finish { Bridge.reject(promise, "install referrer unavailable: $responseCode") }
                        }
                    }

                    override fun onInstallReferrerServiceDisconnected() {
                        finish { Bridge.reject(promise, "install referrer service disconnected") }
                    }
                })
            } catch (error: Exception) {
                finish { Bridge.reject(promise, error) }
            }
        }

        AsyncFunction("appleAdsAttribution") { _, promise ->
            Bridge.resolve(promise, null)
        }
    }
}
