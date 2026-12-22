# The window

This page explains how Falcon's single window is arranged so you can open projects, switch editors, split the workspace, find commands, and move around the canvas.

Falcon puts all of its editors in one window. The title bar holds the project name and the view switch, the canvas fills the center, editing tools sit in a strip at the bottom of the canvas, and **Checks** opens on the right.

![The Board view of a demo project: the appearance panel at the left, the Board, Schematic, and 3D switch in the title bar, the tool strip at the bottom of the canvas, and the Checks button at the top right.](images/window-board.png)

## Projects and tabs

When you start Falcon, the start screen lists **Recent projects**, or **Demo projects** if you have none. Choose **New project** or **Open Project** to create or open a `.kicad_pro` file.

Each project opens in its own tab. Click the project name in the title bar to open the project menu, where you can switch between open projects or use **Open Recent**, **Open Project...**, **New Project...**, **Editors**, **Show in Finder** (**Show in File Manager** on Windows and Linux), and **Close Project**. If the project is under version control, the menu also shows **Edit history** and the current git **Branch**.

- To open another project in a new tab, run **Open Another Project** (`Ctrl+Alt+T`).
- To switch to the next or previous project tab, press `Ctrl+Shift+]` or `Ctrl+Shift+[`.
- To return to the start screen, run **Switch to Project Manager** (`Alt+M`).

Falcon opens and saves the project's KiCad 10 files directly. If another program changes an open project file on disk (for example, an agent editing it through `falcon mcp`), a dialog displays `<file> changed on disk` with two choices: **Reload** loads the updated project from disk, and **Keep this copy** keeps what the tab currently holds so your next save overwrites the change on disk.

## Views

Use the view switch in the title bar to pick one of six editors for the open project:

| View | What it edits |
| --- | --- |
| **Board** | The PCB (`.kicad_pcb`) |
| **Schematic** | The schematic sheets (`.kicad_sch`) |
| **3D** | The board in 3D |
| **Gerber** | Gerber and drill files, for inspecting fabrication output |
| **Footprint** | Library footprints |
| **Symbol** | Library symbols |

Press `Ctrl+1` to switch from the schematic to the board, and `Ctrl+2` to switch from the board to the schematic. Press `Alt+3` to open the **3D** view and `Ctrl+3` to open the **Gerber** viewer. To open the **Footprint** or **Symbol** view, run **Footprint Editor** or **Symbol Editor** from the command palette. In a narrow window, the view switch collapses into a **Views** menu.

## Split view

Split view places two editors side by side, each with its own camera. Click the split icon in the title bar, or press `Ctrl+Shift+\`, to turn it on or off.

Click the chevron beside the split icon to open the split menu:

- Choose **Split with Schematic**, **Split with Board**, or **Split with 3D Viewer** to pick the partner view for the active editor.
- Turn on **Link Selection** to share one selection between both editors. Selecting `U3` in the schematic then selects `U3` on the board.
- Choose **Swap Sides** (`Ctrl+Alt+Shift+\`) to exchange the left and right editors.
- Choose **Close Split** to return to one editor.

Press `Ctrl+Alt+Left` and `Ctrl+Alt+Right` to move focus between the two sides, and press `Ctrl+Alt+\` to expand the focused side to the full window width. If the window is too narrow for two editors, Falcon keeps one open and says so on the split button.

## The tool strip

Editing tools sit in a strip at the bottom of the canvas. The tools match the active view. The [terminal drawer](ai.md#the-terminal-drawer-inside-falcon) opens below the canvas and its tools.

- **Board view:** **Select**, **Place** (footprints and vias), **Route** (single track, differential pair, and the three length tuners), **Zone** (filled zones and rule areas), **Draw** (line, rectangle, circle, arc, Bezier, polygon, text, text box, and table), and **Measure**.
- **Schematic view:** **Select**, **Symbol**, **Wire** (wires, buses, bus entries, junctions, and no-connect flags), **Power**, **Label** (label, global label, hierarchical label, and directive label), **Text**, and **Draw** (sheets, sheet pins, lines, rectangles, circles, arcs, Bezier curves, rule areas, and images).

A button with a small chevron contains more than one command. Hover over any button to see its name and shortcut. If the window is too narrow for the full strip, the remaining tools move under a **More tools** button. To choose which buttons appear and set their order, open the editor's **Toolbars** page in **Preferences** (for example, **PCB Editor > Toolbars**).

## Panels

Falcon keeps secondary panels tucked around the edges of the canvas. Press `Ctrl+\` to hide or show all panels at once.

- **Sidebar (left):** Toggle it with the sidebar button in the title bar or by running **Show Sidebar**. In the board view, it holds the appearance panel (**Layers**, **Objects**, and **Nets**), layer presets, viewports, and the current selection. In the schematic view, it holds the **Sheets** tree. At the bottom of the sidebar, the **Selection Filter** (`Alt+F`) limits which object types a click can select.
- **Checks (right):** Press `Alt+C` or click **Checks** in the title bar to run DRC, ERC, and schematic parity. See [Checks](checks.md).
- **Properties:** Press `Alt+I` to edit the selected item in place.
- **Net inspector (bottom):** Run **Net Inspector** from the command palette.
- **Search (bottom):** Press `Ctrl+G` in the board or schematic editor. On the board, it lists footprints, zones, nets, ratsnest, text, groups, and drills. On the schematic, it lists symbols, power, text, labels, and groups.

The footer of the canvas displays the current grid size and zoom level.

## Search and the command palette

Click the magnifier in the title bar, or press `Ctrl+K` (`Cmd+K` on macOS), to open the command palette. With no prefix, it searches commands, parts, nets, and check findings together; an empty box lists your recent commands and suggestions. Choose a part or net to select it and bring it into view, or choose a command to run it. Every command named in this manual can be run from the command palette by name.

Type a prefix to limit the search to one category:

| Prefix | Searches |
| --- | --- |
| `>` | Commands |
| `@` | Parts, by reference or value |
| `#` | Nets |
| `!` | Check findings (DRC and ERC) |
| `/` | Menu items, by their path |

For text search inside the active editor, press `Ctrl+F` to open **Find**, then press `F3` and `Shift+F3` to step to the next and previous match. In the schematic editor, press `Ctrl+Alt+F` to open **Find and Replace**.

## Menus

All of KiCad's menus are present. On macOS, open them from the system menu bar. On Windows and Linux, open them from the **Menu** button in the title bar. Each editor has **File**, **Edit**, **View**, **Place**, **Route** (board only), **Inspect**, **Tools**, **Preferences**, and **Help**.

The **Help** menu gives you direct links and references:

- **Help > Falcon Manual** opens the first page of this manual (requires an internet connection).
- **Help > Help** opens the manual page for the active editor: Board, Schematic, or Fabrication for the Gerber viewer (requires an internet connection).
- **Help > Coming from KiCad** explains the differences for KiCad users.
- **Help > List Hotkeys** shows the keyboard shortcuts.
- **Help > Report Bug** opens a new GitHub issue with the version details filled in.

## View controls

| Action | Input |
| --- | --- |
| Zoom to fit the board or sheet | `Ctrl+0` or `Shift+1` |
| Zoom in and out | Scroll wheel, trackpad pinch, or `Ctrl++` and `Ctrl+-` |
| Pan | Drag with the middle or right mouse button, or scroll with two fingers on a trackpad |
| Cycle the grid size | `N` |
| Switch between inches, mils, and millimeters | `Ctrl+U` |
| Highlight the net under the cursor | `` ` `` (backquote) |

See [Keyboard shortcuts](keyboard-shortcuts.md) for the complete list.
