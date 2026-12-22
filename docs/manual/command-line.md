# Command line

This page is the reference for `falcon`, the command-line program bundled with Falcon. Use it to run DRC, ERC, diffs, simulations, exports, autorouting, plugins, and AI agent sessions from a terminal or CI without opening the desktop app.

`falcon` accepts KiCad's `kicad-cli` commands (`fp`, `jobset`, `pcb`, `sch`, `sym`, and `version`) with the same arguments, and adds Falcon's own commands. Run `falcon --help` to list all commands, and `falcon COMMAND --help` for the flags of a single command.

The binary is at `/Applications/Falcon.app/Contents/MacOS/falcon` on macOS, `Falcon\bin\falcon.exe` inside the Windows folder, and `Falcon/bin/falcon` on Linux. The installer does not add it to your `PATH`. Run `falcon version` to print the version, or pass `--format commit` or `--format about` for additional build details.

## Run checks and exports without the app

Every command in this section reads and writes files directly without needing the app open.

| Task | Command |
| --- | --- |
| Run DRC | `falcon pcb drc -o drc.rpt board.kicad_pcb` |
| Run DRC and fail the build on violations | `falcon pcb drc --exit-code-violations --severity-all -o drc.rpt board.kicad_pcb` |
| Run DRC with the schematic parity check, as JSON | `falcon pcb drc --schematic-parity --format json -o drc.json board.kicad_pcb` |
| Run ERC and fail on violations | `falcon sch erc --exit-code-violations -o erc.rpt schematic.kicad_sch` |
| Update the board from its schematic | `falcon pcb update board.kicad_pcb` |
| Upgrade a file to the current format | `falcon pcb upgrade board.kicad_pcb`, `falcon sch upgrade`, `falcon sym upgrade`, `falcon fp upgrade` |
| Run a jobset | `falcon jobset run -f outputs.kicad_jobset project.kicad_pro` |
| Import a board from another tool | `falcon pcb import --format altium -o board.kicad_pcb input.PcbDoc` |

- **DRC and ERC options:** Both `falcon pcb drc` and `falcon sch erc` accept `--severity-error`, `--severity-warning`, `--severity-exclusions`, `--severity-all`, `--units in|mm|mils`, and `-D KEY=VALUE` (to override a project variable). Pass `--refill-zones` to refill zones before checking, and add `--save-board` to write the refilled board back.
- **Updating a board:** `falcon pcb update` refuses to save when a row of its report is an error or when Falcon's checks hold the change back. Pass `--dry-run` to report without saving, or `--force` to save anyway. Other flags: `--relink-footprints`, `--no-replace-footprints`, `--delete-extra-footprints`, `--override-locks`, `--no-update-fields`, `--remove-extra-fields`, and `--transfer-groups`.
- **Importing a board:** `falcon pcb import --format` accepts `auto`, `pads`, `altium`, `eagle`, `cadstar`, `fabmaster`, `pcad`, and `solidworks`. Pass `--report-format json|text` to write an import report.

### Compare two versions

```text
falcon pcb diff board.kicad_pcb
falcon pcb diff main board.kicad_pcb --format markdown
falcon sch diff v1.0 v1.1 schematic.kicad_sch -o changes.png
```

Pass `FILE` alone to compare `HEAD` with the saved file, `REV FILE` to compare a commit, branch, or tag with the saved file, or `REV1 REV2 FILE` to compare two revisions. Pass `-o OUT.png` to draw the document along with before-and-after crops of each changed area. Set `--format` to `text`, `markdown` (for pull request comments), or `json`. Pass `--exit-code` to exit with `1` when the versions differ.

### Simulate

```text
falcon sch sim schematic.kicad_sch --signal 'V(/out)' --brief
falcon sim netlist filter.cir --signal 'V(out)' --analysis '.ac dec 100 10 1Meg' --brief
```

`falcon sch sim` runs a schematic's simulation with ngspice. Pass `--command` to replace the analysis, `--tune R1=4.7k` to change a value for the run, `--multi-run R1=1k:10k:4` to sweep a value, `--fourier 'V(/out)' 1k` to add a Fourier analysis, and `--at` or `--cross` to read values at a point or threshold. Pass `--brief` to print min, max, and final values (or peak and half-power points for an AC sweep), or `--json` for one JSON object. Passing `--signal` alone writes the plot as CSV; omitting `--signal` runs each analysis tab in the project's workbook.

`falcon sim netlist` measures a standalone SPICE file made of `R`, `C`, `L`, `V`, and `I` elements without writing any files. Its `--help` output lists the lines it accepts.

## Fabrication files

Every board command takes the board path as its last argument. See [Fabrication output](fabrication.md) for what each file is for.

| Output | Command |
| --- | --- |
| Gerbers | `falcon pcb export gerbers -o DIR BOARD` |
| Drill files | `falcon pcb export drill -o DIR BOARD`, or `falcon pcb drill` with `--drill-offset X,Y` |
| Placement file | `falcon pcb export pos` or `falcon pcb place` |
| Gerber job file | `falcon pcb jobfile --gerber LAYER=FILE --output FILE BOARD` |
| IPC-2581, ODB++, IPC-D-356 | `falcon pcb export ipc2581`, `odb`, `ipcd356` |
| Statistics report | `falcon pcb export stats` |
| PDF, SVG, DXF, PostScript | `falcon pcb export pdf`, `svg`, `dxf`, `ps` |
| One image of several layers | `falcon pcb plot --output FILE --layers F.Cu,Edge.Cuts BOARD` |
| 3D | `falcon pcb export step`, `glb`, `brep`, `xao`, `ply`, `stl`, `stpz`, `u3d`, `3dpdf`, `vrml`, `pcb3d` |
| 3D picture | `falcon pcb render BOARD`, `falcon pcb render --studio BOARD` |
| Board house package | `falcon pcb fab BOARD --preset jlcpcb\|pcbway\|oshpark` |
| Interactive HTML BOM | `falcon pcb ibom BOARD` |
| Check a fab folder | `falcon fab check PROJECT FOLDER` |
| Stack-ups and impedance widths | `falcon pcb stackup --list` |
| 3D models | `falcon pcb models BOARD --fetch` |
| Schematic BOM, netlist, PDF, SVG | `falcon sch export bom`, `netlist`, `pdf`, `svg`, `dxf`, `ps` |
| Symbol or footprint picture | `falcon render --symbol LIB_ID --snap out.png`, `falcon render --footprint LIB_ID --snap out.png` |

`falcon pcb export hpgl` is listed for compatibility only; KiCad 10 no longer supports HPGL for boards.

## Edit a board from the shell

```text
falcon pcb autoroute board.kicad_pcb --require-complete
falcon pcb stitch board.kicad_pcb --net GND --along edge --spacing 2
```

- `falcon pcb autoroute BOARD` routes open connections and saves the board in place, or to `-o FILE`. Pass `--net NAME` (repeatable) to restrict nets, `--dry-run` to write nothing, `--max-seconds N` to set a time limit, `--retry` to try checked alternatives within that limit, and `--json` to print the full result. With `--require-complete`, it exits with `2` if any connection stays open. Pressing Ctrl-C ends the run and leaves the file untouched.
- `falcon pcb stitch BOARD --net NAME` places stitching vias along the board edge or a zone (`--along edge|zone`), spaced 2 mm apart by default (`--spacing MM`). Any via that would break a design rule is skipped.

Both commands exit with `1` without saving if Falcon's checks hold the change back (new DRC or ERC errors, changed rules, or pads off their nets). Pass `--force` to save anyway.

## Libraries and parts

- `falcon parts search KEYWORDS` searches LCSC parts.
- `falcon parts import C12345` imports a part into the project library `falcon-parts`. Adjust behavior with `--project DIR`, `--replace`, and `--refresh`.
- `falcon parts create-part --spec part.json` builds a part from dimensions.
- `falcon parts check [LIBRARY.kicad_sym] [FOOTPRINT.kicad_mod]` checks local files and compares pin and pad numbers. It exits with `0` for clean checks, `5` for findings, `3` for unreadable input, and `1` for bad usage.
- `falcon lib` is a deprecated alias for `falcon parts`.

## Plugins

```text
falcon plugin list
falcon plugin scaffold my-plugin --name "My plugin"
falcon plugin test fab-bundle --board board.kicad_pcb --png before-after.png
falcon plugin run via-stitch --board board.kicad_pcb --param net=GND --param spacing_mm=2
```

`falcon plugin test` runs a plugin on a copy of the board, reports errors and DRC changes, draws a before-and-after image, and exits with `3` if the change adds DRC or ERC errors. `falcon plugin run` saves only after design checks pass. Run `trust DIR` to allow a project's plugin to run, `untrust DIR` to revoke it, and `falcon plugin api` to print the scripting API.

## Agents

| Command | What it does |
| --- | --- |
| `falcon mcp [PROJECT]` | Starts an MCP server over stdio for one project on disk |
| `falcon mcp --attach [PORT]` | Starts an MCP server connected to the design open in the app |
| `falcon do PROJECT CODE` | Runs one JavaScript snippet on one project without MCP |
| `falcon ax` | Prints project state for the project in the current folder |
| `falcon ax setup --print` | Prints a `SKILL.md` and the MCP registration |
| `falcon ax setup --install CLIENT` | Writes the MCP registration into an agent's configuration file |
| `falcon api serve FILE` | Serves KiCad's IPC API for one project |

`falcon mcp` accepts `--level read|design|project|all` and `--full-tools`. The stricter of `--level` and the `FALCON_LEVEL` environment variable wins, and a `.falcon/agent-level` file in the project can only lower the level. See [An outside agent over MCP](ai.md#an-outside-agent-over-mcp) for setup steps.

`falcon do PROJECT CODE [--save] [--json] [--level LEVEL]` runs `CODE` as the body of a JavaScript function with `falcon.*` available, matching the `do` tool of `falcon mcp`. Pass `-` as `CODE` to read the script from standard input. Without `--save`, the script runs as a preview and writes nothing. Scripts run for at most 120 seconds. Exit codes are `0` (done), `1` (failed), `2` (bad command line), and `3` (`--save` did not save). Falcon refuses a save held back by checks, and `falcon do` cannot accept findings; use `falcon mcp` for that.

`falcon ax` provides the following subcommands, all of which accept `--project PATH` and `--json`:

| Subcommand | What it prints |
| --- | --- |
| `falcon ax search QUERY` | API calls matching a task, without opening a project |
| `falcon ax summary` | Board size, layers, counts, unrouted connections, DRC and ERC totals, and sheets |
| `falcon ax inspect NAME` | Details for one part (`U1`), pad (`U1.3`), net (`GND`), or symbol |
| `falcon ax find` | Items filtered by kind, field, text, net, or position |
| `falcon ax query NAME` | Design data, for example `setup --args '{"page":"constraints"}'` |
| `falcon ax check` | DRC on the board, a box, an area, or named parts, or ERC with `--erc` |
| `falcon ax review` | Design review of power rails, decoupling, crystals, differential pairs, and thermal reliefs |
| `falcon ax render` | A PNG of the board or a sheet, written to `--out` |
| `falcon ax diff [REV[..REV]] [FILE]` | Changes since `HEAD`, or between revisions or files |

`falcon api serve FILE [--socket PATH]` serves KiCad's IPC API for one project so KiCad-compatible plugins and Python action plugins can connect. Once listening, it prints `KICAD_API_SOCKET=`, `KICAD_API_TOKEN=`, and `FALCON_API_READY=1`. Save your changes before stopping it.

For long jobs and full tool arguments, see the [MCP reference](https://github.com/hridaya423/kelvin/blob/main/docs/ax/mcp.md) and [long jobs](https://github.com/hridaya423/kelvin/blob/main/docs/ax/long-jobs.md).

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | The command finished and found nothing to report |
| `1` | The command failed, was used wrongly, or had its save held back by checks |
| `2` | A bad command line for `falcon do`, or an incomplete autoroute with `--require-complete` |
| `3` | A project or folder could not be read, `--save` did not save, or `falcon plugin test` found new DRC or ERC errors |
| `5` | Output was written and problems were found: failed rows in `falcon pcb fab`, problems in `falcon fab check`, or findings in `falcon parts check` |

The exact meaning of `1`, `2`, and `3` depends on the command; check each command's `--help` output. Commands that accept `--exit-code-violations` or `--exit-code` return a nonzero code when they find violations or differences.
