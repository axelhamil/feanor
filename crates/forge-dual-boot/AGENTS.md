# AGENTS.md

- `sync` always exits 0, whatever its `SyncError`: it runs as a hook of the boot loader install, which must never fail because Windows is missing or its disk is unreadable.
- `install-beside-windows` never writes a partition of Windows nor its content: it creates one partition in free space and changes only the GPT name of the ESP.
- `wipefs` comes last, once both partition labels resolve to partitions of the chosen disk: a label left on another disk would send it there.
- An interrupt prints nothing and exits 128+n. Every other `BesideWindowsError` comes after an empty line, printed by `install`, since the binary root prints the error itself.
