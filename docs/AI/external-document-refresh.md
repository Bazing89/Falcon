# External MCP document refresh

Kelvin can refresh a board or schematic changed by an MCP client without replacing the open app state. This keeps the active editor shell and integrated terminal sessions available while the affected design view updates.

## Update paths

An attached client started with `kelvin mcp --attach` sends calls to the app's live engine. The app previews edits and, after acceptance, applies them to that engine and refreshes the affected view.

A standalone MCP client started with `kelvin mcp PROJECT` owns a separate headless engine and writes its changes to the project files. When Kelvin detects a changed board or schematic on disk, it reloads that document into the open engine. If the open design has unsaved work, Kelvin keeps the reload behind its existing save or discard decision.

## In-place reload behavior

- A clean external change to a `.kicad_pcb` or `.kicad_sch` file refreshes automatically.
- A board change rebuilds board connectivity and board-derived indexes, then refreshes the board view.
- A schematic change reloads its hierarchy and refreshes schematic-derived state and the schematic view.
- When both document types changed, both views refresh in the same open app state.
- The app does not switch projects or reinstall its shell for these document changes. The current view and camera, terminal drawer, and terminal processes stay with the open session.
- If parsing or loading fails, the current in-memory document remains available and Kelvin reports the reload error.
- Reloading an external document clears engine undo and redo history so an old command cannot restore stale file contents.

Changes to other project files continue through the project reload path. A reload initiated from another Kelvin project tab continues to use the existing shared-tab decision flow.
