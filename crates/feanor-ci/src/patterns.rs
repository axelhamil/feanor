use std::path::Path;

use feanor_kit::Pattern;
use feanor_testkit::statics_declared_under;

use crate::pr_policy::rule::CLOSING_KEYWORD;
use crate::vm_launchers::scan::{DEFINED_LAUNCHER, HAND_BUILT, LAUNCHER, THROUGH_HELPER};

const ALL: &[&Pattern] = &[
    &LAUNCHER,
    &DEFINED_LAUNCHER,
    &THROUGH_HELPER,
    &HAND_BUILT,
    &CLOSING_KEYWORD,
];

#[test]
fn every_constant_pattern_compiles() {
    for pattern in ALL {
        let invalid = pattern.is_match("").err().map(|error| error.to_string());
        assert_eq!(invalid, None);
    }
}

#[test]
fn every_static_pattern_of_the_crate_is_listed() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    assert_eq!(statics_declared_under(&source).unwrap(), ALL.len());
}
