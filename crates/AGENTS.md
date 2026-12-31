# AGENTS.md

Rules of the Rust workspace. The crate table is in `docs/explanation/architecture.md`, the frozen contract of `feanor` in `docs/reference/feanor.md`.

## Crates

- `feanor` runs on hosts; `feanor-ci` holds the CI scripts and developer tools (`try-install`), never on a host.
- **A capability is a crate** (`feanor-<capability>`, one per built-in command), so that seeing another one is a compile error and a fork can drop it. It depends on `feanor-kit` and `feanor-contracts` only, plus `feanor-testkit` for its tests; what it needs from another capability is a port that `feanor` binds (`ForkDoctors` in `feanor/src/commands/doctor.rs`).
- `feanor-ci` is one crate because its subcommands are one pipeline: they share a few modules, not each other (`feanor-ci/AGENTS.md`).
- A new crate carries `[lints] workspace = true`, or no rule below reaches it: `crate_graph.rs` requires it.
- Any change to a source, manifest or snapshot here, even in `feanor-ci`, rebuilds `feanor` and changes every host's toplevel: a `refactor` PR needs its `Drv-change:` trailer.
- To remove a capability: its crate, its member and `feanor` dependency lines, its `feanor/src/commands/` file and `Command` variant, the count in `crate_graph.rs`. The compiler finds the rest.

## Layers

| Place | Holds | Never |
|---|---|---|
| `domain/` | pure rules; time is an argument | IO, environment, clock, a kit port, `app`, `infra` |
| `app/` | use cases on ports, and `ports.rs` for the ports they declare | a direct system call |
| `infra/`, or the `infra.rs` of one module (`feanor-ci/src/build/infra.rs`) | the adapter of a port this crate declares, or the file IO of that module, when the kit has none | a rule |
| binary roots: `feanor/src/{main.rs,commands/}`, `feanor-ci/src/{main.rs,commands/}`, `feanor-apps/src/bin/` | environment, adapters, signals, final error, exit code | a rule |

- The consumer declares the port. A port has one production adapter: the kit's `Machine` or the crate's `infra/`. `Machine` is built in a binary root and handed down.
- What is said on the terminal goes through the `Interactive` port (`Console` in production), which also carries the interrupt: `checkpoint` after each step, `confirm` with the `Confirm` rule of that question. A final result on stdout stays a `Write` the root hands in.
- `main.rs` picks the subcommand with clap. A command whose usage text and refusals are frozen parses its own words (`parse` in its `domain/`, the slice patterns of `feanor-ci`): clap accepts `--`, `--flag=value` and `-hx` where these refuse them, and cannot be told not to. The root hands them the raw arguments, since clap drops a leading `--`; so no option may come before the subcommand, which a test of `feanor/src/main.rs` holds.
- A constant regex is a `feanor_kit::Pattern`, listed in the crate's `patterns.rs` test: a broken one is an error, never a silent miss.
- Errors are `thiserror` enums, never a `String`. One per capability, `feanor_<capability>::Error`, which implements `Coded`: its code is never printed, its suffix picks the exit in `feanor-kit/src/error/coded.rs` (`_USAGE` 2, the rest 1), and only an interrupt (`Exit::Signal`), a child's code (`Exit::Child`) or a documented code of its own (`Exit::Stated`) or policy overrides `exit()`. `feanor-kit/tests/error_codes.rs` freezes the codes of the kit, the test in `error.rs` those of a capability.
- A capability's `run` returns `Result<Exit, Error>` and prints no final error: the binary root does, through `report` (`feanor-ci` prints the error as is). A stop that must print nothing (an interrupt, a child that already spoke) is an `Ok` of its exit.
- `Commands::run` fails with a `RunError` when a command did not start, timed out or printed too much; a command that ran and failed is an `Answer`. Where the reason was shown, show the `RunError` too, attached commands included; `unwrap_or_default()` is an answer that did not succeed, for a site that tolerates both.
- A newtype carries a rule, or the value stays a string. `Revision` is a commit or ref git cannot take for an option: parse it once, where the text comes in.
- A command that cleans up after a signal takes `Machine::new(None)` and checks the interrupt after each step; for an attached child that can run for hours, `attach_until_stopped` also passes the stop on to it.
- Guard clauses; no `unwrap`, `expect`, `panic!` or indexing outside tests.

## The guards

`feanor/tests/crate_graph.rs` holds the crate rules, `clippy.toml` bans the system calls, `feanor/tests/layering.rs` says where the ban may be lifted.

- The ban is lifted in the binary roots, the kit's `machine/`, `process/`, `terminal/` and `pattern.rs`, any `infra`, and `feanor-ci/src/results.rs`, the one reader of a results dir. Move code there rather than add a place.
- `rustix` is held to the same places, by path since clippy bans one function at a time. `RUSTIX_OUTSIDE_INFRA` names the two exceptions: `trust.rs`, whose checks and opens must stay interleaved, and `os/space.rs`.
- A domain names the module of what it takes from its crate (`crate::error::Error`): `crate::X`, re-exported by `lib.rs`, would hide that it comes from `infra`. Paths written inside a macro are read as text; a method called on a value of an `infra` type is not seen.
- Every string literal of an `impl Coded` must be a code with a suffix of `CODE_SUFFIXES`, so a new variant is checked even when no table lists it.
- One exception, `LOOKAROUND_PATTERNS`: two files compile a `fancy_regex` themselves, since `Pattern` has no lookaround and their patterns come from a table. Both turn a broken pattern into a typed error, and lift the ban on that function only.
- `unreachable_pub` is denied: `pub` is what another crate uses, the rest is `pub(crate)`. `cargo machete` (`rust-machete`) refuses a dependency no code uses.
- Lift a ban with `expect(clippy::...)`, at the top of the file, never `allow`: clippy then reports it once nothing needs it.
- Clippy has no test exemption for `disallowed_methods`: a test file allows it at its top, a crate whose unit tests need it has `#![cfg_attr(test, allow(clippy::disallowed_methods))]` in `lib.rs`, which leaves production code checked.
- A kit value a domain may use goes in `DOMAIN_KIT_VALUES`; a public trait that is not a port in `NOT_PORTS`.

## Tests

- Fakes come from `feanor-testkit`, a dev-dependency only: `FakeMachine` (every kit port except `Streams` and `Interactive`), `Typed` (the `Interactive` one), `FakeBin` and `sandbox` (a built binary with stand-ins on its `PATH`). A fake stays local only when it behaves like one command's subject (`Tpm`, `Esps`) or when moving it would change an assertion.
- `FakeMachine`: the last answer given for a command wins, so a test overrides the defaults of its helper; `answers` plays a sequence and keeps its last; `missing` and `fails` give a `RunError`; an unanswered command exits 127 and names itself unless `otherwise` says more.
- `tests/surface.rs` of each binary freezes its output and exit codes. A changed surface snapshot is a user-visible change: it comes with its docs, never with a refactor.
- A `.snap` is renamed with `git mv` when its module moves, never regenerated.
- What only a real system proves (boot, disks, TPM, users) is a VM check, not a Rust test.
