# Automatic attached-agent changes

Attached agents apply authorized design edits without asking the user to accept each proposal. The existing agent access level still controls which operations are allowed. Explicit preview requests remain previews, and ordinary design changes remain in undo history. The run card groups an agent's changes for review and undo; a new agent session starts a separate run.

The app executes permitted saves, project and version-control operations, render output, and plugin operations without the former per-operation approval prompt. Scripts still use their existing transaction and permission checks. In particular, a script cannot write an output after changing its parked design in the same run: it must finish the edit and make the output in a later call, so that an output does not represent an uncommitted design. File writes cannot generally be undone through design history.

The proposal interface remains for plugins started by the person in the app and for compatibility with existing proposal state. The old agent mode value is retained for compatibility but no longer requests approval for attached-agent changes.

## Verification status

The app test targets passed `cargo check`. Self-contained attached-script and export tests passed. The two legacy-mode design and save tests could not run because this environment has no `D:/kelvin/ref/kicad/demos` corpus. Other older attached-agent tests still assume proposals wait for acceptance and need to be updated and run against that corpus. The visual interaction and full app test suite have not been verified.
