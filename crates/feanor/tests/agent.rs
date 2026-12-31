#![allow(clippy::disallowed_methods)]

use std::fs;
use std::process::Command;

use feanor_testkit::sandbox::write_executable;

#[test]
fn the_agent_replaces_feanor_in_the_repository_with_its_arguments_and_environment() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let program = root.join("agent");
    write_executable(
        &program,
        "#!/bin/sh\nprintf '%s|' \"$PWD\" \"$LIMITS\" \"$@\"\nexit 7\n",
    );
    let config = root.join("agent.json");
    fs::write(
        &config,
        serde_json::json!({
            "flake": root,
            "default": "one",
            "agents": [{
                "name": "one",
                "title": "One",
                "program": program,
                "arguments": ["--rules", "two words"],
                "environment": { "LIMITS": "ask" },
            }],
        })
        .to_string(),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_feanor"))
        .arg("agent")
        .env("FEANOR_AGENT_CONFIG", &config)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(7));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}|ask|--rules|two words|", root.display())
    );
}
