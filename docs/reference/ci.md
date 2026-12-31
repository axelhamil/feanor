# CI reference

The workflows, every check and the CI scripts you can run locally. To turn CI on in your fork and read its report, see [how-to/ci.md](../how-to/ci.md).

The source of truth is the flake itself: `nix eval --json .#ci.descriptions` prints every check of your fork with the sentence the report shows for it, and `nix eval --json .#ci.matrix` lists the checks the `build` job runs, with their system and runner.

## Workflows

| Workflow | Trigger | What it does |
|---|---|---|
| `check` | every PR, push to `main` and `develop`; a newer push cancels the running check of its PR or of `develop`, never of `main` | Lints the flake: [flake-checker](https://github.com/DeterminateSystems/flake-checker) fails on a `nixpkgs` input older than 30 days only on `main` and the `update-flake-lock` PR, the one place that can fix it, and warns everywhere else. Then plans the build with `ci-plan`: checks already in the binary cache are skipped. Builds each remaining check on a runner of its system (`ubuntu-24.04` with KVM, or `ubuntu-24.04-arm`), once each. On a PR, it also computes the package diff per system ([nvd](https://git.sr.ht/~khumba/nvd)), compares the toplevel derivation of each host with the base's in the `drv` job, which fails `ci-ok` only on a `refactor` PR or a host that does not evaluate ([how-to/ci.md](../how-to/ci.md#declare-a-derivation-change)), and measures the base revision against this one in the `perf` job. It ends with one report ([how-to/ci.md](../how-to/ci.md#the-ci-report)); `ci-ok` sums up the result, without waiting for `perf`. On a push to `main`, `promote` moves `deploy/<host>` for every machine whose checks all passed, and `badges` publishes the live badges. On every push, once the builds ended, `pin` pins in Cachix every host kernel it holds with `ci-pin-kernels`, so the cache never evicts what takes an hour to compile. |
| `mirror` | push to `main` or `deploy/*`, when `MIRROR_URL` is set | Pushes `main` and every `deploy/<host>` to a second forge ([how-to/ci.md](../how-to/ci.md#mirror-to-a-second-forge)). |
| `flaky` | every day 01:00 UTC, or by hand; upstream, or a fork whose repository variable `FLAKY` is `true` | Runs each `x86_64-linux` VM test whose derivation changed 5 times on the same commit and reports each one that did not pass all of its runs ([below](#flaky-vm-checks)). On `main`, it records the results in `flaky.json` on the `badges` branch. Informational: `ci-ok` never waits for it. |
| `reproducibility` | every day 03:00 UTC, or by hand; upstream, or a fork whose repository variable `REPRODUCIBILITY` is `true` | Rebuilds the system of every `x86_64-linux` machine and compares it ([below](#reproducibility)). On `main`, it publishes the `reproducibility` badge. Informational: `ci-ok` never waits for it. |
| `update-flake-lock` | Monday 06:00 UTC, or by hand, when `BOT_CLIENT_ID` is set | Opens a PR updating `flake.lock` against `main`, with auto-merge on. Its body lists the inputs that moved. |
| `sync-develop` | push to `main`, when `BOT_CLIENT_ID` is set | Upstream only, first runs release-please on `main`: it opens the release PR of a hotfix, or publishes that release once merged and closes the open release PR of `develop`, whose version it took. Then, in every repository, merges `main` into `develop` with the App token, so `check` runs on the merged `develop` ([how-to/ci.md](../how-to/ci.md#ship-a-hotfix)). |
| `sync-upstream` | Monday 07:00 UTC, or by hand; forks only, when the repository variable `SYNC_UPSTREAM` is `true` | Runs `nix run .#upstream -- --yes` on `main` and opens the PR that merges upstream's latest release ([updates.md](../explanation/updates.md#your-fork-follows-upstream)). The variable `UPSTREAM` (`owner/repo`) points it at another upstream repository. |
| `release` | push to `develop`, upstream only | Does nothing while `develop` lacks a commit of `main`: the push of `sync-develop` starts it again. Otherwise runs release-please on `develop`; once a release is published, moves `main` to it and closes the open release PR of `main`. Skipped in a fork. |
| `PR policy` | every PR event that can change the answer (opened, edited, pushed, labeled, assigned), upstream only | `linked-issue` fails until the PR closes a triaged issue and is triaged itself ([maintenance/ci.md](../maintenance/ci.md#triaged-issues-and-prs)). Skipped in a fork. |
| `triage` | an issue labeled, assigned, closed or reopened, and push to `develop`, upstream only | Removes `needs-triage` once `accepted` is set, runs `PR policy` again on the PRs that close the issue, and closes the issues of a PR merged into `develop`. Skipped in a fork. |
| Dependabot | weekly | Updates the pinned GitHub Actions in one grouped PR against `develop`, only to versions released at least 7 days ago. |
| `dependabot-merge` | a `check` run that passed on a Dependabot PR, when `BOT_CLIENT_ID` is set | Squash-merges that PR with the App token, only if its head is still the commit `check` tested. `develop` does not require `ci-ok`, so the merge waits for `check` here rather than through auto-merge. |

### Workflow security

The workflows follow GitHub's [security hardening guide](https://docs.github.com/en/actions/reference/security/secure-use), the [OpenSSF Scorecard](https://github.com/ossf/scorecard/blob/main/docs/checks.md) checks and the [zizmor](https://docs.zizmor.sh/audits/) audits:

- **Least privilege.** Each workflow grants `GITHUB_TOKEN` `contents: read` at most, or nothing where it uses the App token alone (`release`, `sync-develop`, `sync-upstream`, `dependabot-merge`); a write scope is set on the one job that needs it (`report`: `pull-requests: write`; in `triage`, `issues: write` to unlabel or close an issue and `actions: write` to rerun `PR policy`; `badges`, `reproducibility` and the `record` job of `flaky`: `contents: write`, to push the `badges` branch). App tokens ask for the permissions their job uses: `report` **Pull requests**, `promote` **Contents**, `update-flake-lock` **Contents** and **Pull requests**, and `dependabot-merge` **Contents**, **Pull requests** and **Workflows**, since a Dependabot PR changes `.github/workflows/`. `release`, `sync-develop` and `sync-upstream` take what the installation grants: asking for a permission the installation lacks fails the token request, and what they push to `main` or `develop` may change `.github/workflows/`, which needs **Workflows**; `.github/zizmor.yml` records these three exceptions.
- **Pinned actions.** Every action is pinned to a full commit SHA with its tag in a trailing comment, and Dependabot keeps both current.
- **Credentials.** `actions/checkout` keeps its token in the git config only in jobs that push (`promote`, `badges`, `reproducibility`, `release`, `sync-develop`, `sync-upstream`, the `record` job of `flaky`) or fetch the `badges` branch of a repository that may be private (the `plan` and `report` jobs of `flaky`, with a `contents: read` token), and says so with `persist-credentials: true`; every other job sets `false`.
- **No expression in a script.** `run:` lines read event data, matrix values and step outputs from `env:`, never from `${{ }}`.
- **`workflow_run`.** `dependabot-merge` is the one workflow on `workflow_run`, the only trigger of a Dependabot PR that reaches the App token. It checks out nothing, reads only the event's branch and commit, and runs for a `dependabot[bot]` run of this repository alone; `.github/zizmor.yml` records the exception.
- **`PR policy` runs on `pull_request`.** Its token is read-only and the job sees no secret, so a PR from another fork needs no `pull_request_target`, which GitHub [blocks by default](https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target) in public repositories. It checks out the base branch, so a PR is judged by the merged rule rather than its own; only a change to the workflow file itself comes from the PR, and review sees it. `triage` alone writes, on events a PR cannot feanor.
- **Bounded runs.** Every job has a `timeout-minutes`; a newer run cancels an older `check` (except on `main`) or `reproducibility`, while the workflows that push serialize in their own `concurrency` group. Jobs whose variable is unset (`BOT_CLIENT_ID`, `CACHIX_CACHE` for `pin`, `MIRROR_URL`, `SYNC_UPSTREAM`, `FLAKY` and `REPRODUCIBILITY` in a fork) are skipped, never started.

`GH_TOKEN=$(gh auth token) nix run nixpkgs#zizmor -- .github/workflows .github/dependabot.yml` audits them, and reports nothing.

A check that compiles a kernel is only evaluated in a PR, and built on the push to `develop` or `main` after the merge. A newer push to `develop` cancels that build, and its own run starts it again, since nothing was cached. `main` never cancels, so a release always builds every kernel.

## Checks

Checks derive from `nixosConfigurations`, so a new host reaches CI without touching a workflow.

Every VM test has a time budget, its `globalTimeout`, about 3 times its longest green run in CI: 400 seconds for a module test, 800 for `<host>-boots`, 1400 for `<host>-installer`, 1500 for `<host>-disk` and `<host>-wipe-home`, 2000 per measured host for `perf-regression`, whose derivation timeout adds 10 minutes and whose `perf` job, from the `timeout` of `ci.perfMatrix`, 60. A test past its budget fails with `timeout reached; test terminating`, before the derivation and job limits, and the report says which wait never ended. A wait that can hang on something outside the test script (console text, a password prompt, the firmware, a long `nix copy` or install) has its own timeout below the budget, and no test waits for a fixed delay.

### Checks of each host

| Check | When | What it proves |
|---|---|---|
| `<host>-toplevel` | every host | the system builds, with its real revision; its closure is what `auto-upgrade` substitutes |
| `<host>-boots` | every host without an SD image | the VM reaches `multi-user.target` and every `home-manager-<user>` service; it records `systemd-analyze`'s total and userspace time in `boot-time.json`, and never fails because a boot is slow |
| `<host>-sd-image` | Raspberry Pi hosts, in place of `<host>-boots` | the SD card image builds |
| `<host>-disk` | hosts with `disk` | install on a blank disk, reboot, `/` wiped, a btrbk snapshot taken; with `secure-boot` on `x86_64-linux`, Secure Boot and the TPM2 unlock; with `hibernate`, a 1G swap file |
| `<host>-wipe-home` | hosts with `disk` but not `wipe-home` | the same install with `wipe-home` added: `/home` starts empty at every boot, the previous one is kept read-only in `/.snapshots`, declared paths come back |
| `<host>-installer` | hosts with `disk.testInstaller = true` only | the installer ISO installs the host without questions and the installed disk boots |

### Checks of the modules

| Check | When | What it proves |
|---|---|---|
| `base-*`, `feature-*`, `profile-*`, `app-*` | modules with a `check.nix`, on `x86_64-linux` | the module's own VM test: for instance `feature-hibernate` hibernates and resumes a machine, `feature-fido2` runs `sudo` and unlocks the disk with an emulated security key |
| `feature-rollback`, `feature-rollback-secure-boot` | always, on `x86_64-linux` | a new generation whose health check fails is never blessed: each of its 3 boots spends a try, then the machine boots the generation before, which keeps no counter. It runs on the locked systemd and lanzaboote, so a regression in boot counting fails it |
| `feature-rollback-failed-unit` | always, on `x86_64-linux` | the same with a service that fails after `multi-user.target`, which `auto-upgrade`'s `systemd-boot-check-no-failures` catches |
| `feature-auto-upgrade-signed` | always, on `x86_64-linux` | a machine with `signers` applies only a commit signed for it, takes it from a mirror when the first source serves an unsigned one, and refuses an older signed promotion replayed |
| `feature-auto-upgrade-sources` | always, on `x86_64-linux` | on the example URLs `rust-tests` reads too (`crates/feanor-contracts/tests/fixtures/mirror-urls-examples.json`), a host whose `mirrors` holds an `http://`, `git://`, `ftp://`, `git+https://` or relative URL fails to evaluate, naming each one; an `ssh://` or `user@host:path` one evaluates with a warning naming the root SSH key and known host it needs; `https://`, `file://` and absolute paths pass silently |
| `feature-dual-boot` | always, on `x86_64-linux` | under OVMF with Secure Boot and a TPM, a fake Windows on its own disk (the signed UEFI shell as `bootmgfw.efi`) starts from the menu through `BootNext`, with or without BitLocker, and its firmware entry is recreated when deleted |
| `feature-dual-boot-same-disk` | always, on `x86_64-linux` | `feanor dual-boot install-beside-windows` refuses a 100M ESP, installs beside Windows on one disk, and the MSR, `C:` and recovery partition stay byte for byte the same |
| `feature-dual-boot-systemd-boot` | always, on `x86_64-linux` | `feature-dual-boot` without `secure-boot`, on plain systemd-boot |
| `feature-dual-boot-hook-failure` | always, on `x86_64-linux` | with lanzaboote, a boot loader install that fails makes the switch fail |
| `specialisations` | always, on `x86_64-linux` | a host switches to a variant, gets its features, apps, hardware and options, and switches back |

### Checks of the composition and the docs

| Check | When | What it proves |
|---|---|---|
| `treefmt` | every run, in the `lint` job | nixfmt, statix, deadnix and rustfmt find nothing |
| `apps-once` | always, on `x86_64-linux` | an app imported by the host, a profile and a person counts once, and `lock` brings its PAM service |
| `state-version` | always, on `x86_64-linux` | a host without `system.stateVersion` does not build, and the message names the option |
| `base-accounts` | always, on `x86_64-linux` | in the VM of a host, `test` is the only password of every normal user, however the host sets theirs |
| `installer-accounts` | always, on `x86_64-linux` | the installer asks the password of the users who log in with `/persist/passwords/<user>`, and of no other |
| `installer-keyboard` | always, on `x86_64-linux` | the installer of each host with `disk` types with that host's `console.keyMap`, so the passphrase typed at the install opens the disk at boot |
| `guided-installer-size` | always, on `x86_64-linux` | the guided ISO stays under its size budget, `sizeBudget` in `tooling/installer/guided.nix`; raise it there when a growth is worth it |
| `other-flake` | always, on `x86_64-linux` | a `nixosSystem` written as [Modules for other flakes](../explanation/architecture.md#modules-for-other-flakes) says evaluates `base` with the `stow` and `upgrade-notify` apps |
| `fork-overrides` | always, on `x86_64-linux` | plain definitions in a host override the default policy values of the shipped modules without `mkForce`, `nvidia` with a nixos-hardware profile keeps that profile's NVIDIA choice, and a Raspberry Pi with `firmware` and `plymouth` evaluates |
| `agents-rules` | always, on `x86_64-linux` | a machine trusts the cache of Numtide and allows an unfree agent only once it names one, keeps the login of the agents it has, and refuses an unknown agent or a default it lacks |
| `agents-catalogue` | always, on both systems | the 20 agents build, about 9.2 GiB, and each starts offline with the arguments `feanor agent` gives it; OpenCode, Kilo Code and Droid read their limits back. Only this job gets the cache of Numtide, and only its empty result goes to your cache |
| `hyprland-alone` | always, on `x86_64-linux` | `hyprland` alone evaluates and binds no key to an app or to audio the host lacks; with `kitty`, `fuzzel`, `lock` and the `audio` hardware module it binds them all |
| `imports` | always, on `x86_64-linux` | every `.nix` file is imported by hand, so no feature or check vanishes silently: a file of `modules/` by `modules/default.nix`, `modules/checks.nix` or the `default.nix` beside it, a file of `hosts/`, `users/`, `tooling/` and `lib/` by the `default.nix` of its folder; it names each one that is not, and a loose file directly in `modules/`. Files and folders starting with `_` are skipped |
| `boundaries` | always, on `x86_64-linux` | imports go one way ([the five roots](../explanation/architecture.md#the-five-roots)): it reads the relative paths, and the paths built on `self`, that each `.nix` file of `modules/`, `lib/`, `hosts/` and `users/` names, and prints `<file> imports <path>: <rule>` for each one that breaks a rule. A path computed from a variable is not seen |
| `vm-launchers` | on `x86_64-linux` | every test script under `hosts/`, `lib/`, `modules/` and `tooling/` that starts its own QEMU machine goes through `machine_command` of `testMachineScript` (`lib/testing`), which turns off QEMU's default network card so the firmware never boots over PXE: a call of a `create_*machine` launcher defined in neither (disko's `create_test_machine` included) must pass `start_command=machine_command(...)`; the check names each file and line that does not (`feanor-ci check-vm-launchers`), and `rust-tests` proves it on fixtures |
| `sync-develop` | always, on `x86_64-linux` | over local git repositories, `sync-develop` merges `main` through a [bridge commit](../how-to/ci.md#ship-a-hotfix) dated after the last release of `develop` and the previous bridge, and before every pending commit, so no pending commit sits behind the release of a hotfix; without a `v*` tag it merges `main` itself; it does nothing when `develop` holds `main`, leaves `develop` as it was on a conflict, and `main` still fast-forwards to `develop` after each sync |
| `facter` | always, on `x86_64-linux` | a host with `hardware.facter.reportPath` set to a sample report turns on nixpkgs' facter module |
| `options-doc` | always | `docs/reference/options.md` matches the options the modules declare, read from their evaluation, and each has a description |
| `docs` | always, on `x86_64-linux` | every relative link and `#anchor` of `README.md` and `docs/` resolves (`feanor check-docs`, offline); every page of `docs/` is in `docs/README.md`; no page outside `docs/maintenance/` names upstream's examples or repository, unless the line says `<!-- docs-check: allow <name> -->`; every app, feature, hardware module and profile has a heading or first table cell naming it. Violations listed in `tooling/docs/pending.txt` pass, and a listed one that no longer fails stops the check |

### Checks of the Rust code

The Cargo workspace `crates/` is built with [crane](https://github.com/ipetkov/crane) and the Rust toolchain of the locked nixpkgs; its dependencies are built once and shared by the package and these checks.

| Check | When | What it proves |
|---|---|---|
| `rust-clippy` | always, on `x86_64-linux` | `cargo clippy --all-targets` finds nothing, with `clippy::pedantic` on and every warning an error; a direct system call (`crates/clippy.toml`) is one |
| `rust-fmt` | always, on `x86_64-linux` | `cargo fmt --check` changes nothing |
| `rust-deny` | always, on `x86_64-linux` | `cargo deny` (bans, licenses, sources, offline) accepts every dependency: a license of `crates/deny.toml`, crates.io only |
| `rust-audit` | always, on `x86_64-linux` | `cargo audit` finds no RustSec advisory against `Cargo.lock`, with the advisory database of the `advisory-db` input, which the weekly lock PR refreshes |
| `rust-machete` | always, on `x86_64-linux` | `cargo machete` finds no dependency a crate declares and does not use |
| `feanor-reference` | always, on `x86_64-linux` | the built-in commands of `feanor --help` are the ones the table of [feanor.md](feanor.md#built-in-commands) documents |
| `rust-tests` | always, on `x86_64-linux` | every Rust test passes under nextest, the insta snapshots included, never written in CI; among them `feanor upstream` lists upstream's breaking changes and merges its release into a branch whose PR lists the upstream commits, or stops cleanly on a conflict, over real git repositories; `crate_graph` and `layering` fail on a dependency or an import that crosses a crate or a layer |

### Performance check

| Check | When | What it proves |
|---|---|---|
| `perf-regression` | on a PR only, in the `perf` job, outside `ci-ok` and `ci.matrix`, while an `x86_64-linux` host boots in a VM here (forks included) | boots the base's and this version's VM of each host that also boots in a VM on the base, in turn, 5 times each, runs CPU, memory and disk benchmarks after each boot (`sysbench`, `fio`, from this version's `pkgs` on both sides), and writes `perf.json`, listing the other hosts as not measured (`absent` or `no-vm`); it fails only when a boot cannot be measured, never on a regression ([the report](../how-to/ci.md#performance-against-the-base)) |

### What `rust-tests` proves about the CI scripts

The CI scripts, and the developer tool `try-install`, are the `feanor-ci` binary (`crates/feanor-ci`), each wrapped by its `nix run .#<script>` package. Its Rust tests, run by `rust-tests` with stand-ins for `nix`, `nix-eval-jobs`, `diffoscope`, `cachix`, `nvd`, `qemu` and `swtpm` and real git repositories, prove:

| Script | What it proves |
|---|---|
| `ci-plan` | with stand-ins for `nix` and `nix-eval-jobs`, `ci-plan` builds every check the binary cache lacks, skips a check that compiles its system's host kernel in a pull request only, with a 240 minutes timeout on a push, never skips a check with a `baseInput` as cached, builds a system's closure only when no uncached check of it compiles its kernel, prints `checks=[]` when everything is cached, and stops naming the check that does not evaluate or is missing from the evaluation |
| `ci-promote` | `deploy/<host>` moves only when every check of that host passed, never backwards, and with `DEPLOY_SIGNING_KEY` only to a promotion commit signed by that key; a tip the key did not sign is replaced with a warning |
| `ci-report` | `ci-build` builds a check once and keeps a clean log excerpt of a failure; `ci-report` turns sample runs into the right verdict, tables, failure causes, boot times and performance sections, with the hosts left out of the performance comparison and their reason |
| `ci-badges` | `ci-badges` turns sample runs into the right badges, a publish keeps the badges it does not write, a read prints a published file, and both stop when the `badges` branch cannot be fetched |
| `ci-flaky` | with stand-ins for `nix` and a local `origin`, `ci-flaky` records every run of a check without stopping at a failure, counts a rebuild whose output differs as a pass, never counts the first build and calls `nix build --rebuild` only once the check is realised; `ci-flaky-plan` plans nothing and without evaluating the flake on a tree already measured green, skips a derivation recorded with 5 passing runs, measures a failing or missing one again, measures everything when `flaky.json` is missing or malformed, and stops, saying so, when the `badges` branch cannot be fetched; `ci-flaky-report` lists every check, the skipped ones as not rerun, fails on a check under 100 % or without result, and records the tree only when every check passed |
| `drv-unchanged` | with a stand-in for `nix` and real git repositories, `drv-unchanged` reports each host `unchanged`, `changed`, `new host` or `evaluation failed`; an undeclared change fails with no `PR_TITLE` or a `refactor` one and is only reported under any other title, a `Drv-change:` trailer passes it, a host that does not evaluate on the base or the branch fails whatever the title, and on a merge commit only the trailers of the given `--commits` range count |
| `reproducibility` | with a stand-in for `nix`, `reproducibility` reports an identical rebuild, shows the diffoscope lines of a differing one without failing, and fails only when a system does not build |
| `ci-pin-kernels` | with stand-ins for `nix` and `cachix`, `ci-pin-kernels` pins each kernel output the cache holds under its name with `--keep-revisions 3`, reports and skips one the cache lacks, still tries every pin after one fails and then fails, and stops before any call without `CACHIX_AUTH_TOKEN` |
| `ci-pr-policy` | with a stand-in for `gh`, `ci-pr-policy check` passes a triaged PR that closes triaged issues, names each missing label, assignee or issue otherwise, exempts the release App and Dependabot by their App identity and nobody else, and never passes when GitHub does not answer; `rerun` reruns the last `PR policy` run of the PRs that close the issue only, by run number since several start in the same second, after waiting for one still running; `close` closes the open issues of the merged PR, and none that a bot's changelog quotes |
| `ci-mirror` | `main` and every `deploy/<host>` reach the mirror and nothing else does, a deploy branch moved back in the fork follows on the mirror, a `main` that diverged there is never forced, and the `MIRROR_TOKEN` header is sent without showing in the output |
| `ci-boot-time` | with a stand-in for `nix`, `ci-boot-time` writes the boot times in the order of `ci.hosts`, names each host the cache lacks or whose test recorded none, and stops with the exit code of a failed evaluation |
| `closure-diff` | with stand-ins for `nix` and `nvd`, `closure-diff` prints the diff of each host the base has, says `new host` for the others, builds nothing with `BUILD=false`, stops with the exit code of the `git`, `nix build` or `nvd` that failed (128 + n for one killed by signal n), and fails when its report cannot be written |
| `try-install` | with stand-ins for `nix`, `qemu` and `swtpm`, `try-install` refuses a device named anywhere, an unknown host, a host without an installer or a machine without KVM before it creates or builds anything, builds the guided ISO when no host is named, keeps the disk from one run to the next until `--reset`, and on a signal stops QEMU and the TPM and removes its runtime folder |

The checks that only make sense upstream, on its example hosts and its upgrade path (`feature-migration`, `init`, `example-hosts`), are in [maintenance/ci.md](../maintenance/ci.md). <!-- docs-check: allow example -->

VM tests run on `x86_64-linux` only: they need KVM, and GitHub's arm64 Linux runners do not expose `/dev/kvm` ([actions/runner-images#14062](https://github.com/actions/runner-images/issues/14062)). Under emulation a boot test would not fit the 60 minute job limit. A fork with a self-hosted `aarch64-linux` runner exposing `/dev/kvm` can run them there.

## How the VM tests are built

Checks are generated from the hosts and from the `check.nix` files `modules/checks.nix` lists. `flake.ci.matrix` (`tooling/ci/`) lists them; `ci-plan` (`feanor-ci plan`, `crates/feanor-ci/src/plan.rs`) drops what the binary cache holds and, in a PR, any check that builds a host kernel. `perf-regression` comes from `tooling/host-checks/perf-check.nix`.

### Revision and helpers

The helpers below live in `lib/testing/`. A check imports them by path: `inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;`. `diskTest`, the pins and the machine scripts need `lib` alone; `vmCheck` also `inputs`; `moduleCheck`, its wrappers, `layerMachine` and `hostMachine` `inputs` and `feanor`.

- Every test machine pins `configurationRevision` to `"test"` through `testRevision`, so a test derivation stays cached from one commit to the next. Only `<host>-toplevel` carries the real revision.
- Every test machine sets its state version to `testStateVersion`.
- A module test is named after its namespace and goes through `baseCheck` (`base-<tool>`), `featureCheck` (`feature-<name>`), `profileCheck` (`profile-<name>`), `appCheck` (`app-<name>`, with the app's two parts for a `tester` user) or `vmCheck`, all on `x86_64-linux` only. The first four are `moduleCheck "<layer>"`, which builds the node of each layer (`lib/testing/module-check.nix`).
- A test system is never a hand-built `nixosSystem`, except in `other-flake`, which stands for a flake without `lib/`. `hostMachine <name> <module>` evaluates a host module through `mkHost`, as `nixosConfigurations` does, with a `tester` user and a file system to boot from (`apps-once`, `fork-overrides`, `facter`, `specialisations`); `layerMachine <system> [ <modules> ]` builds `base` plus the listed layers, for the install tests that need a minimal closure (`feature-rollback`, `feature-hibernate`, `feature-dual-boot`, `feature-migration-without-disk`).
- A check decided at evaluation is an `evalChecks.<name>` entry (`tooling/eval-checks/default.nix`): a `text` and an `expect` set mapping each failure message to a condition that must hold. It builds `<name>` as that text on `x86_64-linux`, and stops the evaluation with every failing message, each prefixed by `<name>: `.
- Time budget: `vmCheck` and its wrappers take a `globalTimeout` (400 seconds by default), a direct `runNixOSTest` sets its own, and a disko `installTest` goes through `diskTest`. The derivation timeout and the CI job limit sit above it, so the test fails first and names the wait that hung.

### Test machines

No test machine has a network card, so OVMF never tries PXE. The script generators live in `lib/testing/test-machine.nix`, their Python and shell in `lib/testing/test-machine/`.

- `diskTest <seconds> <system>` runs the disko `installTest` of a system with `testMachineScript` before its script, and `secureMachineScript` before the `secure-boot` test of a host that imports it, and rewrites the line of disko's `create_test_machine` that starts the installed machine so it goes through `machine_command`, which adds `-nic none`. It stops the evaluation when disko changes that line.
- A test that starts its own machine calls `create_uefi_machine` (plain OVMF, its variables copied once into the state directory) or `create_secure_machine` (OVMF with Secure Boot and a TPM, from `secureMachineScript`), both built on `machine_command`. It takes the installed disk from disko's `disks(installer, n)` or `disk_drive`.
- `disks()` sets no `bootindex`: with one, OVMF rewrites its boot order at every boot and deletes the entries of devices without one, such as the dual boot Windows entry. Only the installer test sets `disk_drive(..., boot_first=True)`: without a network card or a `bootindex`, OVMF in the build sandbox fails to load the CD-ROM.
- `create_secure_machine` adds a `-netdev user` attached to no device. With no network backend at all, QEMU often leaves a swtpm reply waiting for an unrelated event; OVMF then stalls about 2 minutes and boots with its TPM measurements failed, so a TPM2 token enrolled on that boot never unlocks the next one.
- The `vm-launchers` check fails on any other hand-built QEMU command. A NixOS run script, which boots its kernel directly, is allowed by name in `tooling/ci/vm-launchers-check.nix`.

### Install, hibernate and rollback tests

- `<host>-disk` is disko's install test: format, install, reboot, then `modules/features/disk/wipe-test.py`, `modules/features/disk/snapshots/snapshot-test.py`, `modules/base/doctor/disk-test.py`, `modules/base/update/disk-test.py` when the checkout of `update.flake` is persisted, and the `wipe-home` scripts on a host with `wipe-home`. It runs Secure Boot and TPM2 under OVMF when the host also imports `secure-boot`. The `home-manager-<user>` services fail there, since disko's harness shares the host store over 9p; `<host>-boots` covers them.
- A host with `hibernate` runs `<host>-disk` with a 1G swap file, since the test disk has 4 GiB. `feature-hibernate` installs a minimal `disk` and `hibernate` machine and copies its store onto the disk with `storeOnDiskTest`: like nixpkgs' own hibernate test, it does not resume on a store shared with the host.
- `feature-rollback` (`modules/features/auto-upgrade/rollback-check.nix`) installs a minimal `disk` and `auto-upgrade` machine, `feature-rollback-secure-boot` the same with `secure-boot` after the TPM2 enrollment. Both copy the store onto the disk (nix cannot open the store shared over 9p) and install a second generation whose service required by `boot-complete.target` fails, so `systemd-bless-boot` never blesses it. That generation drops `systemd-boot-check-no-failures` from `boot-complete.target`, and the test checks it never ran, so the health check alone blocks the blessing. The test boots it 3 times (`+2-1`, `+1-2`, `+0-3`) and checks the next boot starts generation 1 again. `feature-rollback-failed-unit` uses a service failing after `multi-user.target`, caught by `systemd-boot-check-no-failures`.

### Dual boot tests

`feature-dual-boot` (`modules/features/dual-boot/check.nix`) installs a `disk`, `secure-boot` and `dual-boot` machine and adds a second disk holding a fake Windows: the UEFI shell, signed with the test keys, as `EFI/Microsoft/Boot/bootmgfw.efi`, whose `startup.nsh` prints Secure Boot and `BootCurrent`. It picks `auto-windows` with a BitLocker magic, without it, and without the `Windows Boot Manager` firmware entry; another entry sits between NixOS and Windows in the boot order, so only `BootNext` reaches Windows.

`feature-dual-boot-same-disk` grows the test disk to 12G and lays out the fake Windows on it. It checks `feanor dual-boot install-beside-windows` refuses a 100M ESP without a change, installs beside Windows over an old LUKS header, plugs in and removes a second Windows disk, then runs the same checks. Both tests compare the Windows partitions before and after.

### Checks with a base input

A check that installs the base revision names its flake input in `baseInput` (`tooling/host-checks/migration-check.nix` uses `migration-base`). `flake.ci.matrix` carries it to `ci-build --base-input`, which overrides it with the PR's base or the commit before a push, and `ci-plan` never skips such a check as cached ([maintenance/ci.md](../maintenance/ci.md)).

### The docs check

`feanor check-docs` lives in `crates/feanor-check-docs/`. It resolves links and anchors offline with pulldown-cmark, with GitHub's heading anchors and the `id` and `name` attributes. It fails on any violation missing from `tooling/docs/pending.txt` and on any listed one that no longer fails, so that list only shrinks. The FIDO2 PAM origin is never counted as a name a fork lacks, since a fork keeps it ([fido2.md](../how-to/fido2.md)).

## Reproducibility

`nix build --rebuild` builds the system derivation of a machine once more and compares the result with the first build, byte for byte. It rebuilds the last derivation only, the one that assembles the system, not every package under it. So it catches what that step adds (timestamps, ordering), not the reproducibility of nixpkgs.

A difference now and then is expected. The job stays green, and its summary shows diffoscope's first 200 lines for each machine that differs. It fails only when a system does not build.

## Flaky VM checks

The nightly `flaky` workflow measures how often each VM test passes on code that does not change. `nix eval --json .#ci.flakyMatrix` lists the checks it may run: every NixOS VM test (the checks whose `vm` is true in `ci.matrix`, all on `x86_64-linux` today), each with its system and its runner. It leaves out each check's `drvPath`, which would make one evaluation hold every VM test at once: `plan` reads them from `nix-eval-jobs`, as `ci-plan` does, and adds them to the matrix it prints.

It runs upstream, and in a fork only when the repository variable `FLAKY` is `true`; otherwise the `if:` of the `plan` job, its only gate, skips every job. It measures only what changed, from the record `flaky.json` on the `badges` branch: the tree of the last commit measured with every check green, and the runs of each derivation.

- When the checked-out tree is the one recorded, `plan` stops before evaluating anything and the other jobs are skipped.
- Otherwise, a check whose `drvPath` is recorded with 5 passing runs is not rerun. A derivation that failed, or wrote no result, is measured again every night until it passes.
- A missing or malformed `flaky.json` is ignored: every check is measured. A `badges` branch that cannot be fetched stops `plan` and `report` with that reason, since measuring every check again would cost a night after a lock update.

Each check to measure gets its own job, with up to 300 minutes. The job realises the check once, from the binary cache or by building it, and that first build is not counted. It then runs `nix build --rebuild` 5 times, so the test itself runs again each time on the same inputs, and never stops at a failure. A rebuild whose output differs from the first one (a screenshot, a boot time) still passed. When the check could not be realised, each run builds it plainly until one passes.

The `report` job writes a table to the run summary: every check, its pass rate and its median time, marked `(not rerun, unchanged)` when it comes from the record. Below it, one sentence names each check under 100 % or without result, or says `Every VM check passed all of its runs.` The job fails only in the first case. On `main`, the `record` job, the only one allowed to write, publishes the new `flaky.json` to the `badges` branch; it runs only when `report` uploaded one, so a report that could not read the record, or stopped before writing it, never replaces it.

A night with no change costs one plan job of about 2 minutes. A night after a lock update changes every derivation and runs all 47 VM tests of upstream, about 1,000 runner minutes: about 180 minutes per round of every test, 5 rounds, plus each job's setup; the longest job, `feature-rollback-secure-boot`, takes about 2 and a half hours.

## Running the CI scripts locally

The matrix lives in Nix (`tooling/ci/`) and the scripts in the `feanor-ci` binary (`crates/feanor-ci`), wrapped by the packages of `tooling/ci/`, apart from `sync-develop` and `close-release-pr`, shell scripts of the same folder, so they run the same on your machine.

| Command | What it does |
|---|---|
| `nix eval --json .#ci.matrix` | every check with its system, runner and `vm` (true for a NixOS VM test), except `treefmt` (the `lint` job) and `perf-regression` (listed by `nix eval --json .#ci.perfMatrix`, with its `baseInput` and its job `timeout` in minutes) |
| `nix eval --json .#ci.descriptions` | what each check proves, as the report says it |
| `nix eval --json .#ci.hostChecks` | the checks of each host, the exact list the report groups them by |
| `nix eval --json .#ci.kernelPins` | every output of every host kernel, each with its pin name `kernel-<host>-<output>` and its store path, evaluated without building |
| `nix run .#ci-plan -- pull_request` | plan a run as CI does (`pull_request` or `push`), skipping what your store or substituters hold |
| `nix build -L .#checks.x86_64-linux.<host>-boots` | build one check |
| `nix run .#ci-build -- x86_64-linux <host>-boots results` | build one check once, as CI does, and write `results/x86_64-linux-<host>-boots.json`: the outcome, an excerpt of a failing log, the boot time and screenshots of a passing check. `--base-input <input> --base <flake-ref>` overrides that input of the check, as CI does for a check whose plan names a `baseInput`; a commit of all zeros keeps the locked input. CI passes them as environment instead: `BASE_INPUT` with `BASE_SHA` for `--base-input $BASE_INPUT --base github:$GITHUB_REPOSITORY/$BASE_SHA`, an empty `BASE_INPUT` overriding nothing |
| `nix run .#ci-boot-time -- <flake ref> results/base` | read the boot time of every `<host>-boots` of `<flake ref>` that the binary cache or your store already holds, without building, into `results/base/boot-time.json`, which `ci-report` shows as the base |
| `nix eval --json .#ci.flakyMatrix` | the checks the `flaky` workflow may run, with their system and runner; `ci-flaky-plan` adds each `drvPath` from `nix-eval-jobs` |
| `nix run .#ci-flaky-plan` | print the `checks` (to run, with `runs`) and `all` outputs of the `flaky` plan, from the record on the `badges` branch of `origin` |
| `nix run .#ci-flaky -- x86_64-linux <check> 5 results` | realise one check, then rebuild it 5 times and write `results/x86_64-linux-<check>.json`: `{ check, system, runs: [{ passed, seconds }] }`; it always exits 0 once the runs are done |
| `MATRIX=<all> PLANNED=<checks> nix run .#ci-flaky-report -- results history` | print the Markdown table and sentences of the `flaky` workflow from the results in `results/` and the record of the `badges` branch, and write the new record to `history/flaky.json`; exits 1 when a check did not pass all of its runs or wrote no result |
| `nix run .#reproducibility [-- <host>...]` | rebuild each host's system (every host of your platform by default) and print a Markdown summary; exits 1 when the hosts cannot be listed or a system does not build |
| `HOST_CHECKS=$(nix eval --json .#ci.hostChecks) DESCRIPTIONS=$(nix eval --json .#ci.descriptions) RESULTS_DIR=results nix run .#ci-report` | write the report of the results in `results/` to stdout; `--comment` cuts it to fit a PR comment. `PLANNED` and `SKIPPED` take the `checks` and `skipped` JSON of `ci-plan`; `CACHE_OUTCOME`, `LINT_RESULT` and `PLAN_RESULT` the outcome of the cache step, the lint job and the plan job; `RUN_URL` the link to the run |
| `RESULTS_DIR=results HOST_CHECKS=... PLANNED=... SKIPPED=... LINT_RESULT=success nix run .#ci-badges -- checks badges` | write the shields endpoint files of a run to `badges/`; `reproducibility <summary.md> badges` writes `reproducibility.json`; `publish badges` commits `badges/` to the `badges` branch of `origin`; `read flaky.json` prints that file of the branch, and exits 3 when the branch or the file is missing, 1 when the branch cannot be fetched |
| `HOST_CHECKS=$(nix eval --json .#ci.hostChecks) PLANNED='[...]' SKIPPED='[...]' nix run .#ci-promote -- results <sha>` | move each `deploy/<host>` of `origin` to `<sha>` when every check of that host in `results/` passed; `DEPLOY_SIGNING_KEY` takes the private key that signs the promotion commits |
| `CACHIX_AUTH_TOKEN=<token> nix run .#ci-pin-kernels -- <cache>` | fetch with `nix build` every path of `ci.kernelPins` the Cachix cache `<cache>` holds, with its references from any substituter, since `cachix pin` needs the path valid in the local store, then pin it there, keeping 3 revisions of each pin, and print `pinned` or `not in <cache>, not pinned` for each (a nixpkgs kernel comes from cache.nixos.org and is never pushed there); exits 1 when a pin fails, after trying the others |
| `MIRROR_TOKEN=<token> nix run .#ci-mirror -- <mirror url>` | push `main` and every `deploy/<host>` as `origin` held them at the last fetch, pruning the deploy branches `origin` no longer has; `MIRROR_TOKEN` is optional |
| `GH_REPO=<owner/repo> nix run .#ci-pr-policy -- check <pr>` | say what the PR and its issue still need, and exit 1 if anything; it only reads. `rerun <issue>` reruns `PR policy` on the open PRs that close the issue, and `close <sha>` closes the issues of the PR merged as that commit: both write to GitHub |
| `nix run .#closure-diff -- <base rev or branch>` | package diff of the hosts in `nix eval --json .#ci.hosts` for the current platform; with `BUILD=false` (or `--no-build`), as the `closure` job sets it when a kernel is not cached, it only says why nothing was built |
| `[PR_TITLE=<title>] nix run .#drv-unchanged -- <base rev or branch> [--commits <range>]` | for each host of the current platform, compare `toplevel.drvPath` with the base's, both evaluated with `system.configurationRevision` pinned, and print one line per host (`unchanged`, `changed`, `new host`, `evaluation failed`) under `### Derivations (<system>)`. Exits 1 when a host does not evaluate, and on a change no commit of `<range>` (default `<base>..HEAD`) declares with a `Drv-change: <reason>` trailer, unless `PR_TITLE` is set to a title that is not a `refactor` Conventional Commit; the `drv` job runs it as `HEAD^1 --commits HEAD^1..HEAD^2` on the PR merge commit. Nix sees tracked files only: `git add` new ones first |
| `nix run .#sync-develop` | merge `main` into `develop` through a bridge commit and push, from a checkout of `develop`; on a conflict it stops before the push, with the merge left to resolve ([how-to/ci.md](../how-to/ci.md#when-the-sync-conflicts)) |
| `GH_TOKEN=<token> GITHUB_REPOSITORY=<owner/repo> nix run .#close-release-pr -- <branch>` | close the open release-please PR that targets `<branch>`, if any |
