package net.mathru.whisker.location

/** Exercises the main-thread state transitions without Android framework dependencies. */
fun main() {
    val cancelled = ForegroundStart()
    check(cancelled.requestStart())
    // Stopping before onStartCommand must wait until startForeground has been called.
    check(!cancelled.requestStop())
    check(!cancelled.completeStart(true))
    check(cancelled.requestStop())
    check(cancelled.requestStart())
    check(cancelled.completeStart(true))
    check(cancelled.requestStop())

    val replaced = ForegroundStart()
    check(replaced.requestStart())
    check(!replaced.requestStop())
    // A replacement watcher reuses the pending start instead of starting a second service.
    check(!replaced.requestStart())
    check(replaced.completeStart(true))
    check(replaced.requestStart())
    check(!replaced.requestStart())
    check(replaced.completeStart(true))
    check(replaced.requestStop())

    val rejected = ForegroundStart()
    check(rejected.requestStart())
    // Android refused a start or its promotion. The next watcher must be able to retry.
    check(!rejected.completeStart(false))
    check(rejected.requestStop())
    check(rejected.requestStart())
    check(!rejected.requestStop())
    check(!rejected.completeStart(false))
    check(rejected.requestStart())
    check(rejected.completeStart(true))
    println("ForegroundStart: all regression checks passed")
}
