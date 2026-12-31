# AGENTS.md

- Every type here is a format read by another program or an older version: forks answer the plugin contract, `state.json` and `history.tsv` outlive the `feanor` that wrote them, and a deploy commit is read by machines not upgraded yet. A change keeps old files readable, and one to the plugin contract updates `docs/reference/feanor.md`.
- An absent field of `state.json` or `history.tsv` is `None` here and empty text in the file; reading `state.json` accepts absent, `null` and `""`.
- A plugin's `contract` is checked before its other fields, so that a newer contract is reported as such and not as invalid JSON.
- Parse from bytes or text and render to text: the caller does the IO.
- `mirror-urls.json` says which git URLs auto-upgrade accepts, for `update.mirrors` (the NixOS module, at evaluation) and for the `origin` of a checkout (`urls.rs`, at run time). Its patterns match the whole URL and stay in the syntax POSIX ERE and the `regex` crate share: no `\d`, no `(?:`, no lazy quantifier. `scpLike` counts only for a URL without `://`, and its groups 2 and 3 are the host and the path. Both sides are tested on `tests/fixtures/mirror-urls-examples.json`: add a URL there first.
