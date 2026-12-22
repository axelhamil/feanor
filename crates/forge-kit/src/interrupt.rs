use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use signal_hook::consts::SIGHUP;
pub use signal_hook::consts::{SIGINT, SIGTERM};

use crate::error::coded::{Coded, Exit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("stopped by signal {0}")]
pub struct Interrupted(pub i32);

impl Coded for Interrupted {
    fn code(&self) -> &'static str {
        "SIGNAL_INTERRUPTED"
    }

    fn exit(&self) -> Exit {
        Exit::Signal(self.0)
    }
}

static REGISTERED: OnceLock<Flag> = OnceLock::new();

#[derive(Debug, Clone, Default)]
pub struct Flag {
    signal: Arc<AtomicUsize>,
}

impl Flag {
    pub fn register() -> io::Result<Self> {
        let flag = Self::default();
        for signal in [SIGINT, SIGTERM, SIGHUP] {
            let number = usize::try_from(signal).map_err(io::Error::other)?;
            signal_hook::flag::register_usize(signal, Arc::clone(&flag.signal), number)?;
        }
        let _ = REGISTERED.set(flag.clone());
        Ok(flag)
    }

    #[must_use]
    pub fn raised(&self) -> Option<i32> {
        match self.signal.load(Ordering::SeqCst) {
            0 => None,
            signal => i32::try_from(signal).ok(),
        }
    }

    pub fn checkpoint(&self) -> Result<(), Interrupted> {
        self.raised()
            .map_or(Ok(()), |signal| Err(Interrupted(signal)))
    }

    #[cfg(test)]
    #[must_use]
    pub fn raised_by(signal: i32) -> Self {
        let number = usize::try_from(signal).unwrap_or_default();
        Self {
            signal: Arc::new(AtomicUsize::new(number)),
        }
    }

    pub fn raise(&self, signal: i32) {
        let number = usize::try_from(signal).unwrap_or_default();
        self.signal.store(number, Ordering::SeqCst);
    }
}

pub(crate) fn stop_requested() -> bool {
    REGISTERED.get().is_some_and(|flag| flag.raised().is_some())
}

const SIGNALLED: i32 = 128;

#[must_use]
pub fn exit_code(signal: i32) -> u8 {
    u8::try_from(SIGNALLED.saturating_add(signal)).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_exits_with_128_plus_its_number() {
        assert_eq!(exit_code(SIGINT), 130);
        assert_eq!(exit_code(SIGTERM), 143);
        assert_eq!(exit_code(SIGHUP), 129);
    }

    #[test]
    fn a_registered_flag_records_the_signal_that_stopped_the_run() {
        let flag = Flag::register().unwrap();
        assert_eq!(flag.raised(), None);

        signal_hook::low_level::raise(SIGHUP).unwrap();

        assert_eq!(flag.raised(), Some(SIGHUP));
    }
}
