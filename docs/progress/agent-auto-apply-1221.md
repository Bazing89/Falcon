# Attached agent auto-apply · 21 December 2026

The app's default attached-agent mode is now `ApplyThenReview`. Validated PCB and schematic edits apply to the open design without an Accept click. A CLI `save` in this mode writes the changed design files through the existing checked-save path. The run remains grouped for review and undo in the open design. Undo after a disk save changes the open design, but does not rewrite the files. Explicit `Review` mode still stages edits and saves as proposals.

Other attached file writes, such as plugin outputs, still require approval because they overwrite disk state and cannot be restored by the engine's undo history. Standalone CLI sessions continue to apply commands to their in-memory design and save only when asked.

The CLI attached-session description now explains immediate design edits and saves, run undo, and approval for other file writes.

Verification attempted with `cargo test -p kelvin-app shell::attach::tests::the_default_agent_mode_applies_design_edits_without_a_proposal -- --exact`. Compilation passed. The test could not run because this machine has no `D:/kelvin/ref/kicad/demos/pic_programmer` fixture. The test remains in place for a machine with the corpus. Other workspace changes were already present and left untouched.
