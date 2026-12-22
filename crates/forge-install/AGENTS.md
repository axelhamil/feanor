# AGENTS.md

- A passphrase or a password stays in `Zeroizing` and goes to its command by stdin or by a 0600 file, never in an argument, a message or an error.
- `Release` removes the passphrase file and the target link, unmounts `/mnt` and closes the LUKS device on every way out of `apply`, a signal included. So the root builds `Machine` without a flag: the terminal carries it, and `Session` checks it after each command.
- `Error::is_silent` lists the stops that print nothing: a step that ran and failed already said why on the terminal, and its exit code is forwarded. One that could not start is a `StepNotRun`, which is printed. Every other error comes after an empty line, printed by `install`, since the binary root prints the error itself.
- Nothing is written before the confirmation: every refusal belongs in `prepare` or before it.
