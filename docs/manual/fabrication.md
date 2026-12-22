# Fabrication output

This page explains how to generate files for a board house, an assembler, or a 3D CAD tool from both the Falcon app and the `falcon` command line, and how to verify them before ordering. Run your design checks first; see [Checks](checks.md).

## Gerbers and drill files

Open the **Board** view and choose an output under **File > Fabrication Outputs**:

| Menu entry | Writes |
| --- | --- |
| **Gerbers (.gbr)...** | One Gerber file per selected layer |
| **Drill Files (.drl)...** | Excellon or Gerber drill files, with an optional map and report |
| **IPC-2581 File (.xml)...** | One IPC-2581 file |
| **ODB++ Output File...** | One ODB++ archive |
| **Component Placement (.pos, .gbr)...** | A pick-and-place file as text, CSV, or Gerber |
| **Footprint Report (.rpt)...** | A report listing footprints and their pads |
| **IPC-D-356 Netlist File...** | An IPC-D-356 netlist for bare-board testing |
| **Bill of Materials...** | A bill of materials generated from the board |

The **File** menu also includes **File > Plot...** and **File > Print...**. In the schematic editor, use **Plot...**, **Print...**, and **Generate Bill of Materials...** for schematic sheets and the schematic BOM.

You can generate the same files from the command line. Each command takes the board file as its last argument, and `-o` sets the output file or folder:

```text
falcon pcb export gerbers -o gerbers/ board.kicad_pcb
falcon pcb export drill -o gerbers/ board.kicad_pcb
falcon pcb export pos --format csv --units mm --side both -o board-pos.csv board.kicad_pcb
falcon pcb export ipc2581 -o board.xml board.kicad_pcb
falcon pcb export odb -o board.zip board.kicad_pcb
falcon pcb export ipcd356 -o board.d356 board.kicad_pcb
falcon pcb jobfile --gerber F.Cu=board-F_Cu.gtl --output board.gbrjob board.kicad_pcb
```

Common flags:

- `--layers F.Cu,B.Cu` limits Gerber output to the layers you name.
- `--board-plot-params` uses the plot settings saved in the board file.
- `--check-zones` refills zones that need it before plotting.
- `--format excellon|gerber`, `--excellon-separate-th`, and `--generate-map` control drill output.
- `--smd-only`, `--exclude-dnp`, and `--variant NAME` filter placement output.

See [Command line](command-line.md#fabrication-files) for the full list of export commands.

## The fab bundle

The **Fab Bundle** plugin writes every file a board house asks for into one folder and checks the board against that house's limits. It supports JLCPCB, PCBWay, and OSH Park.

1. Open the command palette (`Ctrl+K`), type `Fab Bundle`, and pick it to open the options panel.
2. Select the **Board house**, then set any remaining options: **Output folder** (inside the project; defaults to `fab/<house>` when empty), **SMD parts only**, **Run DRC**, **Check zone fills**, and **3D view on the sheet**.
3. Run the export.

The output folder contains the Gerbers and drill files (both loose and zipped), a BOM and placement CSV, a preflight sheet drawing every generated layer, and a report. Each preflight row reads `pass`, `info`, `warn`, or `FAIL`. Any DRC error under the project's own rules, or any feature beyond the board house's published limits, marks a row `FAIL`. Advisory rows (reference text, vias in pads, copper balance) report `info` or `warn` and never fail.

To build the same bundle from the command line:

```text
falcon pcb fab board.kicad_pcb --preset jlcpcb
falcon pcb fab board.kicad_pcb --preset pcbway -o out/pcbway --smd-only
```

Pass `--no-refill` to skip zone refilling and `--no-drc` to skip checks. The command exits with `0` when no row fails, and with `5` when it writes the files with at least one failed row.

To check an existing fabrication folder (including one exported from another tool), run `falcon fab check PROJECT FOLDER`. It reads the saved board and the folder without writing any files. It reports Gerbers that claim the same layer, copper layers that disagree with the board stack, drill coordinates that do not use the board origin, and missing files listed in the job file. Pass `--bare-board` for orders without paste layers, and `--json` for machine-readable output. It exits with `0` for no problems, `5` when it finds at least one problem, and `3` when it cannot read the project or folder.

## Inspect Gerbers

Switch to the **Gerber** viewer before ordering to check the generated files. Use **File > Open Autodetected File(s)...**, **Open Gerber Job File...**, or **Open Zip Archive File...** to load them, and **Export to PCB Editor...** to send loaded layers to a board. The Gerber viewer's shortcuts are listed in [Keyboard shortcuts](keyboard-shortcuts.md).

## Assembly files

- **Interactive HTML BOM:** Open the command palette (`Ctrl+K`) and run **Interactive Assembly BOM**, or run `falcon pcb ibom board.kicad_pcb`. It writes one offline HTML file (`board-bom.html` beside the board by default) with the BOM beside front and back board views, search, pin 1 marks, and check boxes. Pass `--tracks` to draw outer tracks and vias, and `-o FILE.html` to name the output file.
- **Placement file:** `falcon pcb place` exposes placement export options in one command: `--units mm|in`, `--only-smd`, `--exclude-th`, `--exclude-dnp`, `--top`, `--bottom`, `--csv`, `--aux-origin`, `--negate-bottom-x`, and `--variant NAME`, with `-o FILE`.
- **Schematic BOM:** `falcon sch export bom schematic.kicad_sch -o bom.csv` accepts `--fields`, `--labels`, `--group-by`, `--sort-field`, `--exclude-dnp`, and delimiter options.
- **Panels:** The **Panelizer** plugin builds a panel from one board or a mix of two, with mouse-bite tabs or V-score lines, rails, fiducials, and tooling holes. It writes a KiCad board beside the original and checks it with DRC.

## Stack-up and impedance

Run `falcon pcb stackup --list` to list the available board-house stack-ups. Run `falcon pcb stackup --preset ID` to print the track widths for 50 ohm single-ended and 90 and 100 ohm differential lines on each signal layer. When you also pass a board file, Falcon writes that stack-up into the board setup (in place, or to `-o`). Pass `--target CLASS=OHMS` (for example, `--target USB=90d`) to bind a net class to a target impedance so routing picks that width on each layer.

## 3D and image output

| Output | In the app | Command line |
| --- | --- | --- |
| STEP, GLB, BREP, XAO, PLY, STL | **File > Export > STEP/GLB/BREP/XAO/PLY/STL...** | `falcon pcb export step`, `glb`, `brep`, `xao`, `ply`, `stl`, `stpz` |
| VRML | **File > Export > VRML...** | `falcon pcb export vrml` or `falcon pcb vrml --scale FACTOR --origin X,Y` |
| GLB with studio materials, for Blender and web viewers | **File > Export > STEP/GLB/BREP/XAO/PLY/STL...**, format **GLB for Blender and web viewers** | `falcon pcb export glb --studio BOARD` |
| pcb2blender file | Same dialog, format **PCB3D for pcb2blender** | `falcon pcb export pcb3d BOARD` |
| Rendered picture | **3D** view (`Alt+3`) | `falcon pcb render BOARD`, or `falcon pcb render --studio BOARD` for studio lighting |
| Turntable | | `falcon pcb render --studio --turntable 120 BOARD` (writes an MP4 when `ffmpeg` is on your `PATH`) |
| Blender | **Open in Blender** plugin from the command palette | |

The **3D** viewer and 3D exports use the 3D models present on your machine. Run `falcon pcb models BOARD` to list models referenced by the board that are missing, and add `--fetch` to download missing ones from KiCad's model library. Falcon verifies downloaded files against the library's SHA-256 and size and stores them in Falcon's own cache, not inside your project.

Additional KiCad exports live under **File > Export**: Specctra DSN, GenCAD, VRML, IDFv3, Footprint Association (.cmp) File, Hyperlynx, and Footprints. **File > Import** supports Netlist, Specctra Session, and Graphics.
