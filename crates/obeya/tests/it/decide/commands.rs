//! The tests of decide's commands: a person's commands.

use obeya::decide;

#[test]
fn commands() {
    assert_eq!(
        decide::command_of("/define weekly: x"),
        Some(("define", "weekly: x"))
    );
    assert_eq!(decide::command_of("/check"), Some(("check", "")));
    assert_eq!(decide::command_of("no"), None);
    assert_eq!(decide::command_of("/9"), None);
    assert_eq!(
        decide::definition("weekly: Summarise the week"),
        Some(("weekly", "Summarise the week"))
    );
    assert_eq!(decide::definition("Weekly: x"), None);
    assert!(decide::is_command_name("weekly-2"));
    assert!(!decide::is_command_name("new"));
    assert!(!decide::is_command_name("2x"));
}
