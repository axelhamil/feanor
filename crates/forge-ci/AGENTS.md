# AGENTS.md

- The subcommands are the steps of one pipeline. They share four modules and never import each other: `model` (the formats they exchange), `jobs` (what Nix evaluates), `results` (reading a results dir), `badges_branch` (the `badges` branch, which also holds the flaky history). `CI_SHARED` in `forge/tests/layering.rs` is that list; code a single subcommand uses goes in its own folder, its file IO in the `infra.rs` of that folder.
- `model` stays pure. `src/commands/mod.rs` of the binary reads every environment variable into the `Environment` of the subcommand, as text: a subcommand parses it where its refusal belongs (`promote` only after the commit is found).
- An error's text is the whole line, program name included (`ci-plan: ...`), and `main.rs` prints it as is: usage texts, the flaky history and a check that does not evaluate have no such prefix.
- Exit codes other than 0, 1 and 2: `badges read` exits 3 when the branch or the file does not exist, and 1 when the fetch failed (`docs/reference/ci.md`); `promote`, `closure-diff`, `mirror` and `pin-kernels` forward the code of a child that already showed its error, `boot-time` that of `nix eval`.
- `boot-time`, `closure-diff`, `mirror` and `pin-kernels` take plain clap fields and clap's usage text; the older subcommands parse their own words. `MIRROR_TOKEN` reaches git by the name of a variable, never on argv.
- `report` reads its JSON leniently, in `report/inputs.rs`: a field of the wrong type is absent, so a broken result still gives a report. `promote` and `badges` read the same files strictly, through `model::CheckResult`.
- `report/view.rs` decides what the report says and `report/sections/` holds every text; a section never reads `Inputs`.
- `badges reproducibility` reads the verdicts back from the markdown `reproducibility` printed: `model/verdict.rs` writes and parses these lines, so a wording change is a format change.
