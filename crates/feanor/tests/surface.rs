#![allow(clippy::disallowed_methods)]

use feanor_testkit::sandbox::surface;

fn feanor(args: &[&str], envs: &[(&str, &str)]) -> String {
    surface(env!("CARGO_BIN_EXE_feanor"), args, envs)
}

#[test]
fn surface_feanor_no_arguments() {
    insta::assert_snapshot!(feanor(&[], &[]));
}

#[test]
fn surface_feanor_help_flag() {
    insta::assert_snapshot!(feanor(&["--help"], &[]));
}

#[test]
fn surface_feanor_help_subcommand() {
    insta::assert_snapshot!(feanor(&["help"], &[]));
}

#[test]
fn surface_feanor_version() {
    insta::assert_snapshot!(feanor(&["--version"], &[]));
}

#[test]
fn surface_feanor_doctor_all_with_history() {
    insta::assert_snapshot!(feanor(&["doctor", "--all", "--history"], &[]));
}

#[test]
fn surface_feanor_enroll_without_method() {
    insta::assert_snapshot!(feanor(&["enroll"], &[]));
}

#[test]
fn surface_feanor_dual_boot_without_action() {
    insta::assert_snapshot!(feanor(&["dual-boot"], &[]));
}

#[test]
fn surface_feanor_dual_boot_unknown_action() {
    insta::assert_snapshot!(feanor(&["dual-boot", "bogus"], &[]));
}

#[test]
fn surface_feanor_dual_boot_install_beside_windows_without_arguments() {
    insta::assert_snapshot!(feanor(&["dual-boot", "install-beside-windows"], &[]));
}

#[test]
fn surface_feanor_upstream_two_starters() {
    insta::assert_snapshot!(feanor(&["upstream", "a", "b"], &[]));
}

#[test]
fn surface_feanor_upstream_help() {
    insta::assert_snapshot!(feanor(&["upstream", "--help"], &[]));
}

#[test]
fn surface_feanor_init_help() {
    insta::assert_snapshot!(feanor(&["init", "--help"], &[]));
}

#[test]
fn surface_feanor_init_unknown_flag() {
    insta::assert_snapshot!(feanor(&["init", "--bogus"], &[]));
}

#[test]
fn surface_feanor_agent_without_config() {
    insta::assert_snapshot!(feanor(&["agent"], &[]));
}

#[test]
fn surface_feanor_update_without_flake() {
    insta::assert_snapshot!(feanor(&["update"], &[]));
}

#[test]
fn surface_feanor_auto_upgrade_without_config() {
    insta::assert_snapshot!(feanor(&["auto-upgrade"], &[]));
}

#[test]
fn surface_feanor_doctor_missing_config_file() {
    insta::assert_snapshot!(feanor(
        &["doctor"],
        &[("FEANOR_DOCTOR_CONFIG", "{TMP}/missing.json")]
    ));
}

#[test]
fn surface_feanor_unknown_command() {
    insta::assert_snapshot!(feanor(&["nothere"], &[]));
}

#[test]
fn surface_feanor_setup_outside_the_guided_iso() {
    insta::assert_snapshot!(feanor(&["setup"], &[]));
}
