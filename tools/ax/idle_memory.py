#!/usr/bin/env python3
"""Working set at rest of `falcon mcp` and KiCad's `pcbnew` with one board loaded, and the MCP tool counts.

Memory needs Windows. `--counts-only` runs anywhere. See docs/audit/2026-12-16/sweeps/idle.md.
"""
import argparse
import ctypes
import datetime
import hashlib
import json
import os
import platform
import queue
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

MARK = "IDLE-LOADED "
PCBNEW = f"""
import json, os, sys
import pcbnew
board = pcbnew.LoadBoard(sys.argv[1])
print({MARK!r} + json.dumps({{"pid": os.getpid(), "version": pcbnew.GetBuildVersion(), "python": sys.version, "footprints": len(board.GetFootprints()), "tracks_and_vias": len(board.GetTracks()), "nets": board.GetNetCount()}}), flush=True)
sys.stdin.read()
"""
SURFACE_SWITCHES = ("FALCON_MCP_TOOLS", "FALCON_MCP_INSTRUCTIONS", "FALCON_ATTACH_PORT", "FALCON_LEVEL")


class Child:
    def __init__(self, command, env, folder):
        self.log = Path(folder) / "stderr.txt"
        with self.log.open("wb") as log:
            self.started = time.monotonic()
            self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, env=env, cwd=folder)
        self.lines = queue.Queue()
        self.sent = 0
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in self.process.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def line(self, deadline):
        try:
            line = self.lines.get(timeout=max(0, deadline - time.monotonic()))
        except queue.Empty:
            raise RuntimeError("timeout") from None
        if line is None:
            raise RuntimeError(f"process ended, exit {self.process.wait(timeout=30)}")
        return line

    def send(self, message):
        self.process.stdin.write(json.dumps(message).encode() + b"\n")
        self.process.stdin.flush()

    def rpc(self, method, params, deadline):
        self.sent += 1
        self.send({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params})
        while True:
            line = self.line(deadline)
            reply = json.loads(line)
            if reply.get("id") == self.sent:
                if "error" in reply:
                    raise RuntimeError(f"{method}: {reply['error']}")
                return line, reply["result"]

    def initialize(self, deadline):
        _, result = self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "idle_memory", "version": "1"}}, deadline)
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        return result["serverInfo"]

    def stderr_tail(self):
        return self.log.read_text(errors="replace")[-2000:]

    def stop(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=60)


def memory(process):
    from ctypes import wintypes

    names = ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [(name, ctypes.c_size_t) for name in names]

    query = ctypes.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
    query.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
    query.restype = wintypes.BOOL
    counters = Counters(cb=ctypes.sizeof(Counters))
    if not query(int(process._handle), ctypes.byref(counters), counters.cb):
        raise ctypes.WinError(ctypes.get_last_error())
    return {"working_set_bytes": counters.WorkingSetSize, "peak_working_set_bytes": counters.PeakWorkingSetSize, "private_bytes": counters.PrivateUsage}


def load_falcon(child, project, deadline):
    server = child.initialize(deadline)
    _, result = child.rpc("tools/call", {"name": "open", "arguments": {"path": str(project)}}, deadline)
    text = "".join(block.get("text", "") for block in result["content"])
    if result.get("isError"):
        raise RuntimeError(f"open failed: {text[:1000]}")
    counts = {name: int(value) for name, value in re.findall(r"^  (parts|nets|tracks|vias|zones): (\d+)$", text, re.MULTILINE)}
    if "load_errors" in text or f"file: {project.stem}.kicad_pcb" not in text or not counts.get("parts") or not counts.get("tracks"):
        raise RuntimeError(f"open did not report a loaded board: {text[:1000]}")
    return {"server": server, **counts}


def load_pcbnew(child, project, deadline):
    while True:
        line = child.line(deadline).decode(errors="replace")
        if line.startswith(MARK):
            break
    loaded = json.loads(line[len(MARK):])
    if loaded.pop("pid") != child.process.pid:
        raise RuntimeError("the interpreter is a launcher: the board is loaded in another process")
    if not loaded["footprints"] or not loaded["tracks_and_vias"]:
        raise RuntimeError(f"pcbnew loaded an empty board: {loaded}")
    return loaded


def same_board(falcon, pcbnew):
    ours, theirs = falcon["loaded"], pcbnew["loaded"]
    return ours["parts"] == theirs["footprints"] and ours["tracks"] + ours.get("vias", 0) == theirs["tracks_and_vias"]


def measure(side, options, env, scratch):
    folder = Path(tempfile.mkdtemp(prefix=f"{side}-", dir=scratch))
    run = {"ok": False}
    child = None
    try:
        shutil.copytree(options.board, folder / "board", ignore=shutil.ignore_patterns("*.lck"))
        project = folder / "board" / options.project
        if side == "falcon":
            command, load = [str(options.falcon), "mcp"], load_falcon
        else:
            command, load = [str(options.python), "-I", "-c", PCBNEW, str(project.with_suffix(".kicad_pcb"))], load_pcbnew
        child = Child(command, env, folder)
        loaded = load(child, project, child.started + options.load_timeout)
        load_seconds = time.monotonic() - child.started
        time.sleep(max(0, child.started + options.at - time.monotonic()))
        if child.process.poll() is not None:
            raise RuntimeError(f"process ended before the sample, exit {child.process.returncode}")
        sample_seconds = time.monotonic() - child.started
        sample = memory(child.process)
        run = {"ok": True, "load_seconds": round(load_seconds, 3), "sample_seconds": round(sample_seconds, 3), "loaded": loaded, **sample}
    except Exception as error:
        run["error"] = f"{type(error).__name__}: {error}"
        if child:
            run["stderr_tail"] = child.stderr_tail()
    finally:
        if child:
            child.stop()
        shutil.rmtree(folder, ignore_errors=True)
    return run


def count_tools(options, flags, env, scratch):
    folder = tempfile.mkdtemp(prefix="count-", dir=scratch)
    child = None
    started = time.monotonic()
    try:
        child = Child([str(options.falcon), "mcp", *flags], env, folder)
        deadline = child.started + 120
        server = child.initialize(deadline)
        params, pages, entries, cursors = {}, [], [], set()
        while True:
            line, result = child.rpc("tools/list", params, deadline)
            pages.append({"tools": len(result["tools"]), "reply_bytes": len(line)})
            entries += result["tools"]
            cursor = result.get("nextCursor")
            if cursor is None:
                break
            if cursor in cursors:
                raise RuntimeError(f"cursor repeats: {cursor}")
            cursors.add(cursor)
            params = {"cursor": cursor}
        unique = {entry["name"]: entry for entry in entries}
        if not unique:
            raise RuntimeError("tools/list is empty")
        return {
            "ok": True,
            "flags": flags,
            "server": server,
            "listed": len(entries),
            "unique": len(unique),
            "duplicates": sorted({entry["name"] for entry in entries if sum(other["name"] == entry["name"] for other in entries) > 1}),
            "pages": pages,
            "reply_bytes": sum(page["reply_bytes"] for page in pages),
            "unique_entries_compact_bytes": len(json.dumps(list(unique.values()), separators=(",", ":"), ensure_ascii=False).encode()),
            "names": list(unique),
            "seconds": round(time.monotonic() - started, 3),
        }
    except Exception as error:
        return {"ok": False, "flags": flags, "error": f"{type(error).__name__}: {error}", "stderr_tail": child.stderr_tail() if child else ""}
    finally:
        if child:
            child.stop()
        shutil.rmtree(folder, ignore_errors=True)


def identity(path):
    path = Path(path)
    with path.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    status = path.stat()
    return {"path": str(path), "bytes": status.st_size, "sha256": digest, "modified": datetime.datetime.fromtimestamp(status.st_mtime, datetime.timezone.utc).isoformat()}


def report(label, value):
    print(f"{label} {json.dumps({key: kept for key, kept in value.items() if key != 'names'})}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--falcon", required=True, type=Path, help="a `perf` profile falcon binary")
    parser.add_argument("--out", required=True, type=Path, help="JSON result, must not exist")
    parser.add_argument("--counts-only", action="store_true")
    parser.add_argument("--python", type=Path, default=Path("D:/KiCad/bin/python.exe"))
    parser.add_argument("--board", type=Path, default=Path("C:/kelvin-build/bench/boards/jetson-agx-thor-baseboard"))
    parser.add_argument("--kicad-config", type=Path, default=Path("C:/kelvin-build/kicad-config"))
    parser.add_argument("--kicad-cache", type=Path, default=Path("C:/kelvin-build/kicad-cache"))
    parser.add_argument("--pairs", type=int, default=3)
    parser.add_argument("--max-attempts", type=int, default=5)
    parser.add_argument("--at", type=float, default=60, help="seconds from process start to the sample")
    parser.add_argument("--load-timeout", type=float, default=45, help="seconds from process start; a slower load gives no number")
    options = parser.parse_args()
    options.falcon = options.falcon.resolve(strict=True)
    if options.out.exists():
        parser.error(f"{options.out} exists")
    if not 0 < options.load_timeout <= options.at:
        parser.error("--load-timeout must be above 0 and at most --at")
    if not options.counts_only:
        if os.name != "nt":
            parser.error("memory needs Windows; use --counts-only")
        for path in (options.python, options.board, options.kicad_config, options.kicad_cache):
            if not path.exists():
                parser.error(f"{path} does not exist")
        projects = list(options.board.glob("*.kicad_pro"))
        if len(projects) != 1 or not projects[0].with_suffix(".kicad_pcb").is_file():
            parser.error(f"{options.board} must hold one .kicad_pro and its .kicad_pcb")
        options.project = projects[0].name

    base = {name: value for name, value in os.environ.items() if name.upper() not in SURFACE_SWITCHES}
    base["KELVIN_OFFLINE"] = "1"
    commit = options.falcon.parent / "COMMIT.txt"
    result = {
        "started": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "command": sys.argv,
        "host": {"platform": platform.platform(), "python": sys.version, "temp": tempfile.gettempdir()},
        "falcon": identity(options.falcon),
        "falcon_commit_file": commit.read_text().strip() if commit.is_file() else None,
    }
    started = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="idle-memory-", ignore_cleanup_errors=True) as scratch:
        result["mcp"] = {}
        for mode, flags in (("default", []), ("full", ["--full-tools"])):
            result["mcp"][mode] = count_tools(options, flags, base, scratch)
            report(f"mcp {mode}", result["mcp"][mode])
        complete = all(mode["ok"] for mode in result["mcp"].values())

        if not options.counts_only:
            env = {name: value for name, value in base.items() if name.upper() not in ("PYTHONHOME", "PYTHONPATH")}
            env["KICAD_CONFIG_HOME"] = str(options.kicad_config)
            env["KICAD_CACHE_HOME"] = str(options.kicad_cache)
            result["board"] = [identity(options.board / options.project), identity((options.board / options.project).with_suffix(".kicad_pcb"))]
            result["interpreter"] = str(options.python)
            result["private_settings"] = {name: env[name] for name in ("KICAD_CONFIG_HOME", "KICAD_CACHE_HOME")}
            result["at_seconds"], result["load_timeout_seconds"] = options.at, options.load_timeout
            result["attempts"] = []
            used = []
            for attempt in range(1, options.max_attempts + 1):
                pair = {}
                for side in ("falcon", "pcbnew"):
                    pair[side] = measure(side, options, env, scratch)
                    report(f"attempt {attempt} {side}", pair[side])
                pair["used"] = pair["falcon"]["ok"] and pair["pcbnew"]["ok"] and same_board(pair["falcon"], pair["pcbnew"])
                result["attempts"].append(pair)
                if pair["used"]:
                    used.append(pair)
                if len(used) == options.pairs:
                    break
            enough = len(used) == options.pairs
            result["median_working_set_bytes"] = {side: statistics.median(pair[side]["working_set_bytes"] for pair in used) if enough else None for side in ("falcon", "pcbnew")}
            result["median_working_set_mib"] = {side: None if value is None else round(value / 2**20, 1) for side, value in result["median_working_set_bytes"].items()}
            complete = complete and enough
            report("median MiB", result["median_working_set_mib"])

    result["complete"] = complete
    result["seconds"] = round(time.monotonic() - started, 1)
    with options.out.open("x", encoding="utf-8") as out:
        json.dump(result, out, indent=1)
    print(f"complete {complete}, {result['seconds']} s, wrote {options.out.resolve()}")
    return 0 if complete else 1


if __name__ == "__main__":
    sys.exit(main())
