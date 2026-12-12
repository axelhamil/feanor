# drv-unchanged Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Migration lot 1, "Guardrail first": a PR check that fails when the `toplevel.drvPath` of an example host differs from the PR base's, unless a commit of the PR declares the change.

**Architecture:** A `writeShellApplication` script `drv-unchanged` evaluates, for each host of the current system, `toplevel.drvPath` at the base revision and at the working tree, both through `extendModules` with `system.configurationRevision` forced to one constant. A new `drv` job of `check.yml` runs it on the PR, uploads its Markdown, and `ci-ok` waits on it. `ci-report` prints it. No other behavior changes.

**Tech Stack:** Nix (`writeShellApplication`, `scriptCheck`), GitHub Actions, Rust `forge-ci` with insta snapshots.

**Spec:** `docs/maintenance/explicit-composition-design.md` (Decisions, "The guardrail"; Migration lots, lot 1).

## Global Constraints

- No comments in `.nix` and `.sh` files; code, docs and commits in English; no em dash or en dash anywhere.
- Scripts under about 20 lines stay shell, under `modules/flake/ci/`, run with `nix run .#<name>`. Workflows only chain one-line calls.
- `git add` every new file before any `nix` command.
- Conventional Commits, signed, lowercase subject of at most 72 characters; stage files one by one.
- Machines do not change: no module under `modules/features`, `apps`, `hardware`, `profiles` or `users` is touched.
- `nix run .#forge -- check-docs` passes; every page under `docs/` is linked from `docs/README.md`, and `docs/maintenance/` is exempt from the "names a fork lacks" rule (`crates/forge/src/check_docs/names.rs:42`).

## Findings the tasks rely on

- The PR closure job: `.github/workflows/check.yml:104-136`, matrix `needs.plan.outputs.closures` (from `flake.ci.closureMatrix`, `modules/flake/ci/default.nix:80-83`, one entry per system with hosts), `BASE_SHA` is `github.event.pull_request.base.sha`, it runs `nix run .#closure-diff -- "$BASE_SHA"` and uploads `closure-<system>.md`. `closure-diff.sh` reads the base as `git+file://$PWD?rev=$base_rev` and lists hosts from `.#ci.hosts.$system`.
- `ci-report` (`crates/forge-ci/src/report/mod.rs:98-141`) concatenates every `closure-*.md` of the results dir inside a `<details>`. The `report` job downloads `closure-*` (`check.yml:213-217`) and lists its `needs` at `check.yml:178`.
- `ci-ok` needs `[lint, plan, build]` (`check.yml:335`) and fails on `failure` or `cancelled` only, so a job skipped on `push` is harmless.
- `system.configurationRevision` defaults to `self.rev or self.dirtyRev or null` (`modules/features/base/update/default.nix:79`), so toplevel differs between revisions. `helpers.testRevision` (`modules/flake/helpers/vm-check.nix:52`) forces `"test"` through `extendModules`; the guard does the same with its own module, which needs nothing on the base side because `extendModules` exists on every `nixosSystem`.
- Measured: `nix eval --raw .#nixosConfigurations.example.extendModules --apply '...toplevel.drvPath'` takes 7.8 s warm, so three hosts on two revisions fit in a minute. Specialisations live inside `toplevel` (`specialisation` is built by the parent's `extendModules` chain), so they are covered; Task 3 proves it.
- `migration-base` (`flake.nix:66`, `helpers.baseFlake`, `modules/flake/helpers/base-flake.nix`) is a locked input of upstream's `main`, overridden by `ci-build --base` only for checks that name a `baseInput`. It is not reused: a lot's base is the PR's base commit (`develop`), not `main`, and `drv-unchanged` is a plain script, not a check that builds, so it takes the revision as an argument, like `closure-diff`. The spec's phrase "against `migration-base`" is read as "against the base revision"; Task 6 corrects the spec.
- Measured during Task 3: the `forge` package (`modules/flake/rust/default.nix`) builds from the source of the whole `crates/` workspace, snapshots included, so any change under `crates/`, even to `forge-ci` alone, changes `forge` and with it every host's toplevel. Task 5 therefore changes every host derivation, and its commit carries a `Drv-change:` trailer. A per crate source filter would end that coupling; it is left to its own ticket.
- Docs placement: `docs/superpowers/` would be an orphan page for `check-docs` (index rule, `crates/forge/src/check_docs/index.rs`) and would fall under the names rule, so plans live in `docs/maintenance/plans/`, linked from `docs/README.md`.

## Decisions

- **Declaration mechanism: a commit trailer `Drv-change: <reason>`** in any commit of `<base>..HEAD`. It travels with the PR, reruns on every push (a label or PR body edit would need extra `pull_request` event types and a rerun of the whole pipeline), works locally with the same command, and leaves the reason in history. Read with `git log --format='%(trailers:key=Drv-change,valueonly)' "$base_rev..HEAD"`.
- **A new host counts as a change** (needs the trailer); a host that fails to evaluate on either side fails the script.
- **Exit codes:** 0 when every host is unchanged or the change is declared, 1 when a change is undeclared or an evaluation fails, 2 on usage.
- **Output** (stdout, Markdown, also the artifact `drv-<system>.md`): `### Derivations (<system>)`, then one line per host `- <host>: unchanged`, `- <host>: changed` or `- <host>: new host`, then one closing line: nothing when all unchanged, `Declared: <reason>` when declared, or the static sentence telling how to declare when not.

## Review Focus

- Base older than the guard (no `ci.hosts`, a host absent on the base): the host list comes from the working tree; a host missing on the base is "new host", not an eval crash (test 3).
- A host that does not evaluate on the base: exit 1 with the nix error on stderr, never a silent "unchanged" (test 5).
- `Drv-change` trailer on a commit of the PR, and none: declared exits 0 with the reason, undeclared exits 1 (tests 2, 4).
- Self against self: every host unchanged even though `dirtyRev` or `rev` differs (Task 3 real eval, test 1).
- Unstaged new files are invisible to nix on the working tree side: the usage text says to `git add` them (Task 2 step 3).

---

### Task 1: Commit the spec and this plan

**Files:**
- Modify: `docs/README.md:48-49` (maintenance list)
- Add: `docs/maintenance/explicit-composition-design.md`, `docs/maintenance/plans/2026-12-12-drv-unchanged.md`

- [ ] **Step 1:** Add two bullets after the CI bullet of `docs/README.md`: `[Explicit composition design](maintenance/explicit-composition-design.md): the migration off the registry, lot by lot.` and `[drv-unchanged plan](maintenance/plans/2026-12-12-drv-unchanged.md): the plan of its lot 1.`
- [ ] **Step 2:** Run `nix run .#forge -- check-docs`. Expected: no finding.
- [ ] **Step 3:** Commit the three files one by one: `docs: add the explicit composition design and the plan of its first lot`.

### Task 2: The `drv-unchanged` script and its test

**Files:**
- Create: `modules/flake/ci/drv-unchanged.sh`, `modules/flake/ci/drv-unchanged-test.sh`, `modules/flake/ci/drv-unchanged-check.nix`
- Modify: `modules/flake/ci/default.nix:144-152` (package, next to `closure-diff`), `modules/flake/ci/_checks.nix:~60` (description of check `drv-unchanged`)

**Interfaces:**
- Produces: package `.#drv-unchanged` taking `<base rev or branch>`; check `drv-unchanged` (x86_64-linux, via `helpers.scriptCheck`, same shape as `modules/flake/ci/mirror-check.nix`, with `runtimeEnv.DRV_UNCHANGED = lib.getExe self'.packages.drv-unchanged`).
- Script contract: Decisions above. Runtime inputs `git`, `coreutils`, `gnugrep`; `nix` is the caller's, as for `closure-diff`, so the test's stand-in `nix` stays first in `PATH` (a `runtimeInputs` entry would be prepended before it).

- [ ] **Step 1: Write `drv-unchanged-test.sh`** with a stand-in `nix` first in `PATH` (as `pin-kernels-test.sh` does) and a throwaway git repo of two commits. The stand-in answers: `eval --raw --impure --expr builtins.currentSystem` with `x86_64-linux`; the host list with `example example-server`; the `hasAttr` JSON query with `true` unless `NIX_NO_HOST` names the host on a `git+file` ref; the `drvPath` query with `/nix/store/aaaa-<host>-<token>.drv` where `<token>` is read from `$FAKE/base` for a `git+file://` ref and `$FAKE/head` otherwise; `NIX_FAIL_BASE=1` makes the base query exit 1. Cases, each asserting exit status and output lines:
  1. tokens equal: exit 0, lines `- example: unchanged` and `- example-server: unchanged`, header `### Derivations (x86_64-linux)`.
  2. tokens differ, no trailer: exit 1, `- example: changed`, output contains `Drv-change:`.
  3. `NIX_NO_HOST=example-server`, tokens equal: exit 1, `- example-server: new host`.
  4. tokens differ and the second commit message ends with trailer `Drv-change: moves the host files`: exit 0, `Declared: moves the host files`.
  5. `NIX_FAIL_BASE=1`: exit 1, no `unchanged` line.
  6. no argument: exit 2 with `usage: drv-unchanged <base rev or branch>` on stderr.
- [ ] **Step 2:** `git add` the three new files, then `nix build -L .#checks.x86_64-linux.drv-unchanged`. Expected: FAIL (package missing).
- [ ] **Step 3: Implement `drv-unchanged.sh` (about 20 lines).** Resolve `base_rev` with `git rev-parse`, build `base_flake="git+file://$PWD?rev=$base_rev"` as `closure-diff.sh:2`, detect the system as `closure-diff.sh:10`, list hosts from `.#ci.hosts.$system`. Per host evaluate on both flakes with exactly:
  `--apply 'host: (host.extendModules { modules = [ ({ lib, ... }: { system.configurationRevision = lib.mkForce "pinned"; }) ]; }).config.system.build.toplevel.drvPath'` on `"$flake#nixosConfigurations.$host"`. Skip the base evaluation when `nix eval --json "$base_flake#nixosConfigurations" --apply "hosts: hosts ? \"$host\""` is `false`. Declared reason: first non-empty line of the trailer query above. Every evaluation failure sets the status to 1 and writes nothing for that host.
- [ ] **Step 4:** Add the package to `default.nix` and the description to `_checks.nix` (`"the toplevel derivation of each host is compared with the base revision's, a change needs a Drv-change trailer, a new host or a failed evaluation fails"`). `git add`; rerun the check. Expected: PASS, then `nix fmt` leaves nothing.
- [ ] **Step 5:** Commit `ci: add drv-unchanged, the toplevel derivation guard`.

### Task 3: Prove it on real evaluations

No file changes; the output goes into the PR description.

- [ ] **Step 1:** `time nix run .#drv-unchanged -- HEAD`. Expected: exit 0, three hosts (or the hosts of this system) `unchanged`, well under 2 minutes.
- [ ] **Step 2:** `nix run .#drv-unchanged -- HEAD~1`, where HEAD~1 is the commit before Task 2 (script and docs only). Expected: exit 0. If a host reports `changed`, a store path of the whole flake source reaches the system: find it (`nix-diff` of the two drvs) and report it as a blocker to the maintainer, since the guard would then fail every lot.
- [ ] **Step 3:** On a scratch branch (not pushed), change `time.timeZone` of `modules/hosts/example` and commit. Run against the commit before: expected exit 1 with `example: changed`. Amend the message with `Drv-change: test` trailer: expected exit 0 with `Declared: test`.
- [ ] **Step 4:** Specialisations: on the scratch branch, change a value inside a `specialisations.<name>` of a host that has one (if none of the three has one, build a throwaway one); expected `changed` for that host only. Delete the branch.

### Task 4: The `drv` job and `ci-ok`

**Files:**
- Modify: `.github/workflows/check.yml` (new job after `closure`; `report.needs` at 178 and a download step after 215; `ci-ok.needs`)

- [ ] **Step 1:** Add job `drv`: `needs: plan`, `if: github.event_name == 'pull_request' && needs.plan.outputs.closures != '[]'`, name `drv (${{ matrix.system }})`, matrix from `closures`, `runs-on: ${{ matrix.runner }}`, `timeout-minutes: 30`, checkout with `fetch-depth: 0` and `persist-credentials: false`, the pinned `install-nix-action` of the other jobs (no Cachix, nothing is built). Steps: `id: guard`, `continue-on-error: true`, env `SYSTEM`, `BASE_SHA`, `run: nix run .#drv-unchanged -- "$BASE_SHA" > "drv-$SYSTEM.md"`; upload-artifact `drv-${{ matrix.system }}` of that file with `if: always()`; last step `if: steps.guard.outcome == 'failure'`, `run: exit 1`.
- [ ] **Step 2:** Add `drv` to `report.needs`, a `download-artifact` step with `pattern: drv-*`, `path: results`, `merge-multiple: true` (same SHAs as the closure one), and `drv` to `ci-ok.needs`.
- [ ] **Step 3:** `nix run nixpkgs#actionlint`. Expected: clean. `nix flake check --no-build` passes.
- [ ] **Step 4:** Commit `ci: fail a PR that changes a host derivation without declaring it`.

### Task 5: The report shows it

**Files:**
- Modify: `crates/forge-ci/src/report/mod.rs` (new `derivations(dir)` collecting `drv-*.md` like `closures` at 98-113, and `with_derivations(report, text)` appending the text un-collapsed before the closure details; called in `run` at 161)
- Test: `crates/forge-ci/tests/report.rs`, snapshots under `crates/forge-ci/tests/snapshots/`

**Interfaces:**
- Consumes: files `drv-<system>.md` in the results dir (Task 2's stdout).
- Produces: unchanged report when no `drv-*.md` exists.

- [ ] **Step 1: Write the failing tests** `a_changed_derivation_is_listed_before_the_package_changes` (writes `drv-x86_64-linux.md` with `### Derivations (x86_64-linux)\n\n- example: changed\n\nDeclared: moves the host files\n`, asserts the snapshot `derivation-changed` and that the line precedes `Package changes per machine`) The existing `a_green_run_lists_every_check_and_the_package_changes` already writes no `drv-*.md` and asserts the `all-green` snapshot, so it proves a run without derivations is unchanged; no second test is added. The `report` job runs `ci-report` from the PR base (`ref: base.sha`), so the section shows in PR comments once this lot is on `develop`.
- [ ] **Step 2:** `cargo nextest run -p forge-ci report` from `nix develop` in `crates/`. Expected: FAIL.
- [ ] **Step 3:** Implement `derivations` and `with_derivations`, no unwrap; reuse `results::files_with(dir, "md")`.
- [ ] **Step 4:** `INSTA_UPDATE=always cargo nextest run -p forge-ci`, review the one new `.snap`, `cargo clippy --all-targets`. Expected: PASS, no other snapshot changed.
- [ ] **Step 5:** Commit `ci: show the derivation guard in the report`.

### Task 6: Docs, ROADMAP, ship the lot

**Files:**
- Modify: `docs/reference/ci.md` (Workflows list at 7-20 gets the `drv` job; the `Checks of the CI scripts` table at 96-103 gets a `drv-unchanged` row; the local table at ~211 gets `nix run .#drv-unchanged -- <base rev or branch>`), `docs/how-to/ci.md` (report section: the derivation lines and the `Drv-change:` trailer), `AGENTS.md` (Commands table row), `ROADMAP.md`, `docs/maintenance/explicit-composition-design.md` (lot 1 and Decisions: "against the base revision of the PR", not `migration-base`), `docs/maintenance/ci.md` if it lists PR jobs.
- [ ] **Step 1:** ROADMAP: add to Shipped `**57. Derivation guard**` with the checks that guard it; add to Planned, in the spec's order, one row per remaining migration lot (explicit composition root, kit out of the global config, modules as plain modules, hosts and users as modules, fork tooling on the new format, registry removed, layout and boundaries) as `58.` to `64.`, each with guardrail `drv-unchanged` plus the checks the spec names; renumber the hotfix lane and triage lots `65.` and `66.`.
- [ ] **Step 2:** Update the docs above; run `nix run .#forge -- check-docs`. Expected: no finding.
- [ ] **Step 3:** Full proof: `nix fmt` (no change), `nix flake check --no-build`, `nix build -L .#checks.x86_64-linux.drv-unchanged`, `nix run nixpkgs#actionlint`, `nix eval --raw .#checks.aarch64-linux.drv-unchanged.drvPath` is not expected to exist (x86_64 only), `nix eval --json .#ci.closureMatrix` unchanged.
- [ ] **Step 4:** Commit `docs: ship lot 57, the derivation guard`; open the PR into `develop` with Task 3's outputs in the description.

## Revision after review

The maintainer's decisions after the first review, applied on top of Tasks 1 to 6:

- **Blocking only for refactors.** The `drv` job reads the PR title from `PR_TITLE` (set from `github.event.pull_request.title` in `env:`). An undeclared change fails only when the title is a `refactor` Conventional Commit (`refactor:` or `refactor(<scope>):`, with or without `!`); any other PR (lock update, release, upstream merge, feat, fix) gets the report without failing. Without `PR_TITLE`, as locally, the command is strict. The `Drv-change: <reason>` trailer stays the way out for a refactor.
- **Base.** The job runs `drv-unchanged HEAD^1 --commits HEAD^1..HEAD^2` on the checked-out merge commit (`fetch-depth: 0`), not against `pull_request.base.sha`, so a base that moved after the event is not charged to the PR.
- **Rust.** The script and its shell test were over the ~20 lines AGENTS.md allows (lot 50): `forge-ci drv-unchanged` replaces them, packaged by `helpers.forgeCommand`, with insta snapshots in `crates/forge-ci/tests/drv_unchanged.rs`; `drv-unchanged.sh`, `drv-unchanged-test.sh` and the `drv-unchanged` script check are deleted.
- **Evaluation failure.** A host that does not evaluate on either side shows as `- <host>: evaluation failed` and fails the command whatever the title.
- **Numbering.** The guard is lot 57; the other migration lots are 58 to 64; hotfix lane and triage become 65 and 66.
- **`forge` built from every crate** stays as is, listed under Later in `ROADMAP.md`; the commit that touches `forge-ci` carries a `Drv-change:` trailer.

## Self-review

- Spec coverage: guardrail definition, pinned revision, specialisations, base comparison, declaration, closure-diff proof (the report keeps the closure details), ROADMAP and local run are each in a task. "No other change" holds: only `ci/`, workflow, forge-ci report, docs.
- Open risk: a `${self}`-based store path in some host would make every lot fail (Task 3 step 2 catches it before the PR). Cross-system: `example-pi` evaluates on the `aarch64-linux` runner only, as `closure` does.
