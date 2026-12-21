# Kelvin AI architecture

Kelvin hosts interactive agent CLIs in its terminal drawer and exposes the live design through MCP. Kelvin owns the design and its review decisions. The CLI manages its model connection, authentication, and conversation.

## The architecture

```text
User prompt
    |
    v
Kelvin terminal drawer
    |
    | launches an installed CLI
    | claude or codex
    v
External agent process
    |
    | MCP stdio client: kelvin mcp --attach
    v
Kelvin app attach listener
    |
    | authenticated local JSON wire
    v
Kelvin app session
    |
    | AX tools, queries, commands, plugins
    v
Kelvin engine
    |
    v
validate -> auto-apply design edit -> live board/schematic
                         -> optional run review and Undo
```

The same MCP server also supports a headless path:

```text
External MCP client
    | MCP JSON-RPC over stdin/stdout
    v
kelvin mcp PROJECT
    |
    v
headless Kelvin engine session
```

There is no `kelvin-agent` crate, Hermes runtime, ACP client, or in-process LLM in this branch. The external CLI owns the model session, provider authentication, conversation, context window, and reasoning loop.

## Entry points

### Interactive terminal drawer inside Kelvin

Drag the bottom edge upward or press Ctrl+J on Windows and Linux or Cmd+J on macOS. The drawer contains interactive Claude Code, Codex, and shell tabs. Each tab starts in the project directory. Closing the drawer keeps its processes and their output available.

[Launch profiles](../../crates/app/src/shell/terminal/launch.rs) discover installed executables and read `agents.json` from Kelvin’s agent settings folder. Configured entries can supply a display name, agent type, executable, and environment overrides.

### Outside MCP client

An external client can run Kelvin directly:

```sh
kelvin mcp path/to/project.kicad_pro
```

The client speaks MCP 2025-06-18-style JSON-RPC over stdin/stdout. Kelvin opens the project in a headless `Session`, publishes the configured tool surface, and dispatches calls into the engine.

This mode does not require the GUI. It is intended for terminal agents, scripts, CI, and long-running jobs.

When an outside MCP client writes a board or schematic that Kelvin also has open, the app refreshes the affected document view in place. See [external MCP document refresh](external-document-refresh.md) for the update and unsaved-work behavior.

### Attached MCP client

An external client can work against the project currently open in the GUI:

```sh
kelvin mcp --attach
```

In this mode the CLI is an MCP-facing proxy. It connects to Kelvin's local attach listener and forwards tool calls to the app, which owns the live engine and the edit behavior described below.

## How Kelvin launches each CLI

Claude and Codex launch in their normal interactive modes. Both get a `kelvin` MCP stdio server that runs:

```sh
kelvin mcp --attach <port>
```

Claude loads a temporary JSON file through `--mcp-config`. Its token reference expands from the process environment. Codex receives the server configuration through `-c` arguments and explicitly passes the token environment variable to its MCP subprocess. Shell tabs can run `kelvin mcp --attach` using the same environment. [Claude Code MCP configuration](https://code.claude.com/docs/en/mcp) · [Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference)

Each tab sets `TERM=xterm-256color`, `COLORTERM=truecolor`, its display name in `KELVIN_AGENT_NAME`, and a UUID in `KELVIN_AGENT_RUN`. When the listener is available, Kelvin supplies `KELVIN_ATTACH_PORT` and `KELVIN_ATTACH_TOKEN`. It places the directory containing the Kelvin CLI first on `PATH`.

## PTY and tab lifecycle

The [PTY session](../../crates/app/src/shell/terminal/session.rs) feeds output into a VT100 parser and wakes the Rune window on new output or process exit. The drawer draws the screen cells and scrollback, sends focused keyboard and paste input to the PTY, and resizes the PTY with the viewport. The CLI owns conversation history and resume.

The attach dispatcher registers each tab UUID with its project and associates the tab’s MCP connections with it. Closing a tab stops the PTY process and its terminal children and removes temporary launch files. Closing or exiting retires the UUID, refuses late calls from its connections, and withdraws its proposals. Project-tab switches preserve terminal sessions in their owning project.

Kelvin's access levels and proposal review apply to operations through its MCP listener. The terminal process runs with the user’s regular operating-system permissions.

## The MCP server and tool surface

The CLI MCP server is implemented in [`crates/cli/src/mcp.rs`](../../crates/cli/src/mcp.rs). It reads one JSON-RPC message per line and writes one response per line. It handles initialization, tool discovery, tool calls, cancellation/progress handling, and queued calls.

The session layer is [`crates/cli/src/session.rs`](../../crates/cli/src/session.rs). A session owns:

- the optional `Engine`;
- the current project path;
- access permissions;
- render/view state;
- plugin state;
- recovery and checked-save state; and
- the active job/cancellation state.

The current compact MCP surface is assembled in [`crates/cli/src/surface.rs`](../../crates/cli/src/surface.rs). Its default tools are:

| Tool | Role |
| --- | --- |
| `open` | Open or inspect the current project/design |
| `do` | Run Kelvin JavaScript/code-mode operations or a plan |
| `search` | Search the Kelvin API and available operations |
| `render` | Return a design or focused image |

The server also has a full/legacy tool mode. The compact surface is intentionally small so an agent starts with the high-value operations and discovers more calls through `search` rather than receiving the entire API at startup.

The AX facade behind those tools is in [`crates/ax/src`](../../crates/ax/src). It provides the shared tool descriptions, schemas, access checks, code mode, output formatting, and agent-facing help. The actual design mutation still belongs to [`crates/engine/src`](../../crates/engine/src).

## The attach wire

When AI is enabled and first-run setup is complete, the app starts a loopback listener. The default is:

```text
127.0.0.1:47913
```

`KELVIN_ATTACH_PORT` can choose another port. The app generates a 32-byte random token, stores its 64-character hexadecimal form as `attach-<port>.token` in the Kelvin settings folder, and removes the token when the listener closes.

The attach protocol is not MCP itself. It is the small local transport used between `kelvin mcp --attach` and the GUI:

```text
first line:
{"hello":"Claude","token":"...","run":"...","level":"design"}

call:
{"tool":"do","args":{"code":"return kelvin.summary()"}}

reply:
{"ok":{...}}
```

Cancellation is sent as `{"cancel":true}`. The app answers each call with either `ok` or `error`. The listener authenticates the token, limits connections, caps line size at 4 MiB, serializes calls per connection, and rejects calls from a stopped run.

The wire implementation is [`crates/app/src/shell/attach/wire.rs`](../../crates/app/src/shell/attach/wire.rs). Shared constants and the agent brief are in [`crates/ax/src/attach.rs`](../../crates/ax/src/attach.rs). The CLI-side proxy is [`crates/cli/src/session/remote.rs`](../../crates/cli/src/session/remote.rs).

## How a call reaches the app

For an attached call, the complete path is:

```text
Claude or Codex
    -> Kelvin MCP subprocess
    -> Remote TCP proxy
    -> app attach listener
    -> app event queue
    -> State::agent_call
    -> access admission
    -> AX/engine query or command
```

The app polls the attach event queue during its normal update loop. It registers the connected session, associates it with the owning project and terminal tab, updates the visible activity, and dispatches the call. The reply travels back through the same channels and socket.

## Attached design edits

Attached agents default to `ApplyThenReview`. The app checks access and validates each edit through the engine, then applies PCB or schematic changes to the open design as the call arrives. The agent does not wait for a proposal Accept click. Each successful change is recorded in the agent run, so the user can review the run and undo its in-memory changes.

When the agent calls `save`, Kelvin writes the changed design files through its checked-save path without a proposal click. Save checks and recovery handling still run. Undo after a save changes the open design but does not rewrite the files on disk.

`Review` mode keeps the proposal workflow for users who want to inspect a preview before applying design edits or saving. File-producing plugin and other file-write operations also keep their approval step in `ApplyThenReview`, because they are outside the design undo history.

This mode changes how an attached agent works inside the app. A standalone `kelvin mcp PROJECT` session applies commands to its own in-memory engine and saves when the client requests a checked save.

## Proposal and review flow

The app owns the live `Engine`. In `Review` mode, it previews design-changing calls before applying them.

```text
agent tool call
    -> access check
    -> command/schema validation
    -> Engine::preview_batch
    -> Diff
    -> pending proposal
    -> ghost preview on board/schematic
    -> Accept: apply transaction and reply success
    -> Reject: discard and reply error
```

The app stores the pending session, author, requested calls, engine revision, project identity, changed items, and reply channel. The ghost highlights changed geometry and can show the local DRC delta. In `Review` mode, the user can inspect the proposal before it changes the real design.

If the project or engine revision changed while a proposal was waiting, Kelvin refuses to apply the stale proposal or shows it again for review. If the user rejects it, no design change is applied. Kelvin withdraws a terminal tab’s pending proposal when the tab closes or its process exits. An outside agent’s proposal is withdrawn when its connection closes.

The routing and proposal implementation is [`crates/app/src/shell/attach.rs`](../../crates/app/src/shell/attach.rs), with access and operation admission in [`crates/app/src/shell/attach/level.rs`](../../crates/app/src/shell/attach/level.rs). The ghost rendering is in [`crates/app/src/shell/ghost_diff.rs`](../../crates/app/src/shell/ghost_diff.rs).

## Access levels

Every attached session has an effective access level. The requested level cannot exceed the configured level, and the project can lower the ceiling with `.kelvin/agent-level`.

| Level | Capability |
| --- | --- |
| `read` | Read design state, search, check, and render |
| `design` | Edit the board and schematic |
| `project` | Edit the design and permitted project files |
| `all` | Additional file, plugin, network, and program operations where the operation allows them |

The app enforces the level before dispatching the tool. File replacement operations that would overwrite the open project are kept behind the app's review path or refused when they would destroy unsaved work.

## Save and recovery

Saving through the agent surface is not just `Engine::save`. The session recovery/check layer records the state before writes, checks for new violations and changed rules, and can hold a save until the agent acknowledges the reported condition. A stopped job cannot silently save its partial result.

This behavior is implemented in the CLI session's `Recovery` path and the AX checked-save helpers. In the default attached mode, a save runs these checks and writes immediately. In `Review` mode, the save becomes an app proposal and the user can approve or reject it from Kelvin.

## Related documents

- [User AI guide](../manual/ai.md)
- [MCP protocol and attach behavior](../ax/mcp.md)
- [Agent benchmark harness](../ax/bench-agent.md)
- [Agent-bar implementation](../../crates/app/src/shell/proposal_review/)
