# Long runs and unsaved work

This page covers `falcon mcp`. A server attached to the app (`--attach`) leaves both to the app.

## Arguments of `do`

| Argument | Meaning | Default |
| --- | --- | --- |
| `wait` | Positive whole seconds to wait for a reply. Values above 300 wait for 300 seconds. The work limit stays separate. | 45 seconds, extended by a longer explicit limit up to 300 seconds |
| `limit` | Seconds the run may take, 1 to 900. | 120 |
| `job` | A job id. The call reports that job and runs nothing. | |
| `from` | With `job: "r1"`: byte offset into a kept script result. | 0 |
| `select` | With code or a result ID, one path or an ordered list of up to eight paths. | Whole result |
| `stop` | With `job`: stop it and keep what is checked. | |
| `drop_copper` | With `job` and `stop:true`, drop the copper laid by that run. | false |
| `recover` | Use `"load"` to inspect an earlier draft. Use `true` to check and save an ordinary draft whose files are unchanged. | |

## Jobs

A run that is not done after `wait` seconds answers early:

```
job: j3
state: running
phase: Routing 20 of 150
elapsed: 46 s
design: busy until it ends; nothing else can be read or changed meanwhile
next: do {job: "j3", wait: 120} waits; do {job: "j3", stop: true} stops it and keeps what is checked
```

The server holds one design on one thread, so until the job ends every other tool call answers `the design is busy with job j3`. `ping`, `tools/list` and notifications are answered as usual.

## Kept script results

The server keeps the last eight snapshots in the open project. A reply with a `result_id` such as `r1` lets you read the original data after edits without rerunning a script. Switching projects clears the snapshots. Falcon keeps ordinary results over 6,000 bytes up to 1 MiB. To choose a summary and its supporting data, return `falcon.brief(summary, details)` with up to 1 MiB of details. Return objects directly to preserve field access.

To read a single column immediately, use `do {code:"return falcon.footprints()",select:"/*/reference"}`. Use the returned `result_id` to select other fields later. For `falcon.brief` the paths address the details. If a path misses, read `selection_error` and check the edit and save status. The script already ran. Correct the path using the result ID alone. When a selection has a `next_from` offset, continue with the same ID and selection.

Use `do {job:"r1",select:"/review/findings/*/id"}` to read every finding ID in that snapshot. To read two columns together, use `select:["/review/findings/*/id","/review/findings/*/what"]`. Each path gives one result in request order. An array keeps its row order, including null values and empty groups. This only covers rows in the snapshot. Check the original query for pagination.

Paths use JSON Pointer escaping. Write `~1` for a slash and `~0` for a tilde. Falcon extends pointers with `*` on arrays. On objects, `*` still reads the field named `*`. If a field is missing, Falcon refuses the selection and names the first failing row for each bad path. No partial columns are returned.

Read a byte page with `do {job:"r1",from:0}`. Each page carries up to 6,000 bytes. Repeat the same selection with `from` set to `next_from` until that field disappears, then join the pieces before parsing the JSON.

`do {job: "j3"}` returns `state: done`, `stopped` or `cancelled` and then the reply of the call. The server keeps the last 8 runs that took more than 3 s, did not end well or went on in the background, 16 KB of each. A quick call has no `job` line.

A `notifications/cancelled` for a call that already answered with a job does nothing. Stop it with `do {job, stop: true}`.

## Limits and stops

If routing stops early, inspect `stopped` and `left`. A `continue` call uses the server’s retained request and the remaining connections. A report ID alone cannot resume routing. If the board or rules change, request a new route. After a stop, inspect the result and send `do {save: true}` separately to keep it. A script that exceeds its deadline rolls back its edits. Only a recovery copy written before interruption can survive process loss.

Use `continue_id` once, in the same session, within 30 minutes. The server keeps the original scope, layers and protected items. Only `max_seconds` can change on continuation. Use the next ID if another stop leaves work untried. A process restart can restore stored copper, but it cannot restore the live continuation.

For failed connections, `retry: true` on the initial routing request allows a different search order and up to three other combinations of shove and plane costs within the budget. Explicit settings stay fixed. The router can skip a retry when time is short. Read `retry.kept` and the remaining connections before deciding whether to save. A plain `falcon.apply("board.autoroute", options)` reports the routing summary. Add `return` only when you need the complete command result.

The script has 15 s past `limit` to report what the router did. A script's own work outside `falcon.*` calls still has 5 s of CPU time, which a loop that never ends reaches first.

Zone fill and DRC have no stop points yet.

## Recovery of unsaved work

After a `do` that changed a board or a sheet, the server writes a recovery copy to the project's local history, at most once every 10 s, and writes the last one when its input closes. It follows the auto-backup settings: with auto-backup off, no copy is written.

The next `open`, or the first `do`, of that project says what is there:

```
next: "an earlier session left unsaved work; do {recover: 'load'} reads it and writes nothing, open with discard: true drops it"
recovery:
  autosaved: "2026-Dec-10 10:35:25 UTC"
  files[1]: board.kicad_pcb
```

Start with `do {recover: "load"}`. Inspect the draft and use `do {save: true}` to keep it after checks. A draft whose source changed on disk is for inspection only. An unfinished route always requires a separate save. For an ordinary draft on unchanged files, `do {recover: true}` combines loading and checked saving. Use `discard: true` only when you intend to lose that work.

A killed process keeps the last copy it wrote. Changes made less than 10 s after that copy are missing from it unless a later `do` ran.

## No MCP tasks

The server does not implement `tasks/*` (SEP-1686). It is experimental, no client is shown to act on it, and it assumes a server that stays usable while a task runs. This one does not: one thread owns the design.

## Where Falcon goes beyond the specification

1. The model gets the phase of a run: Claude Code shows progress notifications to people only, so a poll result is the way for the model to see them.
2. A reply the client never received is kept and can be asked for again.
3. `stop` and `limit` are arguments an agent can send, because an agent cannot send `notifications/cancelled`.
4. A session's unsaved work outlives its process.
