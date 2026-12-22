"""Freeze matched jobs without model calls. A separate, digest-bound command spends money."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import paired_client
import paired_guard

FAMILIES = ["design", "design", "route", "review", "setup", "library", "sim", "fabcheck"]
ARMS = ["falcon", "kicad-skill"]
MODEL = "claude-sonnet-5-5"
NOTICE = "Your tool guide is installed as a project skill."


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, data):
    with path.open("x", encoding="utf-8") as out:
        json.dump(data, out, sort_keys=True, indent=2)


def digest(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


def fingerprint(data):
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()


def tree(path):
    require(path.is_dir(), f"Missing {path.name} directory")
    return fingerprint({p.relative_to(path).as_posix(): digest(p) for p in path.rglob("*") if p.is_file()})


def key(job):
    return fingerprint([job["family"], job["expect"]])


def candidates(pool, seen):
    available = {family: [] for family in FAMILIES}
    unique = set()
    for family, entries in available.items():
        base = pool / family
        require(base.is_dir() and not base.is_symlink(), f"Missing {family} pool")
        for entry in sorted(p for p in base.iterdir() if p.is_dir()):
            require(not entry.is_symlink() and all(not p.is_symlink() and (p.is_file() or p.is_dir())
                    for p in entry.rglob("*")), f"Non-regular {family} input")
            expected = {"input", "spec.json"}
            if family == "review":
                expected.add("baseline")
            require({p.name for p in entry.iterdir()} == expected, f"Unexpected {family} case layout")
            spec = read(entry / "spec.json")
            name = spec.get("name")
            require(spec.get("project") == "input" and spec.get("family") == family and
                    list(spec["expect"]) == [family] and spec["prompt"].strip() and
                    name not in ("", ".", "..") and Path(name).name == name and "\\" not in name,
                    f"Invalid {family} contract")
            require((entry / "input").is_dir(), f"Missing {family} input")
            if family == "review":
                board = name + ".kicad_pcb"
                require(digest(entry / "input" / board) != digest(entry / "baseline" / board),
                        "Review board is identical to its reference")
            identity = key(spec)
            require(identity not in unique, f"Duplicate {family} case in pool")
            unique.add(identity)
            if identity not in seen:
                entries.append(entry)
    return available


def invoke(xtask, *args, env=None):
    result = subprocess.run([xtask, "bench-agent", *args], capture_output=True, encoding="utf-8", errors="replace", env=env)
    if result.returncode:
        raise SystemExit(f"bench-agent {args[0]} exited {result.returncode}. " + result.stderr[-600:])
    return result.stdout


def sample(xtask, dest, family, seen, used):
    for _ in range(100):
        seed = secrets.randbits(63)
        if seed in used:
            continue
        with tempfile.TemporaryDirectory() as tmp:
            invoke(xtask, "make", family, "--seed", str(seed), tmp)
            job = read(Path(tmp) / "job.json")
            identity = key(job)
            if identity in seen:
                continue
            seen.add(identity)
            used.add(seed)
            spec = {k: job[k] for k in ("family", "name", "expect", "prompt")}
            if family == "design":
                spec["prompt"] += ("\nSave all three project files directly here using the requested project name."
                                   " Save the board with its zones filled. Include layer identification in the Gerbers.")
            dest.mkdir(parents=True)
            shutil.copytree(Path(tmp) / "seed", dest / "input")
            write(dest / "spec.json", dict(spec, project="input"))
            return seed
    raise SystemExit(f"No fresh {family} case. Nothing launched.")


def trial(plan, root, case, arm, directory, dry):
    spec = root / "specs" / case["id"]
    args = ["run", case["family"], "--sealed", spec, "--arm", arm, "--seed", str(case["seed"]),
            "--falcon", plan["falcon"], "--root", directory, "--model", MODEL, "--timeout", "1800"]
    if dry:
        args.append("--dry")
    tools = json.loads(invoke(plan["xtask"], "tool-paths"))
    with tempfile.TemporaryDirectory(prefix="paired-libraries-") as tmp:
        config = Path(tmp) / "config"
        tables = config / "10.0"
        tables.mkdir(parents=True)
        for name in ("sym-lib-table", "fp-lib-table"):
            shutil.copyfile(tools[name], tables / name)
            require(digest(tables / name) == plan["pins"]["tools"][name], "Stock table changed")
        env = dict(os.environ, KICAD_CONFIG_HOME=str(config), KICAD_CACHE_HOME=str(Path(tmp) / "cache"))
        env["PAIRED_CLIENT"] = str(Path(os.environ["BENCH_AX_CLAUDE"]).resolve())
        env["BENCH_AX_CLAUDE"] = str(HERE / "paired_client.py")
        output = invoke(plan["xtask"], *args, env=env)
        if dry and sys.platform == "darwin":
            folder = directory / arm / f"{case['family']}-sealed-{case['seed']}"
            entries = paired_client.servers(folder, read(folder / "mcp.json")["mcpServers"], Path(tmp))
            paired_guard.check(entries, folder)
    folder = directory / arm / f"{case['family']}-sealed-{case['seed']}"
    job = read(folder / "job.json")
    prompt = (folder / "prompt.txt").read_text(encoding="utf-8")
    wanted = read(spec / "spec.json")
    require(all(job[k] == wanted[k] for k in ("family", "name", "expect", "prompt")), "Changed task")
    require(prompt.startswith(wanted["prompt"].strip()) and prompt.count(NOTICE) == 1, "Missing task or guidance")
    require(tree(folder / "seed") == tree(spec / "input"), "Different starting files")
    if (spec / "baseline").exists():
        require(tree(folder / "baseline") == tree(spec / "baseline"), "Different grading reference")
    skills = folder / "client/.claude/skills"
    require(len(list(skills.glob("*/SKILL.md"))) == 1, "Expected one guide")
    servers = read(folder / "mcp.json")["mcpServers"]
    require(set(servers) == ({"falcon"} if arm == "falcon" else set()), "Unexpected MCP configuration")
    if dry:
        require("Grep,Skill" in output and "--strict-mcp-config" in output, "Expected the guided tool set")
        require(tree(folder / "work") == tree(folder / "seed"), "Changed workspace")
        require('"--max-budget-usd" "6"' in output and MODEL in output, "Unexpected model or budget")
    return [tree(skills), digest(folder / "prompt.txt"), fingerprint(servers)]


def schedule(plan):
    for case in plan["cases"]:
        when = case.get("reference")
        if when == "before":
            yield case, "falcon", True
        for arm in case["order"]:
            yield case, arm, False
        if when == "after":
            yield case, "falcon", True


def build_for(plan, reference):
    return dict(plan, falcon=plan["reference"]) if reference else plan


def preflight(plan, root):
    found = {"checks": {}}
    if "reference" in plan:
        found["reference_checks"] = {}
    with tempfile.TemporaryDirectory() as tmp:
        for case, arm, reference in schedule(plan):
            label = case["id"] + "-" + arm
            key = "reference_checks" if reference else "checks"
            found[key][label] = trial(build_for(plan, reference), root, case, arm, Path(tmp) / key / label, True)
    return found


def pins(plan, root):
    tools = json.loads(invoke(plan["xtask"], "tool-paths"))
    return {**{k: digest(Path(plan[k])) for k in ("xtask", "falcon", "reference") if k in plan},
            "runner": {name: digest(HERE / name) for name in
                       ("paired.py", "paired_client.py", "paired.sb", "paired_guard.py", "trial_tools.py")},
            "python": digest(Path(sys.executable)), "specs": tree(root / "specs"),
            "client": digest(Path(os.environ["BENCH_AX_CLAUDE"])), "tools": {k: digest(Path(v)) for k, v in tools.items()}}


def draw_order(pairs, rng):
    families = list(dict.fromkeys(FAMILIES))
    if pairs == 28:
        draw = [(family, first) for family in families for first in (0, 1, 0, 1)]
    else:
        families = FAMILIES if pairs >= 8 else rng.sample(families, 4)
        order = [0, 1] * (len(families) // 2)
        rng.shuffle(order)
        draw = list(zip(families, order))
        if pairs == 16:
            draw.extend((family, 1 - first) for family, first in zip(families, order))
    rng.shuffle(draw)
    return draw


def add_reference(cases, rng):
    for family in dict.fromkeys(FAMILIES):
        slots = ["before", "after"]
        rng.shuffle(slots)
        for first, slot in zip(ARMS, slots):
            eligible = [c for c in cases if c["family"] == family and c["order"][0] == first]
            rng.choice(eligible)["reference"] = slot


def prepare(root, args):
    require(not args.reference or (args.pairs == 28 and args.pool),
            "A reference build needs the balanced 28-pair sealed pool.")
    if args.exclude.is_file():
        prior = read(args.exclude)
        seen, used = set(prior["seen"]), set(prior["used"])
        records, reserved = prior["records"], prior["reserved"]
    else:
        history = [read(p) for p in args.exclude.rglob("job.json")]
        sealed = list(args.exclude.rglob("specs/*/spec.json"))
        records, reserved = len(history), len(sealed)
        seen = {key(job) for job in history}
        seen.update(key(read(path)) for path in sealed)
        used = {job["seed"] for job in history}
        for lock in args.exclude.rglob("plan.lock.json"):
            used.update(case["seed"] for case in read(lock).get("cases", []))
    require(records and seen and used, "No previous tasks found. Check --exclude.")
    pool = candidates(args.pool, seen) if args.pool else None
    root.mkdir(parents=True)
    rng = secrets.SystemRandom()
    if pool:
        for entries in pool.values():
            rng.shuffle(entries)
    draw = draw_order(args.pairs, rng)
    cases = []
    for index, (family, first) in enumerate(draw):
        name = f"{index+1:02}"
        dest = root / "specs" / name
        if pool:
            require(pool[family], f"Insufficient unused {family} cases. Nothing launched.")
            shutil.copytree(pool[family].pop(), dest)
            seed = secrets.randbits(63)
            while seed in used:
                seed = secrets.randbits(63)
            used.add(seed)
        else:
            seed = sample(args.xtask, dest, family, seen, used)
        cases.append(dict(id=name, seed=seed, family=family, order=ARMS[::-1] if first else ARMS))
    plan = dict(xtask=str(args.xtask.resolve()), falcon=str(args.falcon.resolve()), cases=cases,
                model=MODEL, isolation="macOS sandbox, MCP tools only", usd_per_job=6, timeout_seconds=1800, excluded_records=records,
                excluded_sealed=reserved)
    if pool:
        plan["pool_sha256"] = tree(args.pool)
        plan["remaining"] = {family: len(entries) for family, entries in pool.items()}
    if args.reference:
        plan["reference"] = str(args.reference.resolve())
        add_reference(cases, rng)
    plan["pins"] = pins(plan, root)
    dry = preflight(plan, root)
    plan.update(dry)
    write(root / "plan.lock.json", plan)
    print(f"{len(cases)} pairs, {sum(map(len, dry.values()))} dry launches. Excluded {records} records and {reserved} sealed cases. Approval SHA256", digest(root / "plan.lock.json"))


def result(root, case, arm, *, reference=False):
    destination = root / "reference" if reference else root
    folder = destination / "runs" / (case["id"] + "-" + arm)
    name = f"{case['family']}-sealed-{case['seed']}"
    record = folder / "results" / arm / name / "run.json"
    if not record.is_file():
        return None
    r = read(record)
    require((folder / "private" / arm / name / "transcript.jsonl").stat().st_size, "Transcript missing")
    require(r["family"] == case["family"] and r["seed"] == case["seed"] and r["variant"] == "sealed",
            "Unexpected result identity")
    require(r["arm"] == arm and r["model"] == MODEL and r["model_requested"] == MODEL, "Unexpected model or arm")
    if "paired.sb" in read(root / "plan.lock.json")["pins"]["runner"]:
        expected = {"trial", "falcon"} if arm == "falcon" else {"trial"}
        require(r["tools_offered"] == (9 if arm == "falcon" else 5) and
                {s["name"] for s in r["mcp_servers"] if s["status"] == "connected"} == expected,
                "Unexpected worker tools or disconnected server. Do not compare.")
    stop = "timeout" if str(r["exit"]).startswith("stopped at the time limit") else r["stop"]
    require(r.get("grade") and r["turns_usage"] and stop in ("success", "error_max_budget_usd", "timeout"),
            f"Check {record} before continuing. Missing grade, usage or normal stop.")
    grade = r["grade"]
    return dict(passed=grade["pass"], stop=stop, responses=len(r["turns_usage"]),
                guide_calls=r["tool_calls"]["by_tool"].get("mcp__trial__Skill", r["tool_calls"]["by_tool"].get("Skill", 0)), measures=grade["measures"],
                rejected=[v["name"] for v in grade["structure"] if not v["ok"]],
                drc_warnings=grade["drc"]["warnings"], erc_warnings=grade["erc"]["warnings"],
                new_library_warnings=grade["hygiene"]["lib_warnings"], tool_errors=r["errors"],
                calls=r["tool_calls"]["total"], tokens=r["tokens"]["total"], cost=r["cost_usd"],
                estimated=r["cost_estimated"], seconds=r["wall_s"])


def report(plan, root):
    totals = {arm: [] for arm in ARMS}
    wins = {"falcon": 0, "kicad-skill": 0, "both": 0, "neither": 0}
    for case in plan["cases"]:
        pair = {arm: result(root, case, arm) for arm in ARMS}
        print(case["id"], case["family"], json.dumps(pair))
        if all(pair.values()):
            for arm in ARMS:
                totals[arm].append(pair[arm])
            passed = [arm for arm in ARMS if pair[arm]["passed"]]
            wins[passed[0] if len(passed) == 1 else "both" if passed else "neither"] += 1
    if sum(wins.values()) != len(plan["cases"]):
        print("Incomplete pilot. No aggregate comparison.")
        return
    print("Paired outcomes", wins)
    for arm, rows in totals.items():
        stats = {k: round(sum(r[k] for r in rows), 4) for k in rows[0] if k not in ("stop", "measures", "rejected")}
        stats["usd_per_pass"] = round(stats["cost"] / stats["passed"], 4) if stats["passed"] else None
        print(arm, stats)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    prep = commands.add_parser("prepare")
    prep.add_argument("--pairs", type=int, choices=[4, 8, 16, 28], default=8,
                      help="Four distinct families, one or two eight-pair mixes, or four pairs per family.")
    prep.add_argument("--reference", type=Path, help="Also run an earlier Falcon on two random cases per family.")
    prep.add_argument("--pool", type=Path, help="Independently written sealed cases, grouped by family.")
    for flag in ("xtask", "falcon", "exclude"):
        prep.add_argument("--" + flag, type=Path, required=True)
    commands.add_parser("report")
    commands.add_parser("verify")
    commands.add_parser("run").add_argument("--approve-paid", required=True)
    args = parser.parse_args()
    root = args.root.resolve()
    if args.command == "prepare":
        return prepare(root, args)
    lock = root / "plan.lock.json"
    plan = read(lock)
    if args.command == "report":
        return report(plan, root)
    if args.command == "run":
        require(sys.platform == "darwin" and Path(paired_client.SANDBOX).is_file(),
                "Paid runs require macOS worker isolation. No model launched.")
        require(args.approve_paid == digest(lock), "Approval does not match this plan.")
        require(not (root / "runs").exists(), "Already started. Use report.")
    require(pins(plan, root) == plan["pins"], "Changed executable, runner or task.")
    dry = preflight(plan, root)
    require(all(plan.get(key) == hashes for key, hashes in dry.items()), "Changed guide or prompt.")
    if args.command == "verify":
        print(f"All {sum(map(len, dry.values()))} dry launches match the frozen plan.")
        return
    auth = subprocess.run([os.environ["BENCH_AX_CLAUDE"], "auth", "status", "--json"], capture_output=True, timeout=30)
    require(auth.returncode == 0 and json.loads(auth.stdout).get("loggedIn"), "Sign in before starting.")
    runs = root / "runs"
    runs.mkdir()
    if "reference" in plan:
        (root / "reference" / "runs").mkdir(parents=True)
    for case, arm, reference in schedule(plan):
        label = case["id"] + "-" + arm
        destination = root / "reference" if reference else root
        key = "reference_checks" if reference else "checks"
        print("Starting", "reference" if reference else "pair", label, flush=True)
        require(digest(lock) == args.approve_paid and pins(plan, root) == plan["pins"], "Inputs changed.")
        scratch = Path(tempfile.mkdtemp(prefix="paired-"))
        try:
            actual = trial(build_for(plan, reference), root, case, arm, scratch, False)
        finally:
            shutil.move(scratch, destination / "runs" / label)
        require(actual == plan[key][label], "Runtime inputs changed. Stopping.")
        receipt = result(root, case, arm, reference=reference)
        require(receipt is not None, "Missing receipt. Stopping.")
        print(label, receipt, flush=True)
    report(plan, root)


if __name__ == "__main__":
    main()
