//! The tests of decide's commands: a person's commands.

use obeya_core::decide;

#[test]
fn commands() {
    assert_eq!(
        decide::commands::command_of("/define weekly: x"),
        Some(("define", "weekly: x"))
    );
    assert_eq!(decide::commands::command_of("/check"), Some(("check", "")));
    assert_eq!(decide::commands::command_of("no"), None);
    assert_eq!(decide::commands::command_of("/9"), None);
    assert_eq!(
        decide::commands::definition("weekly: Summarise the week"),
        Some(("weekly", "Summarise the week"))
    );
    assert_eq!(decide::commands::definition("Weekly: x"), None);
    assert!(decide::commands::is_command_name("weekly-2"));
    assert!(!decide::commands::is_command_name("new"));
    assert!(!decide::commands::is_command_name("2x"));
    assert!(decide::commands::is_command_name(&"a".repeat(32)));
    assert!(!decide::commands::is_command_name(&"a".repeat(33)));
}
