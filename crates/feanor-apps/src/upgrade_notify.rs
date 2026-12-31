use std::io::{self, Write};
use std::path::{Path, PathBuf};

use feanor_contracts::auto_upgrade::{Outcome, STATE_FILE, State};
use feanor_kit::{Commands, Files, Invocation, Storage};

pub const STATE_DIRECTORY: &str = "/var/lib/auto-upgrade";
pub const NIXOS_VERSION: &str = "/run/current-system/sw/bin/nixos-version";

const RESTART: &str = "\nRestart to use it.";

#[derive(Debug, thiserror::Error)]
#[error("cannot write {path}: {source}")]
struct SeenError {
    path: PathBuf,
    source: io::Error,
}

pub struct Paths {
    pub state: PathBuf,
    pub nixos_version: String,
    pub seen_directory: PathBuf,
}

impl Paths {
    #[must_use]
    pub fn of_session(xdg_state_home: Option<&str>, home: &str) -> Self {
        let state_home = xdg_state_home
            .filter(|path| !path.is_empty())
            .map_or_else(|| format!("{home}/.local/state"), str::to_owned);
        Self {
            state: Path::new(STATE_DIRECTORY).join(STATE_FILE),
            nixos_version: NIXOS_VERSION.to_owned(),
            seen_directory: PathBuf::from(state_home).join("upgrade-notify"),
        }
    }
}

pub fn run(
    commands: &dyn Commands,
    disk: &(impl Files + Storage),
    paths: &Paths,
    err: &mut impl Write,
) -> u8 {
    let Some(state) = disk
        .read(&paths.state)
        .ok()
        .and_then(|bytes| State::load(&bytes))
    else {
        return 0;
    };
    if state.outcome != Outcome::Upgraded {
        return 0;
    }

    let upgrade = format!("{} {}", state.time, installed(&state));
    let seen = paths.seen_directory.join("seen");
    if disk
        .read(&seen)
        .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).trim_end_matches('\n') == upgrade)
    {
        return 0;
    }

    let running = commands
        .run(&Invocation::new(
            &paths.nixos_version,
            &["--configuration-revision"],
        ))
        .unwrap_or_default();
    let body = body(&state, running.line());

    let notified = commands.run(
        &Invocation::new(
            "notify-send",
            &["--app-name=auto-upgrade", "System updated", &body],
        )
        .loud(),
    );
    if !notified.is_ok_and(|notified| notified.succeeded()) {
        let _ = writeln!(
            err,
            "no notification daemon answered; the upgrade is announced at the next session"
        );
        return 0;
    }

    if let Err(error) = remember(disk, paths, &upgrade) {
        let _ = writeln!(err, "upgrade-notify: {error}");
        return 1;
    }
    0
}

fn installed(state: &State) -> &str {
    state.to.as_deref().unwrap_or_default()
}

fn body(state: &State, running: &str) -> String {
    let text = state.changes.as_ref().unwrap_or(&state.message);
    let text = text.trim_end_matches('\n');
    if running == installed(state) {
        return text.to_owned();
    }
    format!("{text}{RESTART}")
}

fn remember(storage: &dyn Storage, paths: &Paths, upgrade: &str) -> Result<(), SeenError> {
    let seen = paths.seen_directory.join("seen");
    let failed = |source| SeenError {
        path: seen.clone(),
        source,
    };
    storage.create_dirs(&paths.seen_directory).map_err(failed)?;
    storage
        .write(&seen, format!("{upgrade}\n").as_bytes())
        .map_err(failed)
}
