#!/usr/bin/env python3
"""Build one MCP bundle (.mcpb) per platform from an unpacked Falcon release.

usage: python3 -I scripts/mcpb/build.py PLATFORM RELEASE_ROOT OUT_DIR [--version X.Y.Z] [--mcpb PATH]

PLATFORM      macos-arm64 | linux-x86_64 | windows-x64
RELEASE_ROOT  macos-arm64: Falcon.app/Contents of the mounted dmg
              linux-x86_64 and windows-x64: the Falcon folder of the unpacked archive
OUT_DIR       receives Falcon-<PLATFORM>.mcpb and the staged folder
"""
import argparse
import json
import pathlib
import shutil
import subprocess
import sys

STOCK_FOLDERS = ["demos", "footprints", "schemas", "scripting", "symbols", "template"]

PLATFORMS = {
    "macos-arm64": {
        "node": "darwin",
        "binary": "server/Contents/MacOS/falcon",
        "copy": [
            ("MacOS/falcon", "server/Contents/MacOS/falcon"),
            ("MacOS/libngspice.dylib", "server/Contents/MacOS/libngspice.dylib"),
            ("lib/ngspice", "server/Contents/lib/ngspice"),
            ("Resources/licenses", "licenses"),
        ]
        + [(f"SharedSupport/{name}", f"server/Contents/SharedSupport/{name}") for name in [*STOCK_FOLDERS, "plugins"]],
    },
    "linux-x86_64": {
        "node": "linux",
        "binary": "server/bin/falcon",
        "copy": [("bin/falcon", "server/bin/falcon"), ("share/doc/falcon/licenses", "licenses")]
        + [(f"share/kicad/{name}", f"server/share/kicad/{name}") for name in STOCK_FOLDERS],
    },
    "windows-x64": {
        "node": "win32",
        "binary": "server/bin/falcon.exe",
        "copy": [
            ("bin/falcon.exe", "server/bin/falcon.exe"),
            ("bin/ngspice.dll", "server/bin/ngspice.dll"),
            ("bin/scripting", "server/bin/scripting"),
            ("lib/ngspice", "server/lib/ngspice"),
            ("share/doc/falcon/licenses", "licenses"),
        ]
        + [(f"share/kicad/{name}", f"server/share/kicad/{name}") for name in STOCK_FOLDERS],
    },
}

TOOLS = [
    ("open", "Open a KiCad 10 project, schematic or board and return a design summary in millimetres."),
    ("search", "Find parts, library symbols, footprints and the command guide by task or name."),
    ("do", "Run a JavaScript batch of reads and edits on a project. Edits are checked, and a save reports whether it persisted."),
    ("render", "Render the design, a part, a net or a violation to a PNG."),
]


def manifest(name, version, platform):
    spec = PLATFORMS[platform]
    return {
        "manifest_version": "0.3",
        "name": "falcon",
        "display_name": "Falcon",
        "version": version,
        "description": "Open, edit, check and render KiCad 10 schematics and PCBs from an agent.",
        "long_description": (
            "Falcon is a PCB editor for KiCad 10 files with an MCP server for agents. "
            "This bundle runs `falcon mcp` over stdio on the projects an agent names, with KiCad's stock symbol, footprint "
            "and template libraries included. Four tools: open, search, do and render. "
            "It does not need KiCad or the Falcon app to be installed."
        ),
        "author": {"name": "hridaya423", "url": "https://github.com/hridaya423"},
        "repository": {"type": "git", "url": "https://github.com/hridaya423/kelvin"},
        "homepage": "https://github.com/hridaya423/kelvin#agents",
        "support": "https://github.com/hridaya423/kelvin/issues",
        "icon": "icon.png",
        "license": "GPL-3.0-or-later",
        "keywords": ["kicad", "pcb", "schematic", "eda", "electronics", "gerber", "drc", "erc"],
        "server": {
            "type": "binary",
            "entry_point": spec["binary"],
            "mcp_config": {"command": "${__dirname}/" + spec["binary"], "args": ["mcp"], "env": {}},
        },
        "tools": [{"name": tool, "description": text} for tool, text in TOOLS],
        "compatibility": {"platforms": [spec["node"]]},
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("platform", choices=sorted(PLATFORMS))
    parser.add_argument("release_root", type=pathlib.Path)
    parser.add_argument("out_dir", type=pathlib.Path)
    parser.add_argument("--version", default="0.2.0")
    parser.add_argument("--mcpb", default="mcpb")
    parser.add_argument("--icon", type=pathlib.Path, required=True)
    parser.add_argument("--license", type=pathlib.Path, required=True)
    arguments = parser.parse_args()

    stage = arguments.out_dir / f"stage-{arguments.platform}"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    for source, target in PLATFORMS[arguments.platform]["copy"]:
        source_path = arguments.release_root / source
        target_path = stage / target
        target_path.parent.mkdir(parents=True, exist_ok=True)
        if source_path.is_dir():
            shutil.copytree(source_path, target_path, symlinks=True)
        else:
            shutil.copy2(source_path, target_path)
    shutil.copy2(arguments.icon, stage / "icon.png")
    shutil.copy2(arguments.license, stage / "LICENSE")
    (stage / "manifest.json").write_text(json.dumps(manifest("falcon", arguments.version, arguments.platform), indent=2) + "\n")

    bundle = arguments.out_dir / f"Falcon-{arguments.platform}.mcpb"
    subprocess.run([arguments.mcpb, "validate", str(stage / "manifest.json")], check=True)
    subprocess.run([arguments.mcpb, "pack", str(stage), str(bundle)], check=True)
    print(bundle)


if __name__ == "__main__":
    sys.exit(main())
