# Board layout and routing

This page walks through laying out and routing a `.kicad_pcb` board in Falcon: bringing in footprints from the schematic, setting up the stack-up and design rules, placing and orienting parts, routing tracks and vias, tuning lengths or autorouting, pouring zones, managing layers, and inspecting the finished board.

Open the **Board** view to edit a project's `.kicad_pcb`. The left sidebar holds the appearance panel (**Layers**, **Objects**, and **Nets**), the tool strip sits at the bottom of the canvas, and **Checks** opens on the right. All of KiCad's board menus (**File**, **Edit**, **View**, **Place**, **Route**, **Inspect**, **Tools**, and **Preferences**) are present, and every command named here can be run from the [command palette](window.md#search-and-the-command-palette).

## Get the netlist onto the board

Run **Update PCB from Schematic...** (`F8`) whenever you change the schematic. New footprints arrive beside the board, unrouted, while existing placement and routing stay in place. See [Schematic editing](schematic.md#send-the-schematic-to-the-board).

## Board setup

Open **File > Board Setup...** to configure the board stack-up, net classes, design rule constraints, pre-defined track and via sizes, and the severity of each DRC rule. Falcon saves this setup in the project files so KiCad 10 reads it directly. For board-house stack-ups and the track widths that hit a target impedance, see `falcon pcb stackup` in [Command line](command-line.md).

## Place footprints

- To place a footprint from a library, choose **Place** in the tool strip or press `A`, then search the footprint libraries in the chooser.
- To find a footprint on the board and pick it up, press `T` (**Get and Move Footprint**).
- To move the selection, press `M`.
- To select every unconnected footprint, press `O` (**Select All Unconnected Footprints**), or press `Shift+O` (**Grab Nearest Unconnected Footprints**) to grab the nearest ones.
- To pack selected footprints together and move them, press `P` (**Pack and Move Footprints**).
- To duplicate the selection, press `Ctrl+D`, or press `Ctrl+Shift+D` to duplicate and increment pad numbers. To arrange copies in a pattern, run **Create Array...** (`Ctrl+T`).
- To lock or unlock the selection, press `L` (**Toggle Lock**).
- To measure between two points, choose **Measure** in the tool strip or press `Ctrl+Shift+M`.

### Move, rotate and flip

Items snap to the active grid. Press `N` and `Shift+N` to switch to the next and previous grid, and press `Ctrl+U` to switch units.

- **Rotate by 90 degrees:** Press `R` to rotate counterclockwise and `Shift+R` to rotate clockwise. To change the step angle for each `R` press (default: 90 degrees), open **Preferences > PCB Editor > Editing Options > Step for rotate commands**.
- **Rotate by an exact angle or move to coordinates:** Run **Move Exactly...** (`Shift+M`). The **Move Item** dialog includes a **Rotate** field and a **Rotate around** choice: **Item anchor**, **Selection center**, **Drill/place origin**, or **Local coordinates origin**. To position relative to another object, run **Position Relative To...** (`Shift+P`). To move each selected item one at a time, run **Move Individually** (`Ctrl+M`).
- **Flip sides:** Press `F` (**Change Side / Flip**) to move the selection to the opposite side of the board.
- **Constrain angles:** Turn on **Preferences > PCB Editor > Editing Options > Constrain actions to H, V, 45 degrees** to constrain moves. While drawing, press `Shift+Space` to cycle the line mode.

## Route

Choose **Route** in the tool strip, or press `X` for a single track or `6` for a differential pair. Click a pad or track end to start, click to place corners, and press `End` to finish. Falcon runs KiCad's push-and-shove router.

While you route, a readout beside the track shows the segment length, total net length, width, and an estimated impedance with the stack-up it assumes (for example, **Microstrip over bottom_layer**). The sidebar displays the current route's layer, width, corner mode, and router mode.

Track widths and via sizes come from each net's net class and the pre-defined sizes in **File > Board Setup...**. Run **Differential Pair Dimensions...** to set a differential pair's width, gap, and via gap.

| Action while routing | Key or command |
| --- | --- |
| Place a via and switch layers | `V` |
| Place a blind or buried via, or a microvia | `Alt+Shift+V`, `Ctrl+V` |
| Pick the via layer from a list | `Shift+,` |
| Remove the last segment | `Backspace` |
| Finish the route | `End` |
| Attempt to finish the route to the target | `F` (**Attempt Finish**) |
| Continue from the other end of a track | `Ctrl+E` |
| Switch the bend direction | `/` |
| Set corner style (45 degrees, 90 degrees, arcs) | `Ctrl+W`, `Ctrl+Alt+W`, `Ctrl+Shift+W`, `Alt+W` (`Ctrl+/` cycles them) |
| Pick the next or previous track width | `W`, `Shift+W` |
| Increase or decrease the via size | `'` and `\` |
| Enter a custom track and via size | `Q` |
| Cycle the router mode (shove, walkaround, highlight collisions) | `Shift+R` |
| Open the router settings | **Interactive Router Settings...** (`Ctrl+Shift+,`) |

You can also switch router modes directly with **Router Shove Mode**, **Router Walkaround Mode**, and **Router Highlight Mode**.

To route a selected connection directly, press `Shift+X` (**Route Selected**), or press `Shift+E` to route it from the other end. To adjust an existing track, select it and press `D` (**Drag 45 Degree Mode**) or `G` (**Drag Free Angle**). To remove copper from a selected track, press `Backspace` (**Unroute Segment**) or `Shift+Delete` (**Delete Full Track**).

### Tune length

Run **Route > Tune Length of a Single Track** (`7`), **Tune Length of a Differential Pair** (`8`), or **Tune Skew of a Differential Pair** (`9`) to add meanders to a track. Press `1` and `2` to increase and decrease meander spacing, and `3` and `4` to increase and decrease amplitude. Run **Length Tuning Settings** (`Ctrl+L`) to open the tuner settings.

### Autoroute

Run **Attempt Finish Selected (Autoroute)** (`Shift+F`) to open the **Autoroute** tab in the bottom panel. It routes the whole board, the selected items, or a list of nets in the background. You can stop a run while it is working, inspect routed and failed connections, choose which nets to keep, and press **Keep** (`Ctrl+Enter`) or **Discard** (`Ctrl+Backspace`). One undo removes everything the run added. Existing tracks and vias stay in place unless you allow Falcon to move them.

The autorouter uses through vias and targets small and medium two-layer boards and selected nets. Dense or multilayer boards can leave connections open, and Falcon does not plan BGA escapes. Check its report, refill zones, and run DRC before fabrication. See the [router guide](https://github.com/hridaya423/kelvin/blob/main/docs/release/0.2.0-router.md) for the full checks and limits.

## Zones

- To draw a filled zone, choose **Zone** in the tool strip or press `Alt+Z`.
- To draw a rule area, run **Draw Rule Areas** (`Ctrl+Shift+K`) or pick the second command under **Zone** in the tool strip.
- To cut a hole in a zone, run **Add a Zone Cutout** (`Shift+C`).
- To manage all zones on the board, open **Tools > Zone Manager...**.
- Press `B` (**Fill All Zones**) to fill every zone, and `Ctrl+B` (**Unfill All Zones**) to unfill them. Filling runs in the background, shows progress, and can be cancelled.

For bulk copper cleanup, use **Tools > Cleanup Tracks & Vias...**, **Tools > Remove Unused Pads...**, and **Edit Teardrops...**.

## Layers

Open the **Layers** tab of the appearance panel (`Alt+L`) in the left sidebar to control each layer's visibility, opacity, and color. Click a layer to make it active.

| Display or layer action | Key |
| --- | --- |
| Switch to the next or previous layer | `+`, `-` |
| Switch to the front or back copper layer | `Page Up` (`F.Cu`), `Page Down` (`B.Cu`) |
| Switch layers and place a via while routing | `V` |
| Raise or lower the opacity of the layer | `Shift+]`, `Shift+[` |
| Cycle inactive layer display (normal, dimmed, hidden) | `H` (**Inactive Layer View Mode**) |
| Sketch tracks as outlines | `K` |
| Switch to a layer preset | `Ctrl+Tab` |
| Switch to a viewport | `Shift+Tab` |
| Highlight a net under the cursor | `` ` `` (backquote) over a track or pad (``Shift+` `` clears it) |

**Layer Presets** and **Viewports** at the bottom of the sidebar store reusable layer visibility sets and camera views. The **Objects** tab shows and hides item types such as tracks, vias, pads, zones, and the ratsnest. The **Nets** tab lists every net and sets net colors.

## Inspect

- **Design rule checks:** Run **Run DRC** in the **Checks** panel. See [Checks](checks.md).
- **Clearances, constraints, and counts:** Open **Inspect > Clearance Resolution** to see why two items have a given clearance, **Inspect > Constraints Resolution** to see which constraints apply to an item, and **Inspect > Show Board Statistics** to count board items. Edit custom rules in **Tools > DRC Rule Editor**.
- **Footprints and libraries:** Run **Inspect > Compare Footprint with Library** to check a placed footprint against its library, or **Tools > Update Footprints from Library...** to refresh footprints. Press `Ctrl+E` (**Open in Footprint Editor**) to open the selected footprint in the footprint editor.
- **Ratsnest:** The ratsnest shows unrouted connections as thin lines. Control it with **Show Ratsnest**, **Curved Ratsnest Lines**, and **Local Ratsnest** (for one footprint). Run **Hide Net in Ratsnest** and **Show Net in Ratsnest** to hide or restore one net's lines.
