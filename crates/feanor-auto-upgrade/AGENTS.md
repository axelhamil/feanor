# AGENTS.md

- It runs as root on a timer, over sources it does not control. `app/trust.rs` opens the checkout, its `.git` and its `config` once, without following a link, and git reads the opened file through `/proc`: a path checked then opened again could be swapped in between.
- What the running system says of itself is text, not a `Revision`: it may be empty, end with `-dirty` or be any string the host set. `decide` judges it first; only what parses as a `Revision` reaches git.
- A deploy commit is a promotion (`deploy <host>: checks passed for ...`) whose last parent is the `main` commit it carries. `feanor-ci promote` writes that subject and `app/history.rs` reads it, both from `promotion_prefix` of `feanor-contracts`: a wording change breaks every machine not upgraded yet.
- `state.json` is written beside and renamed, before its row of `history.tsv`: a reader never sees half a state. An error that stops the run records nothing and exits 1; every other end is an `Outcome` with a row.
- A rebuild log that could not be written whole is never read as a cache miss, so the run fails instead of waiting for a cache that is not the cause.
- `CURRENT_REV`, `NEXT_REV` and `NEXT_DID_NOT_START` replace what the machine says, for the VM checks: the binary root reads them.
