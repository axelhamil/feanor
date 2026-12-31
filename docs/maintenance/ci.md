# CI of Fëanor

What CI proves about upstream's own examples and upgrade path. A fork that ran `nix run .#init` has no example host left, so these checks either do not exist there or prove nothing it relies on. The CI a fork runs is in [ci.md](../how-to/ci.md).

## Checks of the examples

| Check | When | What it proves |
|---|---|---|
| `feature-migration` | while `example` exists and imports `disk` here and on the base, on `x86_64-linux`; built on every run, never skipped as cached | the `example` host of the base installs on a disk and writes state in `/persist`, `/var/lib/nixos` and a home; this version's `example` is installed with `switch-to-configuration boot` and started; the machine-id, the user's uid and every file are still there (a home that this version starts wiping is found in the wiped home's snapshot, as [wipe-home.md](../how-to/wipe-home.md#turn-it-on-for-a-home-in-use) says), `feanor doctor` loses no file and sees no failed unit but the `home-manager-<user>` services, which never start on the store the test shares over 9p, and the `systemd-boot-check-no-failures` they fail; Secure Boot and TPM2 are left to `feature-rollback-secure-boot`. The base is the `migration-base` input: in a PR, `ci-build --base` overrides it with the PR's base commit, on a push with the commit before the push (a push that creates the branch has none and keeps the locked input), in the repository the run belongs to; locally it is upstream's `main` as locked. `init` leaves the input in a fork, since CI overrides it there |
| `feature-migration-without-disk` | always, on `x86_64-linux` | a minimal machine without `disk`, as this version or as the base, gets no `feature-migration` and the flake still evaluates, so an `example` without `disk` keeps `nix flake check` green |
| `guided-installer` | while the `example` host exists, on `x86_64-linux` | a VM boots the guided ISO with a second one as its only network: a DHCP server and a binary cache. In English, the answers up to the summary leave the disk blank; in French on an AZERTY keyboard, they install the machine, whose passphrase and password are then typed on that keyboard. The installed system must be the one `tooling/installer/_guided-machine.nix` builds, since the cache holds nothing else: when a change to `example` or to what the installer writes breaks that, the log names the derivations it wanted to build |
| `init` | while the `example` host exists | `nix run .#init` turns a copy of the flake into a fork that evaluates and passes `feanor check-docs` ([below](#what-init-proves)) |
| `example-hosts` | while an example host exists, on `x86_64-linux` | every example host has a line, enabled or commented out, for every profile, feature, hardware module and app upstream ships |

### What `init` proves

On copies of a short fixture checkout, the Rust tests of `feanor init` (`rust-tests`) prove that it:

- writes a host and a person that parse, with the answers and features asked;
- removes the examples and renames the example person in the hosts it keeps;
- refuses to overwrite a host or a person;
- writes the same new deploy signing key in the hosts it writes and keeps, saves the private key in a 0600 file of a 0700 folder under `XDG_RUNTIME_DIR`, and prints only its path in the `gh secret set` and `shred -u` command;
- rewrites the README's links to the examples to the host and person it wrote.
- points `tooling/installer/_repository.nix`, the `upstream` remote of the machines the guided ISO installs, at a fork on GitHub or behind `https`, and leaves it alone otherwise;
- points the `flake = "github:` line of the hosts it keeps at the fork read from the `origin` remote, or comments it out with their `"auto-upgrade"` line when there is no `origin` or it is upstream.

On a copy of the flake, the `init` check runs `nix run .#init -- --yes` and proves the result parses and is formatted, its deploy key matches the signers of the host, and the `toplevel.drvPath` of every host left evaluates with the flake's locked inputs (`tooling/init/_call-fork.nix`: no fetch, no import from derivation), with docs that pass `feanor check-docs`, as the `docs` check does. A mistyped import, an account option of the wrong type and an unknown home-manager option in the person make it fail.

## Upgrades from the previous release

Every change is also tried as an upgrade. `feature-migration` installs the `example` host of the base revision and writes state. Then it installs this version for the next boot and checks that the state is still there once it started. In a fork without the `example` host, or whose `example` here or on the base does not import `disk`, the check does not exist.

## Releases that edit the examples

A release editing `hosts/example*` or `users/alice` gives every fork that removed them a modify/delete conflict on `nix run .#upstream`, which it settles by keeping them deleted. Keep those edits to what a new field or module needs, so the diff a fork reads shows what the new field looks like.

## Triaged issues and PRs

Every PR, from a person or an agent, closes an open issue that carries a type label (`bug`, `enhancement`, `documentation`, `maintenance`), `accepted` and an assignee, and carries a type label and an assignee itself. When it closes several, each open one must be triaged. The `linked-issue` job of `PR policy` checks it and lists what is missing. `nix run .#ci-pr-policy -- check <pr>` gives the same answer locally.

- **Exempt**: PRs opened by the release App (release PRs, `update-flake-lock`) and by Dependabot, whose PRs merge on their own. The check reads the App that opened the PR, never the branch name: a person who opens a PR from `chore/update-flake-lock` follows the rule, and so does any other bot.
- **The link**: `Closes #N`, or another [closing keyword](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue) of GitHub, in the PR body. GitHub reads them only on a PR into the default branch, `main`, so the policy reads the body itself, and `triage` closes the issue once the PR lands on `develop`. On a hotfix into `main`, GitHub closes it. An issue linked from the sidebar only does not count.
- **When the issue changes**, `triage` reruns the last `PR policy` run of each open PR that closes it. GitHub refuses to rerun a run older than 30 days, or more than 50 times: `triage` then fails and names the PR, and any edit of the PR starts a new run.
- **From which branch**: `PR policy` runs from the PR's merge commit, so it applies as soon as it is on the PR's base branch. The issue events of `triage` always run from `main`, so a change to them waits for the next release. A PR in conflict with its base gets no run until the conflict is solved.

`linked-issue` is required on both branches: by the `main` ruleset, and on `develop` by a ruleset of its own, `develop linked-issue`, so that its bypass never lifts the ban on force pushes and deletion. Both let the bot App through, since `sync-develop` pushes to `develop` and `release` to `main`. The one on `develop` also lets the repository admin through, to push the resolution of a [sync conflict](../how-to/ci.md#when-the-sync-conflicts); that is its only normal use.

## Badges and boot time of upstream

`ci-badges` reads the boot time of `BADGE_HOST`, `example` by default, and falls back to the first host with a boot test. The boot time badge of the README shows the last value measured on `main`, measured in a CI VM.
