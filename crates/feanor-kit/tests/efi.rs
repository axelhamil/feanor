use feanor_kit::os::efi::{SecureBoot, secure_boot};
use feanor_testkit::FakeMachine;

#[test]
fn a_machine_without_the_efi_directory_has_no_uefi() {
    let firmware = FakeMachine::new()
        .efi_variable("SecureBoot", 1)
        .without("/sys/firmware/efi");

    assert_eq!(secure_boot(&firmware), SecureBoot::NoUefi);
}

#[test]
fn setup_mode_wins_over_the_secure_boot_variable() {
    let firmware = FakeMachine::new()
        .efi_variable("SetupMode", 1)
        .efi_variable("SecureBoot", 1);

    assert_eq!(secure_boot(&firmware), SecureBoot::SetupMode);
}

#[test]
fn secure_boot_set_in_user_mode_is_enforced() {
    let firmware = FakeMachine::new()
        .efi_variable("SetupMode", 0)
        .efi_variable("SecureBoot", 1);

    assert_eq!(secure_boot(&firmware), SecureBoot::Enforced);
}

#[test]
fn secure_boot_cleared_or_unreadable_is_disabled() {
    let cleared = FakeMachine::new()
        .efi_variable("SetupMode", 0)
        .efi_variable("SecureBoot", 0);
    let truncated = FakeMachine::new().efi_variable("SetupMode", 0);

    assert_eq!(secure_boot(&cleared), SecureBoot::Disabled);
    assert_eq!(secure_boot(&truncated), SecureBoot::Disabled);
}
