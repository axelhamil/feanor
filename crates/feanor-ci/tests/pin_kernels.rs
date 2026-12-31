#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;

const PINS: &str = include_str!("fixtures/pin-kernels/kernel-pins.json");
const HELD_OUT: &str = "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-linux-6.18";
const HELD_DEV: &str = "/nix/store/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-linux-6.18-dev";
const MISSING: &str = "/nix/store/cccccccccccccccccccccccccccccccc-linux-6.18-modules";

const FAKE_NIX: &str = r#"
echo "nix $*" >>"$CALLS"
case "$1" in
eval)
  [ "$2 $3" = "--json .#ci.kernelPins" ] || exit 1
  [ -z "${EVAL_FAIL:-}" ] || exit "$EVAL_FAIL"
  printf '%s' "$PINS"
  ;;
path-info)
  [ "$2 $3" = "--store https://feanor.cachix.org" ] || exit 1
  [ "$4" != /nix/store/cccccccccccccccccccccccccccccccc-linux-6.18-modules ]
  ;;
build)
  [ "$2" = "--no-link" ] || exit 1
  [ -z "${COPY_FAIL:-}" ] || [ "$3" != "$COPY_FAIL" ]
  ;;
*) exit 1 ;;
esac
"#;

const FAKE_CACHIX: &str = r#"
echo "cachix $*" >>"$CALLS"
[ -z "${CACHIX_FAIL:-}" ] || [ "$3" != "$CACHIX_FAIL" ]
"#;

struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    calls: Vec<String>,
}

fn run(args: &[&str], envs: &[(&str, &str)]) -> Ran {
    let dir = tempfile::tempdir().unwrap();
    FakeBin::under(dir.path())
        .bash("nix", FAKE_NIX)
        .bash("cachix", FAKE_CACHIX);
    let calls: PathBuf = dir.path().join("calls");
    let output: Output = sandboxed(
        Path::new(env!("CARGO_BIN_EXE_feanor-ci")),
        dir.path(),
        &dir.path().join("bin"),
        dir.path(),
    )
    .env("CALLS", &calls)
    .env("PINS", PINS)
    .env("CACHIX_AUTH_TOKEN", "token")
    .envs(envs.iter().copied())
    .arg("pin-kernels")
    .args(args)
    .output()
    .unwrap();
    Ran {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
        calls: fs::read_to_string(calls)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect(),
    }
}

fn pin(name: &str, path: &str) -> String {
    format!("cachix pin feanor {name} {path} --keep-revisions 3")
}

#[test]
fn pins_the_held_outputs_and_reports_the_missing_one() {
    let ran = run(&["feanor"], &[]);

    assert_eq!(ran.code, Some(0), "{}", ran.stderr);
    assert_eq!(
        ran.calls,
        [
            "nix eval --json .#ci.kernelPins".to_owned(),
            format!("nix path-info --store https://feanor.cachix.org {HELD_OUT}"),
            format!("nix build --no-link {HELD_OUT}"),
            pin("kernel-example-out", HELD_OUT),
            format!("nix path-info --store https://feanor.cachix.org {HELD_DEV}"),
            format!("nix build --no-link {HELD_DEV}"),
            pin("kernel-example-dev", HELD_DEV),
            format!("nix path-info --store https://feanor.cachix.org {MISSING}"),
        ]
    );
    assert_eq!(
        ran.stdout,
        format!(
            "pinned kernel-example-out {HELD_OUT}\npinned kernel-example-dev {HELD_DEV}\nnot in feanor, not pinned: kernel-example-modules {MISSING}\n"
        )
    );
}

#[test]
fn a_failing_pin_still_tries_the_next_and_fails() {
    let ran = run(&["feanor"], &[("CACHIX_FAIL", "kernel-example-out")]);

    assert_eq!(ran.code, Some(1));
    assert!(ran.calls.contains(&pin("kernel-example-dev", HELD_DEV)));
    assert_eq!(
        ran.stderr,
        format!("failed to pin kernel-example-out {HELD_OUT}\n")
    );
}

#[test]
fn an_unfetched_path_is_not_pinned_and_fails() {
    let ran = run(&["feanor"], &[("COPY_FAIL", HELD_OUT)]);

    assert_eq!(ran.code, Some(1));
    assert!(!ran.calls.contains(&pin("kernel-example-out", HELD_OUT)));
    assert!(ran.calls.contains(&pin("kernel-example-dev", HELD_DEV)));
    assert_eq!(
        ran.stderr,
        format!("failed to pin kernel-example-out {HELD_OUT}\n")
    );
}

#[test]
fn an_empty_token_stops_before_any_call() {
    let ran = run(&["feanor"], &[("CACHIX_AUTH_TOKEN", "")]);

    assert_eq!(ran.code, Some(1));
    assert_eq!(ran.calls, Vec::<String>::new());
    assert_eq!(
        ran.stderr,
        "CACHIX_AUTH_TOKEN is empty: set the CACHIX_AUTH_TOKEN secret to a token that can write to feanor\n"
    );
}

#[test]
fn a_missing_or_empty_cache_name_is_a_usage_error() {
    for args in [&[][..], &[""]] {
        let ran = run(args, &[]);

        assert_eq!(ran.code, Some(2), "{args:?}");
        assert_eq!(ran.calls, Vec::<String>::new(), "{args:?}");
    }
}

#[test]
fn no_pin_exits_0_silently() {
    let ran = run(&["feanor"], &[("PINS", "[]")]);

    assert_eq!(ran.code, Some(0));
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str()), ("", ""));
    assert_eq!(ran.calls, ["nix eval --json .#ci.kernelPins"]);
}

#[test]
fn a_failed_evaluation_forwards_nix_code() {
    let ran = run(&["feanor"], &[("EVAL_FAIL", "7")]);

    assert_eq!(ran.code, Some(7));
    assert_eq!(ran.calls, ["nix eval --json .#ci.kernelPins"]);
}
