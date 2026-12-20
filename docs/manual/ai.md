# Working with AI

This page explains how to enable or disable AI in Kelvin, pick between the three ways to run an agent, connect an external agent such as Claude Code or Codex, and review, accept, reject, or undo every edit an agent proposes.

AI is optional. Designing, checking, and exporting a board need no AI, no account, and no internet connection. Kelvin gives installed agents tools to read and edit the design. You can review proposed changes in the app.

## Three ways to use an agent

| | Terminal drawer | Outside agent over MCP | Headless command line |
| --- | --- | --- | --- |
| Where you type | Inside Kelvin (`Ctrl+J`) | In your agent's own terminal or editor (for example, Claude Code, Codex, or Cursor) | In a shell or script |
| Who starts the agent | Kelvin launches an agent you installed (`claude` or `codex`) | You start it | You, or CI |
| What it can touch | The live design through Kelvin MCP | Project files on disk (`kelvin mcp`) or the design open in the app (`kelvin mcp --attach`) | Project files on disk |
| Who reviews changes | You, in Kelvin | With `--attach`: you, in Kelvin. With `kelvin mcp`: the checked save, then you in the app or git | The checked save, then you |
| Needs the app open | Yes | Only for `--attach` | No |
| Best for | Quick edits to the board in front of you | Long jobs, scripts, and agents that also edit code or other files | CI, batch jobs, and tools without MCP |

## Turn AI on or off

The first-run screen asks **Use AI in Kelvin?** with two choices: **Use AI agents** and **No AI**. You can change this setting at any time from the command palette:

- **Turn AI off** closes running terminal tabs and stops listening for agents.
- **Turn AI on** enables agent tabs and starts the listener.

Kelvin saves your choice. You can open shell tabs with AI off.

## The terminal drawer inside Kelvin

Press Ctrl+J (Cmd+J on macOS), drag up from the bottom edge, or click the terminal button in the tool strip. Drag the splitter at the top of the drawer to resize it. Hiding the drawer keeps the tabs running.

Choose **+ Claude** or **+ Codex** to use an installed CLI with its usual sign-in and interactive controls. Kelvin configures its MCP connection to the open project. Choose **+ Shell** to start your shell in the project directory. From that shell, `kelvin mcp --attach` uses the tab’s connection settings when AI is enabled.

Kelvin searches your `PATH` and common install folders for the CLIs when you open an agent tab.

To add another copy, or an agent with its own API key, create `agents.json` inside the `agent` folder of Kelvin's settings folder (`~/Library/Preferences/kelvin/10.0` on macOS, `%APPDATA%\kelvin\10.0` on Windows, and `~/.config/kelvin/10.0` on Linux):

```json
{
  "level": "project",
  "agents": [
    { "name": "Claude (work)", "like": "claude", "program": "claude", "env": { "ANTHROPIC_API_KEY": "$WORK_KEY" } }
  ]
}
```

Set `like` to `claude` or `codex` to configure the corresponding launch button. Set `program` to a name on your `PATH` or a full path. Any value in `env` starting with `$` is read from your environment, and `$$` writes a literal `$`.

### Review, accept, reject and undo

A proposal through Kelvin MCP appears above the drawer. The board or schematic shows the proposed geometry and the details can show field changes and nearby DRC findings. Use the eye button to toggle the preview.

- Click **Accept** to apply the proposal or **Reject** to discard it. Accepted edits undo as one step.
- Open the proposal details to step through the edits.
- **Allow** and **Don’t allow** appear for file operations. **Dismiss** appears when a proposal is stale.
- Close an agent tab to stop its process and withdraw any pending proposal from that tab.

### Access

The access level controls what the agent can do through Kelvin MCP. The terminal CLI also uses its own permissions for direct operating-system operations.

| Level | What the agent can do |
| --- | --- |
| `read` | Inspect the design |
| `design` | Read and edit the board and the schematic |
| `project` | Edit the design and write project files (default) |
| `all` | Edit files, use the network, and open programs |

Set your default level in `agents.json` (for example, `"level": "design"`). A project can lower the cap further by including a `.kelvin/agent-level` file in the project folder containing one word: `read`, `design`, `project`, or `all`. The lower of the two levels applies, so a project can never raise access.

### Conversations

Use the CLI’s commands to manage its conversation. Open a new tab for a separate terminal session.

## An outside agent over MCP

Kelvin includes an MCP server that works with any MCP client. Kelvin can configure Claude Code, Codex, Cursor, Droid, Claude Desktop, VS Code, Windsurf, Gemini CLI, and Zed automatically. You can work in your agent’s terminal or editor while Kelvin serves tools and shows proposals from attached agents.

### Connect an agent

In Kelvin, open **Preferences > Common > Agents outside Kelvin** (the first-run screen offers the same list). Click **Connect** next to an agent to add a `kelvin` entry to its configuration file, or **Replace** to update an existing entry (the old file is saved as `<file>.bak`). Connect only the agents you use outside Kelvin.

From a shell, run `kelvin ax setup --print` to see what Kelvin writes, or install the configuration for one client directly:

```sh
kelvin ax setup --install claude-code
```

Supported client names are `claude-code`, `codex`, `droid`, `cursor`, `claude-desktop`, `vscode`, `windsurf`, `gemini`, and `zed`. Pass `--force` to replace an existing configuration after saving a `.bak` copy.

For any other MCP client, add Kelvin to its MCP configuration using the full path to the `kelvin` binary:

```json
{ "mcpServers": { "kelvin": { "command": "/full/path/to/kelvin", "args": ["mcp"] } } }
```

The binary lives at `/Applications/Kelvin.app/Contents/MacOS/kelvin` on macOS, `Kelvin\bin\kelvin.exe` inside the Windows install folder, and `Kelvin/bin/kelvin` on Linux. The installer does not add it to your `PATH`. Run `kelvin version` to confirm the path works.

### Work on files: `kelvin mcp`

`kelvin mcp [PROJECT]` serves a project directly from disk over stdio without needing the app open. The agent reads and edits the project through four default tools (`open`, `search`, `do`, and `render`), and every save runs Kelvin's checks first. Kelvin refuses a save that adds errors, changes rules, or leaves files unchecked unless the agent explicitly accepts those findings. Pass `--full-tools` to list all tools individually.

If the same project is open in Kelvin when an agent saves it, Kelvin displays `<file> changed on disk` and asks whether to **Reload** or **Keep this copy**. To review what the agent saved, use **Review changes** in the version control panel, `kelvin pcb diff` and `kelvin sch diff`, or `git diff`.

### Work in the open design: `kelvin mcp --attach`

`kelvin mcp --attach [PORT]` connects an outside agent to the design currently open in Kelvin over a local port (`47913` unless `KELVIN_ATTACH_PORT` sets another port). Edits appear in the app for review with the same access level and **Accept** and **Reject** controls as terminal tabs.

The app listens only while AI is on and the first-run steps are complete. Each time it starts listening, it writes a token to the settings folder, which `kelvin mcp --attach` reads. On macOS and Linux, only your account can read that file.

To use attach mode in your agent's MCP configuration, replace `"args": ["mcp"]` with `"args": ["mcp", "--attach"]`. Pass `kelvin mcp --level LEVEL` or set `KELVIN_LEVEL=LEVEL` to lower the access level for the session; the stricter setting wins.

## The headless command line

Without MCP, an agent or script can call Kelvin directly from a shell:

```sh
kelvin do board.kicad_pcb 'return kelvin.footprints()'
kelvin do board.kicad_pcb 'kelvin.apply("board.set_title_block", {revision:"B"})' --save
```

`kelvin do PROJECT CODE` runs one JavaScript script against a project. Without `--save`, the script runs as a preview: Kelvin shows its edits and rolls them back. With `--save`, the script applies the edits and writes the project through Kelvin's checked save. Run `kelvin ax search QUERY` to look up available calls. Exit codes are `0` (done), `1` (failed), `2` (bad command line), and `3` (`--save` did not save). See [Command line](command-line.md#agents) for the full reference.

## What an agent sees

By default, an agent sees four tools: `open` (a project digest), `search` (the API reference so the agent finds calls by asking), `do` (runs a script calling `kelvin.*` to preview or save edits), and `render` (renders an image of a part or the design).

Object names follow KiCad conventions: parts like `U1`, pads like `U1.3`, nets like `+3V3`, and layers like `F.Cu`. For long-running tasks, `do` returns a job that the agent polls or stops, and results stay readable by ID. See the [MCP reference](https://github.com/hridaya423/kelvin/blob/main/docs/ax/mcp.md) and the [long jobs page](https://github.com/hridaya423/kelvin/blob/main/docs/ax/long-jobs.md) for the full argument lists.
