#!/usr/bin/env python3
"""Separate the authenticated client from both arms' sandboxed tools on macOS."""
import json
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SERVER = HERE / "trial_tools.py"
PROFILE = HERE / "paired.sb"
SANDBOX = "/usr/bin/sandbox-exec"


def servers(folder, original, private=None):
    if set(original) not in (set(), {"falcon"}):
        raise ValueError("Unknown server")
    engine = original.get("falcon", {}).get("command", "/dev/null")
    private = private or Path(os.environ["KICAD_CONFIG_HOME"]).resolve().parent
    if not private.name.startswith("paired-libraries-"):
        raise ValueError("Expected per-trial temporary config")
    guide, = (folder / "client/.claude/skills").glob("*/SKILL.md")
    paths = dict(CLIENT=folder / "agent", BIN=folder / "bin", WORK=folder / "work", GUIDE=guide.parent,
                 PRIVATE=private, SERVER=SERVER, ENGINE=Path(engine).resolve())
    for name in ("home", "tmp", "cache"):
        (private / name).mkdir(exist_ok=True)
    env = dict(HOME=private / "home", TMPDIR=private / "tmp", GUIDE=paths["GUIDE"],
               PATH=f"{paths['BIN']}:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
               KICAD_CONFIG_HOME=private / "config", KICAD_CACHE_HOME=private / "cache",
               LANG="en_US.UTF-8", KELVIN_OFFLINE="1", PYTHONDONTWRITEBYTECODE="1")
    for key in ("KICAD_STOCK_DATA_HOME", "KELVIN_NGSPICE", "NGSPICE"):
        if os.getenv(key):
            env[key] = os.environ[key]
    prefix = ["-i", *(f"{k}={v}" for k, v in env.items()), SANDBOX]
    for k, v in paths.items():
        prefix.extend(["-D", f"{k}={v}"])
    prefix.extend(["-f", str(PROFILE), "/bin/sh", "-c", 'cd "$1" && shift && exec "$@"', "trial", str(paths["WORK"])])

    def isolated(*args):
        return dict(command="/usr/bin/env", args=prefix + list(args))

    entries = {"trial": isolated(sys.executable, "-IB", str(SERVER))}
    if original:
        if original["falcon"].get("args") != ["mcp"]:
            raise ValueError("Unexpected Falcon launch")
        entries["falcon"] = isolated(engine, "mcp")
    return entries


def launch(folder, args):
    config = folder / "mcp.json"
    if Path(args[args.index("--mcp-config") + 1]).resolve() != config:
        raise ValueError("Unexpected MCP config")
    isolated = servers(folder, json.loads(config.read_text())["mcpServers"])
    client = folder / "agent"
    client.mkdir()
    private = client / "tools.json"
    private.write_text(json.dumps(dict(mcpServers=isolated)))
    args[args.index("--mcp-config") + 1] = str(private)
    args[args.index("--permission-mode") + 1] = "dontAsk"
    args[args.index("--setting-sources") + 1] = ""
    args[args.index("--tools") + 1] = ""
    index = args.index("--add-dir")
    del args[index:index+2]
    args += ["--disable-slash-commands", "--allowedTools", *(f"mcp__{name}" for name in isolated)]
    os.chdir(client)
    claude = os.environ["PAIRED_CLIENT"]
    os.execv(claude, [claude, *args])


if __name__ == "__main__":
    launch(Path.cwd().parent, sys.argv[1:])
