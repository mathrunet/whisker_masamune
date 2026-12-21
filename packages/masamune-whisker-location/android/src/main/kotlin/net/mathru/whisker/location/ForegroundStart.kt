package net.mathru.whisker.location

/** Serializes start and stop requests on Android's main thread until foreground promotion. */
internal class ForegroundStart {
    private var pending = false
    private var wanted = false

    /** Returns true when a new startForegroundService call is required. */
    fun requestStart(): Boolean {
        wanted = true
        if (pending) return false
        pending = true
        return true
    }

    /** Returns true when it is safe to stop the service immediately. */
    fun requestStop(): Boolean {
        wanted = false
        return !pending
    }

    /** Returns true when the promoted service is still wanted. */
    fun completeStart(success: Boolean): Boolean {
        pending = false
        if (!success) wanted = false
        return wanted
    }
}
