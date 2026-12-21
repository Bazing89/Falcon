# Toolbar beside Layers handoff

## Goal
Move the board editor toolbar from its floating bottom position to a vertical strip beside the Layers panel. Place the strip immediately on the canvas side of the left dock. Preserve current board and footprint tool behavior, ordering, menus, shortcuts, plugin actions, and the active tool state.

## User-task framing
Board editors frequently switch between layer and editing tool while working. Keep those decisions adjacent and leave a clear, stable canvas.

## Design decision
This changes the approved bottom-palette placement in `docs/design-bar.md` and task 2 of `docs/plans/2026-12-14-editor-ux.md`, in response to the owner's latest direction. Maintain stable tool bounds when active tools change. Keep the strip from overlapping the Layers panel or right Checks panel. Do not let pointer events over it place copper.

## Likely implementation surface
- `crates/app/src/shell/board_strip.rs` creates the board and footprint toolbar and delegates vertical placement to `view_strip::left_column`.
- `crates/app/src/shell/view_strip.rs` owns palette item construction and bottom placement.
- `crates/app/src/shell/frame.rs` computes the focused canvas and dock geometry.
- `crates/app/src/shell/dock.rs` builds the left dock and Layers panel.
- `crates/app/src/shell/toolbar_strip_tests.rs` and `crates/app/src/shell/menu_reach_tests.rs` cover toolbar behavior.

## Verification to complete
Run focused toolbar and menu-reach tests, checking the number of matched tests. Capture and inspect board states for selection, context menu, toolbar, and layer menu at wide and narrow sizes in light and dark themes. Check custom tool order, hidden active tool, long labels, resize behavior, keyboard focus, and that toolbar clicks cannot create copper. Report snapshot paths, observed results, failures, and any untested desktop-only paths. Follow machine-specific build and scratch rules in `AGENTS.md`.

## Delegation status
Two analysis agents reviewed the layout and design constraints. An implementation agent tried an initial placement change, then reported the vertical layout as incomplete. The orchestrator completed the vertical layout and fit reserve in the shared checkout. This environment does not offer the repository-mandated Sonnet 5.5 model or `delegate_task` lane mechanism, so there is no independent implementation lane. Keep edits away from the pre-existing untracked `package-lock.json`.

## Implementation and checks

The implementation is present in `crates/app/src/shell/board_strip.rs`, `view_strip.rs`, `frame.rs` and `stage.rs`. Board tool controls now use a compact vertical rail at the focused canvas's left edge. The footprint editor keeps its bottom palette. The canvas fit adds a left reserve so fitting a board does not place geometry behind the toolbar. Other editor strips continue using the existing horizontal layout.

- `cargo check -p kelvin-app --bin kelvin-app` passed on 2026-12-20 using `CARGO_TARGET_DIR=C:/kelvin-build/target-dev`.
- `cargo test -p kelvin-app --bin kelvin-app toolbar_strip_tests` compiled and matched 5 tests. One passed. Four failed because `D:/kelvin/ref/kicad/demos/pic_programmer` is absent.
- The first lib-filter attempt matched 0 tests and is not counted as verification.
- A `cargo build -p kelvin-app --bin kelvin-app` was blocked at final replacement because `C:/kelvin-build/target-dev/debug/kelvin-app.exe` was locked (`Access is denied`, OS error 5). I did not stop any process.
- No scene PNG or live input replay was inspected. This agent runs outside the user's desktop session. The interaction proof, design grade, light/dark/narrow snapshots and desktop keyboard/accessibility paths remain unverified.
- The repository-wide `cargo fmt --all -- --check` reported broad existing formatting differences. It was interrupted before changes could be written. No repository-wide formatting was applied.

The repository requires delegation through `delegate_task` with Claude Sonnet 5.5, which is unavailable in this environment. Two available agents performed independent analysis. The initial implementation agent only moved the existing horizontal strip, so the orchestrator completed the vertical layout and fit-reserve changes. Do not treat its work as an independently implemented or reviewed lane.


## Original toolbar sizing follow-up

The vertical rail matches the AI harness branch reference at `Feature/Test-AI-Harness` commit `bf2e452a0`: a 36 pt rail with the configured 28 pt icon controls, icon-only tool groups with names on hover and keyboard focus, and a More menu for vertical overflow. The footprint editor keeps the bottom palette. `cargo check -p kelvin-app --bin kelvin-app` passed after this sizing adjustment. Visual confirmation is still pending because the app executable could not be replaced while locked.

## AI harness branch reference

The compact layout follows `Feature/Test-AI-Harness` at `bf2e452a0` (`Preserve current AI harness changes`): a 36 pt side rail using the configured 28 pt icon buttons, icon-only tool groups, tool labels on hover/focus, and a More menu for vertical overflow. Board editing uses the left rail. The footprint editor keeps its bottom toolbar. The branch also has a drag handle and toolbar-top preference. Those controls are not present in this checkout's dock model, so this change matches the compact rail layout and sizing while keeping the toolbar fixed at the requested left-side location.

