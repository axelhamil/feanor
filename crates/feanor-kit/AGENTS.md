# AGENTS.md

- `Machine` is the only production adapter of the kit ports. A kit port is technical (a command, a file, the clock); a port that speaks of one command's subject belongs to that capability.
- A child whose output is captured or discarded goes through `process/`: it runs in its own process group so that a timeout or a signal reaches its descendants too (TERM, 5 s, then KILL). The group is killed even after a normal exit, so a command cannot leave a daemon behind.
- `Output::Attached` and `Streams` have neither timeout nor group: the first gives the child the terminal, the second runs builds of any length.
- `die_if_stopping` re-raises the signal instead of returning an error, so the parent sees a death by signal and not an exit code. It only acts in a `Machine::new(Some(flag))`, which `feanor-ci` alone builds: a command that registers its own `Flag` (install, init, dual-boot, enroll) must reach its cleanup and exit 128+n, so its `Machine` gets `None`.
- `Console` shows a prompt only when its input is a terminal. `feanor upstream` always shows its question, so it prints it, then confirms with an empty prompt.
- `Output::Shown` echoes a `RunError` on stderr from inside the adapter; every other mode leaves it to the caller.
- A child killed by a signal is an `Answer` with its `signal`, and its `exit_code` is 128 + n. The adapter names it on stderr for `Shown` and `Attached`, unless a registered `Flag` was raised: an interrupt prints nothing. A caller that forwards the code of a captured command prints `death_of` itself.
- `Output::Shown` prints from another thread: a caller that holds `io::stderr().lock()` across the run blocks it until the timeout. Hand `io::stderr()` down, never its lock.
- `Invocation::run_as` resets the environment (`setpriv --reset-env`): only `PATH` and the invocation's own variables reach the child.
- A unit test of this crate cannot hand a `feanor-testkit` fake to the code it tests: the testkit links another build of the kit, so the traits differ. A test that needs `FakeMachine` goes in `tests/`.
