# AGENTS.md

- Every type here is a format read by another program or an older version: forks answer the plugin contract, and `state.json` and `history.tsv` outlive the `forge` that wrote them. A change keeps old files readable, and one to the plugin contract updates `docs/reference/forge.md`.
- An absent field of `state.json` or `history.tsv` is `None` here and empty text in the file; reading `state.json` accepts absent, `null` and `""`.
- A plugin's `contract` is checked before its other fields, so that a newer contract is reported as such and not as invalid JSON.
- Parse from bytes or text and render to text: the caller does the IO.
