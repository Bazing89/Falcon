# Falcon MCP server: cancel, progress, annotations

The `falcon mcp` server speaks MCP 2025-06-18 over stdio: JSON-RPC 2.0 messages, one JSON object per line, ended by a line feed, on stdin and stdout. Start it in the project folder: `do {path:"."}` opens the project there. One call runs at a time. Up to 16 requests can wait in arrival order. The server handles `ping`, `tools/list` and cancellation immediately. An overflow returns `-32000` and the request does no work.

Send independent reads together. For edits that depend on earlier results, batch them in one script or wait for each result. A failed edit can leave a queued save pending. Cancelling a waiting request removes it. Cancelling an active edit also refuses queued calls that could write. When a call returns a running job, poll or stop that job before sending more edits.

## Editing a title block

`falcon.apply("board.set_title_block", {revision:"E"})` updates the revision and preserves the title, date, company and comments. Use an empty string to clear a field. Scripts that previously relied on omitted fields being erased must now pass `replace:true`. KiCad's `SetTitleBlockInfo` IPC message still supplies all fields and replaces the entire block.

## Reading only what you need

For a picture after an edit, include `look:"R1"` to see a part or `look:true` for the design. A failed picture appears under `look_failed`. Read the edit and save status before deciding whether to retry.

Use `search {query:"falcon.find; type:Footprint; item.properties"}` to look up several names at once. Use `from` with the returned `next_from` to continue a long lookup. Use `do {code:"return falcon.footprints()",select:"/*/reference"}` to get just the references. Use `job` with the returned result ID to read other columns from the same snapshot.

In a shell, `falcon ax search 'items; item.properties'` works without a project. Run `falcon ax query setup --args '{"page":"constraints"}' --project path/to/board.kicad_pro --json` to read project settings. For `items` and `footprint.candidates`, `--from` and `--limit` count rows. Pass `next_offset` as `--from` on the next call. Keep the same project and filters. Avoid specifying different bounds inside `--args` and on the command line.

For library names only, use `falcon.lib.libraries({kind:"footprint", counts:false})`. This reads the tables without opening each catalog. Each page lists up to 40 libraries. Pass `next_from` as `from` to continue. Omit `counts` to get the size of each library or the reason it could not be read.

If you know the library, pass its exact nickname. For example, `falcon.lib.find("0603", {kind:"footprint", library:"Resistor_SMD"})` limits both the search and the count. A missing or hidden library gives zero hits and a reason in `unread`. Omit `library` to search every visible library.

For a single footprint library, use `falcon.query("footprint.candidates", {by_library:true, library:"Resistor_SMD", limit:5})`. The shell also accepts that query. Use `falcon.query("library.items", {kind:"footprint", library:"Resistor_SMD", limit:5})` for a library's own list. The read-only shell excludes operations such as `library.items` that can contact a library server. In scripts, pass `next_offset` back as `offset`.

## Cancelling a call

A client sends `notifications/cancelled` with the `requestId` of the running call. The server discards the call's job and sends no reply for that request. Discarding is not stopping: nothing of the call is kept where the command checks its job between steps.

What stops today:

- `board.autoroute` through the agent tools. The router checks the job between connections and stages, and a discarded run keeps none of its tracks, so the design is as it was before the call. `max_seconds` still applies on top, through the same job.
- A script stops between `falcon.*` calls only where the call it makes checks the job. JavaScript itself runs to its next `falcon.*` call.

What does not stop: every other command runs to the end, including zone fill and DRC until their owners add the job check. If such a call had already changed the design when the cancel arrived, the change stays. The next `do` or `open` reply then starts with a line naming the cancelled call, for example `call 3 was cancelled after it had changed the design; the change is still there. do {undo: "undo"} takes it back`. The server never undoes by itself, because a person attached to the app may have edited in between.

An agent with a running job ID can send `do {job:"j3", stop:true}` to keep checked work. Add `drop_copper:true` to drop it. See [long jobs and retained results](long-jobs.md).

Attached calls (the app holds the design) cancel differently: the cancel withdraws the proposal the call is waiting on, and the call returns the cancelled error to its caller inside the app. No MCP reply is sent either way.

## The attach wire

`falcon mcp --attach [PORT]` is one client of this wire. A script that holds the token can be another. The app listens on TCP at `127.0.0.1`, port 47913 unless `FALCON_ATTACH_PORT` says otherwise. It listens only while AI is on and the first-run steps are done.

The app writes a new token, 64 hex digits, to `attach-<port>.token` in the KiCad settings folder each time it starts to listen. On Unix only the owner can read the file. `falcon mcp --attach` takes `FALCON_ATTACH_TOKEN` when it is set and reads the file otherwise. A headless app takes its token from that variable too.

Each message is one JSON object on one line, ended by a line feed. A line that a client sends holds at most 4,194,304 bytes, and a longer one closes the connection.

### Fields a client sends

| Field | Line | Value |
| --- | --- | --- |
| `hello` | first | the agent's name, a string |
| `token` | first | the token, a string |
| `run` | first | the run ID that the app gave an agent it started (`FALCON_AGENT_RUN`); `null` or absent otherwise |
| `level` | first | `read`, `design`, `project` or `all`; lowers the level the person set and never raises it. A value that is not a string counts as none |
| `tool` | call | a name from the lists below |
| `args` | call | the tool's arguments, an object. `args.why` is shown to the person as the activity |
| `cancel` | cancel | `true` |

The first line must arrive within 5 s. The app sends nothing back for a good one. A tokenless line with a `hello` is answered with `this MCP client is older than the Falcon app: it sent no attach token. Use the falcon binary that ships with this app`, then the app closes its side. A wrong token, an unknown level word or any other first line closes the connection with no answer. At most 16 clients are attached at a time, and the next one is closed with no answer. At most 8 connections wait to send their first line; a ninth closes the oldest.

### Replies and cancel

Each call gets one line back: `{"ok": value}` or `{"error": "message"}`. For most of the named tools `value` is `{"text": "...", "png_base64": [...]}`, where `png_base64` can be absent. Engine queries and commands called by their own name, `apply_batch`, `preview_batch`, `redo`, `vcs` and `project` return the engine's own JSON.

One call runs at a time on a connection. During a call, any line but a cancel is dropped and answered with `a call is already waiting; cancel it first`, ahead of the first call's reply. `{"cancel": true}` has no reply of its own. A call that waits for review, waits its turn or runs beside the frame is answered with `{"error": "cancelled by the client"}`. A change that was already applied stays. While no call is waiting, a line that is not JSON ends the session.

Other errors a client can meet: `the app closed`, `the app has no project open`, `the user stopped this agent in Falcon; it can do nothing more` and `unknown tool: <name>`.

### Names the app answers

The app answers more names than `tools/list` shows. They are part of the wire, and each call passes the session level before it runs.

| Name | `--attach` sends it | `--attach` with `FALCON_MCP_TOOLS=legacy` sends it |
| --- | --- | --- |
| `summary` | yes | yes |
| `check` | yes | yes |
| `observe` | yes | no |
| `render` | yes | yes |
| `search` | yes | yes |
| `edit` | yes | yes |
| `save` | yes | yes |
| `undo` | yes | yes |
| `execute` | yes | yes |
| `plugin` | yes | yes |
| `query` | yes | no |
| `vcs` | yes | no |
| `project` | yes | no |
| `find` | no | no |
| `open` | no | no |
| `redo` | no | no |
| `apply_batch` | no | no |
| `preview_batch` | no | no |

`observe` takes `{calls: [{tool, args}]}`, 1 to 8 calls of `summary` or `check`, and answers `{replies: [{ok} or {error}]}` in the same order. The app reads all of them from the design at one moment. Each call passes the session level on its own; any other tool refuses the whole batch before a call runs. A `summary` that fails ends the batch. A cancel stops the calls that have not started. `--attach` uses it for the checks of one `do` and for `open` with `focus` or `check`; against an app that does not know it, the client sends the calls one by one.

The attached MCP client sends a `do {setup}` patch as data to `execute`. The app reviews it like any other script. An attached save still needs the app's approval and the usual checks. Standalone automatic approval of exact settings does not apply.

The wire refuses `open` because the app holds its own project. `redo` applies at once, as `undo` does.

The app also answers every engine command and every design query by its own name, with `_` for each dot: `item.move` is `item_move`. A command called this way goes to the person's review, like `edit`. The Git queries are not answered by their own names; `query` takes them. The command and query families grow with the engine. A new name of any other kind goes into the table above.

## Progress

A call that carries `params._meta.progressToken` gets `notifications/progress` about every 2 seconds while it runs:

```json
{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":"tok","progress":2041,"message":"Routing 12 of 40 (2 s)"}}
```

`progress` is the elapsed milliseconds, so it always increases; `total` is omitted. The message is the job's phase label, with `done of total` when the job has counts, plus the elapsed seconds in parentheses. A call without a token gets nothing, and nothing is sent after the reply. The server declares no progress capability in `initialize`; progress is for the person and the logs, not for the model.

## Tool annotations

`tools/list` carries a `title` per tool and `annotations` where a hint differs from the MCP defaults (`readOnlyHint` false, `destructiveHint` true, `idempotentHint` false, `openWorldHint` true). Only the differing hints are written, and there is no `annotations.title`; the tool's `title` carries it.

| Tool | readOnlyHint | destructiveHint | idempotentHint | openWorldHint | Why |
| --- | --- | --- | --- | --- | --- |
| `open` | false | true | true | false | `discard: true` throws away unsaved work; the digest alone changes nothing |
| `do` | false | true | false | true | runs commands, scripts and plugins; it carries no hints, so the MCP defaults apply |
| `render` | false | true | false | false | with `save` it writes a PNG inside the project |
| `search` | true | false | true | false | reads the API reference |

The attached surface marks its `open` read-only instead: it only reads the digest of the design the app has open, and has no `discard`. The legacy surface carries titles. In `--full-tools`, queries with no declared effects or output paths have a read-only hint. Clients should treat annotations as untrusted.

In `--full-tools`, `tools/list` returns 32 tools by default. Send the returned `nextCursor` as `cursor` until the server omits it. The first request can supply `_meta["dev.tryfalcon/tools"]` with a name `prefix` or a `limit` from 1 to 500. Clients that fetch all pages still load the entire catalogue.
