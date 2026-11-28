//! Data of the test flavor (Kiwame's Maestro runs).
//!
//! `apply` runs from the app's preparation only when `KIWAME_SAMPLE_FLAVOR` is `test`, so every
//! launch starts from the same state. dev and prod builds never read it. Add only the data the
//! use case preconditions require.

/// Counter value at every test launch.
pub const INITIAL_COUNT: u32 = 0;

/// Resets the runtime backends to the initial data. Does nothing outside the test flavor.
pub fn apply() {
    if !crate::config::uses_runtime_adapters() {
        return;
    }
    seed();
}

/// Writes the initial data into the runtime backends.
pub(crate) fn seed() {
    crate::backend::set_runtime_count(INITIAL_COUNT);
}
