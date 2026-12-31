#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::Command;

use serde_json::Value;

const BINARIES: &[&str] = &["feanor", "feanor-ci", "feanor-apps"];
const KIT: &[&str] = &["feanor-kit", "feanor-contracts"];
const TESTKIT: &str = "feanor-testkit";

struct Member {
    normal: BTreeSet<String>,
    dev: BTreeSet<String>,
    targets: BTreeSet<String>,
}

fn metadata() -> Value {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--offline",
            "--no-deps",
            "--format-version",
            "1",
        ])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn members() -> BTreeMap<String, Member> {
    let metadata = metadata();
    let packages = metadata["packages"].as_array().unwrap();
    let names: BTreeSet<String> = packages
        .iter()
        .map(|package| package["name"].as_str().unwrap().to_owned())
        .collect();

    packages
        .iter()
        .map(|package| {
            let mut normal = BTreeSet::new();
            let mut dev = BTreeSet::new();
            for dependency in package["dependencies"].as_array().unwrap() {
                let name = dependency["name"].as_str().unwrap().to_owned();
                if !names.contains(&name) {
                    continue;
                }
                if dependency["kind"].as_str() == Some("dev") {
                    dev.insert(name);
                } else {
                    normal.insert(name);
                }
            }
            let targets = package["targets"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|target| target["kind"].as_array().unwrap())
                .map(|kind| kind.as_str().unwrap().to_owned())
                .collect();
            let name = package["name"].as_str().unwrap().to_owned();
            (
                name,
                Member {
                    normal,
                    dev,
                    targets,
                },
            )
        })
        .collect()
}

fn capabilities(members: &BTreeMap<String, Member>) -> BTreeSet<String> {
    members
        .keys()
        .filter(|name| name.starts_with("feanor-"))
        .filter(|name| !BINARIES.contains(&name.as_str()))
        .filter(|name| !KIT.contains(&name.as_str()))
        .filter(|name| name.as_str() != TESTKIT)
        .cloned()
        .collect()
}

fn reachable(members: &BTreeMap<String, Member>, from: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut next = vec![from.to_owned()];
    while let Some(name) = next.pop() {
        for dependency in &members[&name].normal {
            if seen.insert(dependency.clone()) {
                next.push(dependency.clone());
            }
        }
    }
    seen
}

#[test]
fn no_capability_depends_on_another_capability_or_a_binary() {
    let members = members();
    let capabilities = capabilities(&members);

    let offenders: Vec<String> = capabilities
        .iter()
        .flat_map(|capability| {
            let member = &members[capability];
            member
                .normal
                .iter()
                .chain(&member.dev)
                .filter(|dependency| {
                    capabilities.contains(*dependency) || BINARIES.contains(&dependency.as_str())
                })
                .map(move |dependency| format!("{capability} -> {dependency}"))
        })
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn the_kit_depends_on_no_feanor_crate_but_itself() {
    let members = members();

    let offenders: Vec<String> = KIT
        .iter()
        .flat_map(|kit| {
            members[*kit]
                .normal
                .iter()
                .filter(|dependency| !KIT.contains(&dependency.as_str()))
                .map(move |dependency| format!("{kit} -> {dependency}"))
        })
        .chain(
            members["feanor-kit"]
                .normal
                .iter()
                .map(|dependency| format!("feanor-kit -> {dependency}")),
        )
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn feanor_never_reaches_feanor_ci_feanor_apps_or_the_testkit() {
    let members = members();

    let reached: Vec<String> = reachable(&members, "feanor")
        .into_iter()
        .filter(|name| ["feanor-ci", "feanor-apps", TESTKIT].contains(&name.as_str()))
        .collect();

    assert_eq!(reached, Vec::<String>::new());
}

#[test]
fn feanor_builds_a_binary_only() {
    let members = members();

    assert_eq!(
        members["feanor"].targets,
        BTreeSet::from(["bin".to_owned(), "test".to_owned()])
    );
}

#[test]
fn feanor_ci_and_feanor_apps_depend_on_the_kit_only() {
    let members = members();

    let offenders: Vec<String> = ["feanor-ci", "feanor-apps"]
        .iter()
        .flat_map(|binary| {
            members[*binary]
                .normal
                .iter()
                .filter(|dependency| !KIT.contains(&dependency.as_str()))
                .map(move |dependency| format!("{binary} -> {dependency}"))
        })
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn the_testkit_is_a_dev_dependency_only() {
    let members = members();

    let offenders: Vec<String> = members
        .iter()
        .filter(|(_, member)| member.normal.contains(TESTKIT))
        .map(|(name, _)| name.clone())
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn every_capability_is_bound_by_feanor() {
    let members = members();
    let capabilities = capabilities(&members);

    assert_eq!(capabilities.len(), 12);
    assert!(capabilities.is_subset(&members["feanor"].normal));
    assert!(members.values().all(|member| {
        member
            .dev
            .iter()
            .all(|dependency| !BINARIES.contains(&dependency.as_str()))
    }));
}

#[test]
fn every_crate_takes_the_workspace_lints() {
    let metadata = metadata();

    let offenders: Vec<&str> = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|package| {
            let manifest = fs::read_to_string(package["manifest_path"].as_str().unwrap()).unwrap();
            let mut lines = manifest.lines().skip_while(|line| *line != "[lints]");
            lines.nth(1) != Some("workspace = true")
        })
        .map(|package| package["name"].as_str().unwrap())
        .collect();

    assert_eq!(offenders, Vec::<&str>::new());
}
