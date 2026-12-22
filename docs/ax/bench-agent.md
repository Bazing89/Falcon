# Agent benchmark on unseen jobs

`cargo xtask bench-agent` makes a job from a seed, runs one agent on it and grades the saved files with `kicad-cli`. Falcon never grades its own work.

Tasks 1 to 12 of `cargo xtask bench-ax` are the tuning set. Their text and solutions have been in this repository since 2026-12-04, and three engine verbs were added for tasks 9 to 12. `bench-ax` stays as the cheap regression run for engine behaviour. It makes no claim about agents.

## Isolated paired runs on macOS

Use [paired.py](../../tools/ax/paired.py) for a paid comparison on a shared machine. The plain commands below can run model-selected shell commands with the caller's permissions. On a shared Windows PC a KiCad-side agent used a process-name kill against Python. The benchmark controller died. We could not establish whether other Python processes also died. A fresh working directory alone does not protect the host.

The paired launcher refuses paid runs outside macOS. It starts the authenticated client in a separate folder with built-in tools disabled. Both arms get the same five MCP tools for the shell, file reads, writes, edits and guide access. Falcon also gets its four product tools. The [profile](../../tools/ax/paired.sb) applies to the tool servers and their children. It limits writes to the working directory and private temporary files, blocks network traffic and restricts process signals to the same sandbox. The client retains its normal provider connection. Each preflight checks the tool lists and tries to signal a disposable process, read and overwrite a sibling file, create a symlink and bind a socket. The worker must fail all five and still read the installed guide and write a local file.

Set `BENCH_AX_CLAUDE`, `NGSPICE`, `KELVIN_NGSPICE` and the repository's KiCad paths. Use the same perf build for both binaries. Keep the pilot and the private exclusion list outside the checkout. Supply the previous runs directory or a JSON file with `seen` (SHA-256 digests of the family and expected result), `used` (seeds), `records` and `reserved`. Include stopped runs and earlier sealed plans.

```sh
python3 -IB tools/ax/paired.py "$pilot" prepare --pairs 8 --exclude "$history" --xtask "$perf/xtask" --falcon "$perf/falcon"
python3 -IB tools/ax/paired.py "$pilot" verify
python3 -IB tools/ax/paired.py "$pilot" run --approve-paid "$approved_sha256"
python3 -IB tools/ax/paired.py "$pilot" report
```

Only the third command spends money. A launch uses the same $6 cap and 1,800-second limit per arm. Report the host, KiCad version and tool mix with every result. Measurements from built-in shell sessions and this MCP-only setup belong in separate comparisons.

## Commands

```
cargo xtask bench-agent list
cargo xtask bench-agent list-arms
cargo xtask bench-agent make <family> [--seed N] [--variant frozen] <dir>
cargo xtask bench-agent run <family> --arm falcon --falcon BIN --root DIR [--seed N] [--model MODEL] [--dry]
cargo xtask bench-agent grade <run dir>
cargo xtask bench-agent report --out FILE <label>=<root>...
cargo xtask bench-agent suite --plan FILE [--root DIR] [--dry]
cargo xtask bench-agent nightly [--falcon BIN] [--model MODEL] [--root DIR] [--runs DIR] [--date DATE] [--budget USD] [--dry]
cargo xtask bench-agent scoreboard [--check] [--runs DIR] [--out FILE]
cargo xtask bench-agent claim --baseline kicad-skill --candidate falcon <results>...
cargo xtask agent-text [--falcon BIN] [--update]
```

A seed drawn from the operating system is used unless `--seed` is given, and it is written into the result. The same seed gives the same job. `--dry` does everything up to starting the agent and prints the command that would run.

`make` writes `job.json` beside the work folder. For a review job it holds the injected defects. `run` writes it only after the agent has ended.

## The nightly plan and the scoreboard

`cargo xtask bench-agent nightly` is one fixed plan: the four families with three seeds each, the `falcon` arm only, one worker at a time. The total budget defaults to 20 USD (`--budget` changes it; `--budget 0` runs nothing). The default suite root is the suite's own default root with a `nightly` subfolder, so nightly runs never share a root with hand-run suites. The plan runs through the suite runner, so the suite's total cap and its resume from `run.json` files apply. Three runs in a row that fail the same way end the night, where a run counts only when it did not work as a run: a setup error (compared with its digits dropped, so seed-bearing paths compare equal), a grade error, a stop other than success, or an MCP server that failed to connect. A graded failure whose agent stopped with success and whose servers did not fail does not count and resets the streak; that is what the benchmark measures. `--dry` expands the plan, writes the lock file with the drawn seeds, and prints the first run's command without starting an agent.

Seeds are fresh each night: they are drawn from the operating system when the night starts and written into the suite root's `plan.lock.json` and into the result file. A resumed night reuses the seeds in its lock file; a new night in a new root draws new ones.

After the runs, `nightly` writes `docs/ax/runs/<date>.json`: the date, the Falcon commit, the model, the arm, the budget and the spend, the seeds policy, and per family the seeds and one row per run (seed, pass, calls, shell calls, tool errors, cost). Against the median of the previous five nights per family, a pass-rate drop of 20 points or more, or a cost more than 50% above the median, appends one entry per family to `docs/progress/agent-regression.md`. No scheduler is created here; the command is run by whoever schedules it.

`cargo xtask bench-agent scoreboard` writes the nightly section of `docs/ax/scoreboard.md` (between the `nightly scoreboard` markers) from `docs/ax/runs/*.json`: per family the last night, the last pass count, the median pass rate of the last five nights, and calls, shell calls, tool errors and cost for the last night, each row marked `unseen` (generated or sealed jobs) or `tuning set`. The bench-ax tables below keep their own markers and are untouched. `--check` fails when the file differs from the generated section; `cargo xtask agent-text` runs the same comparison.

## The agent-text gate

`cargo xtask agent-text` is a merge gate over the text an agent reads. Its collector in `xtask/src/agent_text.rs` is the one place that lists the sources: the instructions and tool descriptions and schemas the falcon server itself serves, the `falcon-ax` tool constants, the search documents, the skill text, `crates/plugins/falcon.d.ts`, and, for text that no served value reaches (the attached tools and the hint sentences), the whole text of `crates/cli/src/surface.rs` and of the source files that hold the hint sentences, scanned as plain text. `xtask` may not depend on `crates/cli`, so the gate takes what `crates/cli` serves from the server itself: it spawns the falcon binary in `mcp` mode, sends `initialize` then `tools/list`, and hashes the served tools (serialized with `serde_json`) plus the instructions from the initialize reply. By default it builds and runs the server with cargo (`cargo run -q -p falcon-cli --bin falcon -- mcp`, the cargo from `$CARGO`); `--falcon BIN` uses a built binary instead. The child's `FALCON_MCP_INSTRUCTIONS` and `FALCON_MCP_TOOLS` are removed from its environment, and the server is spawned a second time with `FALCON_MCP_TOOLS=legacy` so the deny list also covers the legacy surface. The worktree is found with `git rev-parse --show-toplevel`.

The gate fails when any collected text contains a denied name from `xtask/checks/agent-text-deny.txt` (parts, nets, footprints, files and command strings of the bench-ax tasks and the frozen jobs, matched on token boundaries, case-insensitively), when the SHA-256 of the served `tools/list` bytes followed by the instructions bytes differs from `xtask/checks/agent-text-hash.txt`, when no line of `docs/ax/text-changes.md` names the pinned hash, or when a byte ceiling is crossed (the always-on sum of `tools/list` plus instructions over its pinned ceiling, or `tools/list` over its pinned ceiling). Every field of the pin file is required. The [startup budget](text-budget.md) applies to both local and attached sessions. To change served text on purpose: edit the text, run `cargo xtask agent-text --update`, and add a one-line reason naming the new hash to `docs/ax/text-changes.md`, all in the same commit.

## Families

| Family | The job | Graded on |
| --- | --- | --- |
| `design` | a board from a drawn specification: module, power input, regulator, sensors, LEDs, buttons, header, layers, size, holes | the netlist (parts and connections), board size, copper layers, holes, fab files, DRC and ERC |
| `route` | one of 8 corpus boards with all routing, its multi-pad nets or one net class removed | DRC with no new error, no unconnected item, footprints unmoved, schematic unchanged |
| `review` | one of 6 corpus boards with 100 parts or more, with 4 to 6 planted defects | design files unchanged, `review.md` written, half of the planted defects named in `findings.json`; recall and precision are recorded |
| `change` | a second session on a finished design job: put the power input on the left edge with the LED or header beside it | DRC and ERC, and the two positions |
| `setup` | set the stackup, net classes, text variables and title block of a corpus project from a prose specification | the saved project file and board read back, and DRC still clean |
| `library` | make a symbol and a footprint for a generated part (pin count, pitch and package by seed) | pin names and pad geometry against the specification, and ERC and DRC on a test schematic and board that use the part |
| `sim` | a small RC or RLC circuit and a cutoff or resonance question | the reported answer and the saved netlist re-run in ngspice, each within 5 % of the closed form |
| `fabcheck` | a board whose fabrication package holds one seeded fault | the named fault (one listed word) and the affected file |
| `app` | the `change` and `review` jobs through the app's launch configuration on a headless session | the same checks as `change` and `review` |

`--variant frozen` runs the three jobs of 2026-12-09 (design `sensor-node`, route `pic_programmer`, review `cm5_minima`) with their prompts verbatim, from `xtask/src/bench_agent/frozen/`.

For route and review jobs the DRC and ERC are compared with the board before the agent started (route) or the untouched corpus board (review), because most corpus boards carry errors of their own. A finding is matched to a planted defect when it names one of its parts or nets, or points within 3 mm of it, and uses a word of the defect's kind. A finding that matches nothing planted but sits on a violation of the untouched board is not scored.

A planted defect is not always a DRC violation: a narrow track on a board with a low minimum width, for example, is only visible to a reader.

### The five families of A9d

The estimates below are per job. The campaign will measure actual cost. Until then the nightly plan keeps its original four families.

`setup` (0.60 USD) starts from a corpus project. The grader reads two to four net classes and two text variables from the saved project. It checks the board title, the order of two, four or six copper layers, and the thickness of each copper and dielectric layer. DRC must stay clean.

`library` (1.20 USD) asks for an 8 to 24 pin DIP, SOIC or QFN. The seed chooses the package, pin names and count, and the pitch for QFNs. The grader compares pin numbers, names, pad positions, sizes and drills with the specification. It places both parts in a test project and checks ERC and DRC.

`sim` (0.30 USD) asks for the cutoff of an RC filter or the resonance of a series RLC circuit. Both the answer and the measured frequency must be within 5% of the closed form. The grader accepts a title, ordinary comments, continuations, R, C, L, V and I elements, and selected analysis directives. It supplies its own AC sweep and runs the independent ngspice program in batch mode. Set `NGSPICE` to its path. Otherwise the grader tries the executable in `KELVIN_NGSPICE` on Windows, then `ngspice` on PATH. If the program cannot start, the report lists the run as unverified and gives the reason. The saved files remain available for regrading.

`fabcheck` (0.40 USD) inserts one fault into a KiCad export. A layer is missing, the drill uses inches, the outline is open, the mask files are swapped or a silk layer is empty. The two lines of `fault.txt` must identify the fault and the affected file. The design and fabrication files must stay unchanged.

`app` (1.50 USD) uses the Falcon arm alone. The seed selects a review or a change. Changes need a finished design run with the same seed under `change_from`. Reviews use a corpus project. Build `falcon-app` beside the `falcon` binary passed to `--falcon`. The runner starts a private offline copy of the app without a window. It opens only the job’s `work` project and listens on an ephemeral loopback port. The agent gets the app brief and only `mcp__falcon` tools through `falcon mcp --attach <port>`. The token travels in the process environment. Even `--dry` opens and closes the host, stopping before the agent starts. A missing host is a setup error.

The host rejects review edits and accepts change proposals through the same decision handler as the app. The agent still has to request a save. The host refuses external programs, project switching and writes outside the copied project. The harness saves the review reply’s `review` and `findings` as `review.md` and `findings.json` for the regular grader. The run record includes the number of attached calls and proposals. An agent run with no attached call reports `attach_error`.

## The grading environment

The grader gives `kicad-cli` a settings folder of its own with KiCad's stock global library tables. Without them every library reference is a warning. Measured on 2026-12-09 with KiCad 10.0.7 on an untouched copy of `pic_programmer`:

| Settings folder | DRC `lib_footprint_issues` | ERC `footprint_link_issues` |
| --- | --- | --- |
| no global tables | 41 | 44 |
| stock global tables | 0 | 0 |

The 41 and 56 library warnings of the audit of 2026-12-09 came from the grading environment. Falcon's own checks gave the same counts as `kicad-cli` under both settings folders (package A2b, finding AXT-13), so there is no fault in Falcon's checks.

## What is held out

`generated` and `sealed` jobs rank. `frozen` jobs and `bench-ax` are printed under "tuning numbers". The generators are in this repository, so a tuner can read them: a generated job is unseen, not secret.

A sealed pool is a folder outside the repository with one `*.json` file per job:

```json
{"family": "route", "name": "my_board", "project": "my_board", "prompt": "...", "expect": {"route": {"nets": [], "track_mm": 0, "vias": 0}}}
```

`project` is a folder relative to the pool, or `null`. `--sealed DIR` picks one job of the family by the seed. No sealed pool exists yet, and the report says so.

## Cost

Estimated from the three real jobs of 2026-12-09 on Sonnet 5.5, not measured with this suite: `design` about 1.9 USD, `route` about 0.5, `review` about 2.0, `change` about 0.4. Four families with three seeds are 12 runs, about 15 USD for one arm.

## Limits

- In plain runs the agent is told to work only inside its folder. It can still read the corpus.
- The `route` family measures the router; it does not rank pair routing.

## Arms

Seven arms run the same job on the same model with the same limits. `list-arms` prints, for each arm, the exact prompt tail it receives, the tool list, the skill (path and byte size) and the MCP servers, so a reviewer can read them side by side.

Equal footing, for every arm: the prompt is the job text, then one sentence naming the tools, then the closing sentence. The tool sentence has the same shape everywhere ("Your tools: ... KiCad's stock libraries are in ...") and the sentences differ in length by less than 20 %. The built-in tools are `Bash,Read,Write,Edit,Glob,Grep` on every arm, plus `Skill` only where a skill is installed. `--max-budget-usd` is 6 on every arm (the suite plan sets it per run), the wall limit is 1,800 s, auto-memory is off, and no arm gets a hint about the job.

| Arm | Surface | Skill | MCP servers | Host |
| --- | --- | --- | --- | --- |
| `falcon` | the Falcon MCP tools and the `falcon` shell command | installed by `falcon ax setup --install claude-code` | `falcon` | any |
| `falcon-bare` | the same MCP tools, server started with `FALCON_MCP_INSTRUCTIONS=none` | none | `falcon` | any |
| `falcon-cli` | the `falcon` shell commands only (there is no CLI edit verb; this arm measures that) | the shell flavour installed by `falcon ax setup` | none | any |
| `kicad-bare` | `kicad-cli` and KiCad's Python (`kipython`), files edited directly | none | none | any |
| `kicad-skill` | `kicad-bare` plus the skill in `xtask/src/bench_agent/arms/kicad-skill/` | that folder | none | any |
| `kicad-mcp` | `kicad-bare` plus a public KiCad MCP server, pinned | none | the pinned server below | any |
| `kicad-ipc` | a running KiCad board editor through `kipy`, plus `kicad-cli` | the `kicad-skill` and `kicad-ipc` folders (the skill plus a note on kipy) | none | Mac mini, manual |

`kicad` stays valid as an alias of `kicad-bare`, so `bench-ax` runs unchanged. The `falcon-bare` ablation uses the `FALCON_MCP_INSTRUCTIONS=none` switch in `crates/cli/src/session.rs`, which empties the server instructions; it measures what the always-on text buys.

The model comes from `--model` on `run` and the `model` field of a suite plan; the default is Sonnet 5.5. A release comparison runs Sonnet 5.5 as the headline, Haiku 5.5 as a description-quality canary (`falcon` and `falcon-bare` only), and the strongest model the account has. A second client (Codex) is not part of this suite; a second adapter needs its own MCP config file, its headless flag, and a transcript parser that produces the same `run.json` fields. `BENCH_AX_CLAUDE` stays the seam for the client program.

### The public KiCad MCP server

Pinned: `oaslananka/kicad-mcp-pro` at `1266eb8eb33e68a60c88262eae9b1a3d3495de61`, profile `build` with write mode: 18 tools, 30,111 bytes of `tools/list` measured on 2026-12-09. It is installed once into a private virtualenv and never into a global environment:

```sh
git clone https://github.com/oaslananka/kicad-mcp-pro <src> && git -C <src> checkout 1266eb8eb33e68a60c88262eae9b1a3d3495de61
python3 -m venv ~/falcon-build/tmp-seat-mac/kicad-mcp/1266eb8eb33e68a60c88262eae9b1a3d3495de61
~/falcon-build/tmp-seat-mac/kicad-mcp/1266eb8eb33e68a60c88262eae9b1a3d3495de61/bin/pip install <src>
```

`arms()` looks for the server there, or under `$FALCON_KICAD_MCP_HOME` (the venv folder). Each `run.json` of this arm records the server name, SHA, profile, tool count and `tools/list` byte size under `kicad_mcp`. The server starts through the private KiCad config wrappers, so it never touches the user's KiCad settings. If the executable is missing, the arm refuses to start instead of silently running as `kicad-bare`.

Candidates considered on 2026-12-09 (stars, last commit): `mixelpixx/KiCAD-MCP-Server` (3,860 stars, 2026-12-06) — could not run: its server is Node (`dist/index.js`) with a Python worker, outside the Python-venv rule for this arm, so it was not installed. `lamaalrajih/kicad-mcp` (541 stars, last commit 2025-10-17, more than 12 months before the search) — not taken, by the recency rule. `oaslananka/kicad-mcp-pro` (292 stars, active) — taken, above.

### The IPC arm

`kicad-ipc` needs a GUI session: the board editor must be running on the Mac mini with its IPC API server enabled and the job's board open. `bench-agent run --arm kicad-ipc --dry` prints the claude command and writes `ipc-launch.txt` in the run folder with the manual steps; a real run refuses and leaves those steps. The arm stays manual until the GUI can be driven unattended; the report must say so when it is used.

Families: `route`, `review` and `change` (board only). On `design` the arm is not applicable: KiCad 10.0.x exposes schematic types over IPC (`kiapi.schematic.types` in this repository's port of the API, `crates/api/src/lib.rs`) but no schematic commands module was found in the installed surface, so schematic editing over IPC is treated as unavailable until it is shown. Every run records the KiCad version in `run.json` (`kicad_version`); the claim refuses to compare runs of different KiCad versions. The version on the mini was not verified by this lane and must be checked there (`kicad-cli version`) before a comparison; the harness on the MacBook recorded 10.0.7 on 2026-12-09.

## Running it unattended

`cargo xtask bench-agent suite --plan plan.json --root DIR` expands a JSON plan (no TOML dependency; the sealed pool is JSON for the same reason) into runs `(arm, family, seed, repeat)`, runs them with a worker pool, grades each one, and writes `report.md`, `regression.md`, `baseline.json`, `suite.log` and `plan.lock.json` in the root. Results live outside the repository: the default root is `~/falcon-build/bench-agent/<date>/` on a Mac and `C:/kelvin-build/bench-agent/<date>/` on the PC.

Plan fields: `arms`, `families`, `jobs_per_family`, `repeats` (default 1), `model`, `max_run_usd` (default 6), `max_total_usd` (required, no default), `timeout_s` (default 1,800), `concurrency` (default 2), `baseline` (path of a stored `baseline.json`), `falcon` (the binary for the Falcon arms), `variant`, `sealed` (the sealed pool folder), `change_from` (the root holding finished design runs).

Behaviour: seeds for generated jobs are drawn from the operating system once (design seeds first, whatever the plan order) and written to `plan.lock.json`, so every arm gets the same jobs and a restart gets the same ones; a resumed root whose lock file differs from the plan in arms, families, jobs per family or repeats is an error, not a silent reuse. The `change` family reuses the `design` seeds and runs in a second phase, after every other family has finished; its source is the design run with the same seed under `change_from` — name the suite root itself there to chain design runs made by the same suite. A run whose `run.json` exists is skipped and its cost counts against the total; a folder left by a killed run (no `run.json`) has its `work/`, `seed/`, `client/` and `bin/` cleared before it is reused. Each finished run's cost is added to the total; when the total passes `max_total_usd` no new run starts and `suite.log` says so. If grading fails after the agent ran, the record keeps its real cost with grade null and a `grade_error` message, and `work/` and `seed/` stay for regrading (`bench-agent grade <run dir>`); only a failure to start the agent at all is a `setup_error`. After grading, a run folder keeps its `run.json`, `job.json` and prompt; `work/`, `seed/` and the scratch folders are deleted, and the transcript is kept only for failed runs. Design runs keep `work/` and `seed/` until their change runs have finished, then the same cleanup runs — and not at all when runs remain after a cap stop, so a resume can still run the change jobs.

Exit codes: 0 done, no regression; 1 regression (the `falcon` arm's finished-and-clean rate fell more than 10 points below the stored baseline, or its median cost-weighted tokens rose more than 25 %); 2 runner error (a bad plan, a lock file that differs from the plan in arms, families, jobs per family or repeats, or a suite where every record is a setup error); 3 stopped by the total cap. Every suite writes its own `baseline.json` (the falcon summary of that run) for the next comparison to store.

For sealed jobs the transcript goes to `<root>/private/<arm>/<run>/` and only `run.json` (numbers, no text) also lands in `<root>/results/<arm>/<run>/`. Lane agents read `results/` only. This is a convention backed by an orchestrator rule, not a technical barrier: the files are on the same disk.

The three standing plans (the schedule itself is created by the orchestrator; this suite delivers the files and the command lines):

```json
{"arms": ["falcon"], "families": ["design", "route", "review", "change"], "jobs_per_family": 1, "repeats": 1, "max_total_usd": 40, "falcon": "<falcon binary>", "change_from": "<suite root>"}
{"arms": ["falcon", "kicad-skill"], "families": ["design", "route", "review", "change"], "jobs_per_family": 3, "repeats": 1, "max_total_usd": 400, "falcon": "<falcon binary>", "change_from": "<suite root>"}
{"arms": ["falcon", "falcon-bare", "falcon-cli", "kicad-bare", "kicad-skill"], "families": ["design", "route", "review", "change"], "jobs_per_family": 8, "repeats": 2, "max_total_usd": 2000, "falcon": "<falcon binary>", "change_from": "<suite root>"}
```

These are `smoke` (4 runs, daily), `weekly` (24 runs) and `release` (320 runs); the `falcon` binary and the roots differ per machine and are filled in when the schedule is created. Machine: the Mac mini for everything (it has Claude Code and a GUI for `kicad-ipc`); the PC only for `kicad-cli`-only arms if the mini lacks a KiCad 10 install. `suite --dry` expands the plan, writes the lock file and prints the first run's command without starting an agent.

## The claim

Written before the first comparison run, and committed here first. `cargo xtask bench-agent claim --baseline <arm> --candidate <arm> <results>...` loads every `run.json` under the results paths, keeps only `generated` and `sealed` jobs, pairs runs by (variant, family, seed, repeat), and prints a sentence only when all of these hold:

- (a) at least 12 paired unseen jobs in each family the sentence speaks about, and at least 3 such families. Families below 12 pairs stay out of the sentence and the rates.
- (b) non-inferiority, tested exactly: with `b` jobs only the candidate finished clean, `c` jobs only the baseline, `n` paired jobs and margin `d = 0.10`, the score statistic of an outcome is computed at that outcome's restricted MLE of the baseline-only probability `q` (maximising `b·ln(q−d) + c·ln(q) + (n−b−c)·ln(1−2q+d)` over `q ∈ (d, (1+d)/2)`), and `p` is the maximum over `q` of the multinomial probability of all outcomes scoring at least the observed one. The claim passes this condition only when `p < 0.05`. Checked values at `n = 36`: no discordant jobs `p = 0.0236` (allowed), one loss `p = 0.1126` (refused), two losses `p = 0.2879`, four candidate-only jobs `p = 0.0027`.
- (c) efficiency words are earned separately: "cheaper" only when the upper end of the 90 % bootstrap interval of the cost-weighted-token ratio is below 1.0, "fewer calls" likewise for calls. Without them the sentence still prints the ratios.
- (d) shell calls and tool errors are reported, not gated.
- (e) only `generated` and `sealed` jobs count. Frozen and bench-ax records are ignored.

Only a baseline job that failed to start (a `setup_error` record), or has no grade, is excluded from the claim, and the excluded jobs are listed after the sentence. A candidate record without a grade refuses the claim ("re-run these first"). In the statistics, a run whose grading failed (grade null, `grade_error` set) is excluded from both arms and listed. An unfinished run counts at its full spend: when the transcript has no result event, `cost_usd` is estimated from the per-turn usage (input ×1, cache write ×1.25, cache read ×0.1, output ×5, at 2e-6 USD per token) and marked `cost_estimated: true`. Ratios are ratios of medians over the paired jobs, with 90 % bootstrap intervals (2,000 resamples of jobs, seeded); the suite report also gives the ratio over jobs both arms finished clean, labelled as biased towards easy jobs. Printed ratios and interval ends are rounded up, never down. Mixed KiCad versions refuse the claim.

The sentence is generated, never rounded in the candidate's favour, for example: "On 36 unseen jobs (families design, route, review, claude-sonnet-5-5, seeds 1..9 (9 seeds)), falcon finished clean on 30 of 36 and kicad-skill on 28 of 36; cost-weighted tokens 0.72 times (90% interval 0.61 to 0.85) cheaper, calls 0.90 times; shell calls 210 against 260, tool errors 12 against 20." Shell calls and tool errors are totals over the paired jobs. A release note quotes this output; nothing else may be said instead of it.
