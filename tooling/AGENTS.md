# AGENTS.md

flake-parts modules that build and check the flake. Each `default.nix` imports what its folder holds.

- **Checks are generated, not listed** (`docs/reference/ci.md`): those of a host derive from `nixosConfigurations` (`host-checks/`), those of a module from `modules/checks.nix`. Questions about the hosts (`hostsOn`, `hasDisk`, `installerHostsOn`) are `host-checks/_queries.nix`.
- A check decided at evaluation is an `evalChecks.<name>` entry (`eval-checks/`) that names each offender.
- `flake.modules.*` are outputs for other flakes only, mapped from `feanor` as `<namespace>-<name>` (`features-disk`), so no two names collide.
- `docs/pending.txt` only shrinks: fix a new docs violation, never list it.

## CI

- Workflows in `.github/workflows/` only chain one-line calls. Logic goes into Nix (`flake.ci.*`), into `feanor-ci` (`crates/feanor-ci`) behind a `feanorCommand` package (`lib/feanor.nix`) of `tooling/ci/`, or, under about 20 lines, into a `writeShellApplication` script under `tooling/ci/` (or its tool's folder) run with `nix run .#<name>`. Never a multi-line script inside a workflow.
- An input update that breaks the flake is fixed by a commit on the `chore/update-flake-lock` branch itself: the PR targets `main`, so a fix on `develop` would wait for the next release and the lock PR stays red every week until then.
- `ci-ok` is the single required status check of the build on `main`; upstream also requires `linked-issue` ([work tracking](../AGENTS.md#work-tracking)). `release`, `PR policy` and `triage` run upstream only, `sync-upstream` in forks only, all keyed on `github.repository`.
- Every text the CI writes for people is static, in the program that writes it (`crates/feanor-ci/src/report/sections/`, `crates/feanor-upstream/src/domain/notes.rs`); release-please writes the release notes alone.
- Details: `docs/reference/ci.md` (workflows, checks, test machines, scripts) and `docs/how-to/ci.md` (fork settings, report).
- **A binary cache added to one job goes in `NIX_CONFIG` of the step**, never in `extra_nix_config`: `cachix-action` writes `substituters =` in the user's `nix.conf`, which drops it, and the job then compiles everything without a word.
