#![allow(clippy::disallowed_methods)]

use feanor_testkit::sandbox::surface;

fn feanor_ci(args: &[&str]) -> String {
    surface(env!("CARGO_BIN_EXE_feanor-ci"), args, &[])
}

#[test]
fn surface_feanor_ci_no_arguments() {
    insta::assert_snapshot!(feanor_ci(&[]));
}

#[test]
fn surface_feanor_ci_help() {
    insta::assert_snapshot!(feanor_ci(&["--help"]));
}

#[test]
fn surface_feanor_ci_plan_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["plan"]));
}

#[test]
fn surface_feanor_ci_plan_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["plan", "push", "extra"]));
}

#[test]
fn surface_feanor_ci_build_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["build"]));
}

#[test]
fn surface_feanor_ci_build_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&[
        "build",
        "x86_64-linux",
        "check",
        "out",
        "extra"
    ]));
}

#[test]
fn surface_feanor_ci_report_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["report"]));
}

#[test]
fn surface_feanor_ci_report_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["report", "extra"]));
}

#[test]
fn surface_feanor_ci_promote_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["promote"]));
}

#[test]
fn surface_feanor_ci_promote_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["promote", "results", "sha", "extra"]));
}

#[test]
fn surface_feanor_ci_badges_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["badges"]));
}

#[test]
fn surface_feanor_ci_badges_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["badges", "checks", "out", "extra"]));
}

#[test]
fn surface_feanor_ci_reproducibility_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["reproducibility"]));
}

#[test]
fn surface_feanor_ci_reproducibility_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["reproducibility", "--bogus"]));
}

#[test]
fn surface_feanor_ci_drv_unchanged_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["drv-unchanged"]));
}

#[test]
fn surface_feanor_ci_drv_unchanged_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["drv-unchanged", "develop", "extra"]));
}

#[test]
fn surface_feanor_ci_flaky_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["flaky"]));
}

#[test]
fn surface_feanor_ci_flaky_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&[
        "flaky",
        "x86_64-linux",
        "check",
        "1",
        "out",
        "extra"
    ]));
}

#[test]
fn surface_feanor_ci_flaky_plan_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["flaky-plan"]));
}

#[test]
fn surface_feanor_ci_flaky_plan_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["flaky-plan", "extra"]));
}

#[test]
fn surface_feanor_ci_flaky_report_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["flaky-report"]));
}

#[test]
fn surface_feanor_ci_flaky_report_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["flaky-report", "results", "history", "extra"]));
}

#[test]
fn surface_feanor_ci_boot_time_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["boot-time"]));
}

#[test]
fn surface_feanor_ci_boot_time_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["boot-time", "flake", "out", "extra"]));
}

#[test]
fn surface_feanor_ci_closure_diff_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["closure-diff"]));
}

#[test]
fn surface_feanor_ci_closure_diff_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["closure-diff", "develop", "extra"]));
}

#[test]
fn surface_feanor_ci_mirror_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["mirror"]));
}

#[test]
fn surface_feanor_ci_mirror_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["mirror", "https://example.org/x.git", "extra"]));
}

#[test]
fn surface_feanor_ci_pin_kernels_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["pin-kernels"]));
}

#[test]
fn surface_feanor_ci_pin_kernels_with_an_extra_argument() {
    insta::assert_snapshot!(feanor_ci(&["pin-kernels", "feanor", "extra"]));
}

#[test]
fn surface_feanor_ci_pr_policy_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["pr-policy"]));
}

#[test]
fn surface_feanor_ci_pr_policy_with_a_name_for_a_number() {
    insta::assert_snapshot!(feanor_ci(&["pr-policy", "check", "develop"]));
}

#[test]
fn surface_feanor_ci_try_install_help() {
    insta::assert_snapshot!(feanor_ci(&["try-install", "--help"]));
}

#[test]
fn surface_feanor_ci_try_install_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["try-install"]));
}

#[test]
fn surface_feanor_ci_check_vm_launchers_without_arguments() {
    insta::assert_snapshot!(feanor_ci(&["check-vm-launchers"]));
}
