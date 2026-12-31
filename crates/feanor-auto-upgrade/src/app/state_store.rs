use std::io;
use std::path::{Path, PathBuf};

use feanor_contracts::auto_upgrade::{HISTORY_FILE, STATE_FILE, State};
use feanor_kit::Storage;
use jiff::Timestamp;
use jiff::tz::TimeZone;

const LOCK_FILE: &str = "lock";

pub(crate) fn summary(state: &State) -> String {
    format!("{}: {}\n", state.outcome.as_str(), state.message)
}

pub(crate) fn record(storage: &dyn Storage, state: &State, dir: &Path) -> io::Result<()> {
    let fresh = dir.join(format!("{STATE_FILE}.new"));
    storage.write(&fresh, state.json().as_bytes())?;
    storage.rename(&fresh, &dir.join(STATE_FILE))?;
    storage.append(
        &dir.join(HISTORY_FILE),
        state.history_row().line().as_bytes(),
    )
}

pub(crate) fn iso_time(now: Timestamp, zone: &TimeZone) -> String {
    now.to_zoned(zone.clone())
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}

pub(crate) fn lock_path(dir: &Path) -> PathBuf {
    dir.join(LOCK_FILE)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use feanor_contracts::auto_upgrade::Outcome;
    use feanor_kit::Machine;

    use super::*;

    fn state() -> State {
        State {
            time: iso_time(
                "2026-10-23T02:00:00Z".parse().unwrap(),
                &TimeZone::fixed(jiff::tz::offset(2)),
            ),
            outcome: Outcome::UpToDate,
            from: Some("a".repeat(40)),
            to: Some("b".repeat(40)),
            source: Some("https://github.com/alice/nixos.git".to_owned()),
            message: "deploy/machine is the running commit".to_owned(),
            changes: None,
        }
    }

    #[test]
    fn a_run_appends_one_history_row_and_replaces_the_state() {
        let dir = tempfile::tempdir().unwrap();

        record(&Machine::new(None), &state(), dir.path()).unwrap();
        record(&Machine::new(None), &state(), dir.path()).unwrap();

        insta::assert_snapshot!(fs::read_to_string(dir.path().join("history.tsv")).unwrap());
        assert!(!dir.path().join("state.json.new").exists());
        assert_eq!(
            summary(&state()),
            "up-to-date: deploy/machine is the running commit\n"
        );
    }
}
