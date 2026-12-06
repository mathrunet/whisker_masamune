//! Hiding the debugger for the rest of the launch.

use masamune_whisker_ai_debugger::{hide_for_launch, is_hidden_for_launch};

#[test]
fn hide_lasts_for_the_rest_of_the_launch() {
    assert!(!is_hidden_for_launch());
    hide_for_launch();
    assert!(is_hidden_for_launch());
    // Hiding again keeps it hidden; only a restart (a new process) shows it again.
    hide_for_launch();
    assert!(is_hidden_for_launch());
}
