# Three release jobs

Use a disposable Windows runner with Git Bash, the private KiCad wrapper, Python 3, the candidate `falcon` and `xtask` on PATH, and a Claude Code login supplied through the runner environment. Set `KELVIN_REF` to the reference root. The launcher creates a new directory under TMP for each job. It prints that directory on stderr. Keep it private because it holds the transcript and client settings.

Run `SEED=0 xtask/ax-jobs/run.sh j1`, then repeat for `j2` and `j3`. This prepares the projects and prints the launch plan. For j1, seed modulo three selects the audited ESP32-C3 design, an ESP32-S3 design, or an ESP32-WROOM-32 design. Without SEED the launcher draws a seed.

Only after the owner approves the campaign, add `--live` to each command. That spends the owner's subscription. Each run has a $12 cap and a 50-minute timeout. The launcher runs `falcon ax setup --install claude-code` in an isolated client directory. Claude Code runs headless on `claude-sonnet-5-5` with the default Falcon MCP tools, Bash, Read, Write and Edit. The reviewer runs KiCad DRC independently on the result.

| Job | Required output | Audit non-Falcon calls | Audit errors |
| --- | --- | ---: | ---: |
| j1 | sensor-node project, board, schematic and fabrication files | 20 | 8 |
| j2 | rerouted pic_programmer | 0 | 1 |
| j3 | review.md and three new PNGs, CM5 design unchanged | 17 | 1 |

Each job needs a successful final message, its files, zero DRC errors and zero unconnected items. Each count may exceed its audit value by at most 25%. Use the first approved release run as the next baseline. To score a saved run again, use `python3 xtask/ax-jobs/analyze.py RUN_DIRECTORY j1` with the matching job name. It prints one JSON line and exits nonzero on failure.
