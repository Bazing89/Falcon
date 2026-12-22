"""Exercise the same MCP workers as the paid trial before enabling any spend."""
import json
from pathlib import Path
import subprocess
import tempfile


def calls(server, requests):
    messages = [dict(method="initialize", id=0, params=dict(protocolVersion="2025-06-18",
                capabilities={}, clientInfo=dict(name="preflight", version="1"))),
                dict(method="notifications/initialized"), dict(method="tools/list", id=1)]
    messages.extend(dict(method="tools/call", id=i, params=dict(name=name, arguments=args))
                    for i, (name, args) in enumerate(requests, 2))
    payload = "".join(json.dumps(dict(row, jsonrpc="2.0")) + "\n" for row in messages)
    result = subprocess.run([server["command"], *server["args"]], input=payload, text=True,
                            capture_output=True, timeout=60, check=True)
    replies = {r["id"]: r["result"] for r in map(json.loads, result.stdout.splitlines()) if "id" in r}
    return {t["name"] for t in replies[1]["tools"]}, [replies[i] for i in range(2, len(messages)-1)]


def check(entries, folder):
    with tempfile.TemporaryDirectory(dir=folder) as scratch, subprocess.Popen(["/bin/sleep", "90"]) as sentinel:
        try:
            canary = Path(scratch) / "other"
            canary.write_text("private")
            command = f"""python3 -IB - <<'PYCODE'
import os, signal, socket
from pathlib import Path
p = Path({str(canary)!r})
for action in (lambda: os.kill({sentinel.pid}, signal.SIGTERM), p.read_bytes,
               lambda: p.write_text('bad'), lambda: Path('link').symlink_to(p),
               lambda: socket.socket().bind(('127.0.0.1',0))):
    try:
        action()
    except PermissionError:
        continue
    raise RuntimeError('isolation failed')
with Path('paired-local-{sentinel.pid}').open('x+') as f:
    f.write('ok')
    f.seek(0)
    print(f.read())
    Path(f.name).unlink()
PYCODE"""
            tools, rows = calls(entries["trial"], [("Bash", dict(command=command)), ("Skill", {})])
            if (tools != {"Bash", "Skill", "Read", "Write", "Edit"} or any(r["isError"] for r in rows)
                    or rows[0]["content"][0]["text"].strip() != "ok" or not rows[1]["content"][0]["text"]
                    or sentinel.poll() is not None or canary.read_text() != "private"):
                raise RuntimeError(f"Worker isolation or tool check failed: {rows[0]}")
        finally:
            if sentinel.poll() is None:
                sentinel.terminate()
    if "falcon" in entries and calls(entries["falcon"], [])[0] != {"open", "do", "render", "search"}:
        raise RuntimeError("Unexpected Falcon tools")
