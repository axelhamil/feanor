# AGENTS.md

- `docs/reference/feanor.md` is the contract with the programs of a fork, its texts and limits included; `feanor-contracts` parses what they print.
- A name is checked before it is joined to a directory: without that, `feanor ../x` would run a program outside the search path.
- Describing and checking run a fork's program under a time and output limit. The real call replaces `feanor` (`infra/exec.rs`), so the terminal, the signals and the exit code are the program's own.
- What goes wrong in a fork's doctor is a `ForkProblem`, a line of the report, and never an error of `feanor doctor`: one broken command must not hide the other checks.
