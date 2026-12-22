import glob
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

if os.name == "nt":
    import ctypes

    ctypes.windll.kernel32.SetErrorMode(0x8003)

HERE = os.path.dirname(os.path.abspath(__file__))
PACKAGE_PATH = os.path.normpath(os.path.join(HERE, "..", "..", "..", "crates", "api", "python"))
CALLS = os.path.join(HERE, "calls.py")
if len(sys.argv) > 2 and sys.argv[1] == "--calls":
    CALLS = os.path.join(HERE, sys.argv[2])
    del sys.argv[1:3]
MISSING_ERRORS = ("AttributeError", "NotImplementedError")
STEP_BOX_EXACT = 1e-6
STEP_BOX_PER_SIDE = 0.2
STEP_BOX_PREFIX = "step.box."
RUN_LIMIT = int(os.environ.get("FALCON_PCBNEW_LIMIT", "1500"))
SCRIPT_BYTES = open(CALLS, "rb").read()
if os.path.basename(CALLS) in ("calls.py", "extra_only.py"):
    for lane_calls in sorted(glob.glob(os.path.join(HERE, "pyapi*_calls.py"))):
        SCRIPT_BYTES += open(lane_calls, "rb").read()
if os.path.basename(CALLS).endswith("_only.py") and os.path.basename(CALLS) != "extra_only.py":
    SCRIPT_BYTES += open(os.path.join(HERE, os.path.basename(CALLS).replace("_only.py", "_calls.py")), "rb").read()
if os.path.basename(CALLS) == "pyapi2_only.py":
    for extra_calls in ("pyapi2_pad_calls.py", "pyapi2_barcode_calls.py"):
        SCRIPT_BYTES += open(os.path.join(HERE, extra_calls), "rb").read()
SCRIPT_NAME = os.path.splitext(os.path.basename(CALLS))[0]


def cache_key(board, oracle):
    digest = hashlib.sha256(SCRIPT_BYTES)
    digest.update(open(board, "rb").read())
    status = os.stat(oracle)
    digest.update(f"{oracle}|{status.st_size}|{status.st_mtime_ns}".encode("utf-8"))
    return digest.hexdigest()[:20]


def copy_project(board, destination):
    os.makedirs(destination, exist_ok=True)
    folder, name = os.path.split(board)
    stem = os.path.splitext(name)[0]
    sources = [os.path.join(folder, f"{stem}.{extension}") for extension in ("kicad_pcb", "kicad_pro", "kicad_dru", "kicad_prl")]
    sources += [os.path.join(folder, entry) for entry in sorted(os.listdir(folder)) if entry.endswith(".kicad_sch")]
    for source in sources:
        if os.path.isfile(source):
            target = os.path.join(destination, os.path.basename(source))
            shutil.copyfile(source, target)
            os.chmod(target, 0o666)
    return os.path.join(destination, name)


def stop_tree(process):
    if os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(process.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    else:
        process.kill()


def run_calls(command, environment, log_path):
    with open(log_path, "w", encoding="utf-8") as log:
        process = subprocess.Popen(command, env=environment, stdout=subprocess.PIPE, stderr=log, text=True, encoding="utf-8")
        try:
            output, _ = process.communicate(timeout=RUN_LIMIT)
            return {"output": output, "code": process.returncode, "problem": None}
        except subprocess.TimeoutExpired:
            stop_tree(process)
            output, _ = process.communicate()
            return {"output": output or "", "code": None, "problem": f"timeout after {RUN_LIMIT} s"}


def parse(output):
    calls = {}
    order = []
    last_begin = None
    done = None
    for line in output.splitlines():
        if line.startswith("DONE "):
            done = int(line.split()[1])
            continue
        if not line.startswith("{"):
            starts = [index for index in (line.find('{"call"'), line.find('{"begin"')) if index >= 0]
            if not starts:
                continue
            line = line[min(starts):]
        record = json.loads(line)
        if "begin" in record:
            last_begin = record["begin"]
            continue
        calls[record["call"]] = record
        order.append(record["call"])
    return {"calls": calls, "order": order, "done": done, "last_begin": last_begin}


def side_problem(side, parsed, run):
    if run["problem"]:
        return f"{side} did not finish: {run['problem']}; the last call that started: {parsed['last_begin']}"
    if run["code"] != 0:
        return f"{side} exited with code {run['code']} after {len(parsed['order'])} calls; the last call that started: {parsed['last_begin']}"
    if parsed["done"] is None:
        return f"{side} printed no DONE line after {len(parsed['order'])} calls"
    if parsed["done"] != len(parsed["order"]):
        return f"{side} printed DONE {parsed['done']} but {len(parsed['order'])} calls"
    return None


def decode(value):
    if isinstance(value, list) and value and value[0] == "f":
        return float(value[1])
    if isinstance(value, list) and value and value[0] in ("S", "T"):
        return [decode(item) for item in value[1:]]
    if isinstance(value, list) and value and value[0] == "D":
        return {key: decode(item) for key, item in value[1]}
    return value


def decode_step_calls(parsed):
    for name, record in parsed["calls"].items():
        if name.startswith(STEP_BOX_PREFIX) and record["ok"]:
            record["value"] = decode(record["value"])


def step_reference(oracle_calls, name, value):
    model = name[len(STEP_BOX_PREFIX):].split(".")[0]
    untouched = oracle_calls.get(f"{STEP_BOX_PREFIX}{model}.none")
    if untouched is None or not untouched["ok"]:
        return None
    low, high = untouched["value"]["box"][:3], untouched["value"]["box"][3:]
    scale, offset = value["scale"], value["offset"]
    first = [scale * low[axis] + offset[axis] for axis in range(3)]
    second = [scale * high[axis] + offset[axis] for axis in range(3)]
    return [min(first[axis], second[axis]) for axis in range(3)] + [max(first[axis], second[axis]) for axis in range(3)]


def step_equal(oracle_value, falcon_value, reference):
    if set(oracle_value) != set(falcon_value):
        return False
    if any(oracle_value[key] != falcon_value[key] for key in oracle_value if key != "box"):
        return False
    if reference is None or falcon_value["box"] is None or oracle_value["box"] is None:
        return oracle_value["box"] == falcon_value["box"]
    side = max(reference[axis + 3] - reference[axis] for axis in range(3))
    falcon_box = falcon_value["box"]
    slack = STEP_BOX_EXACT * max(1.0, abs(falcon_value["scale"]))
    return all(-slack <= falcon_box[axis] - reference[axis] <= STEP_BOX_PER_SIDE * side and -slack <= reference[axis + 3] - falcon_box[axis + 3] <= STEP_BOX_PER_SIDE * side for axis in range(3))


def classify(oracle, falcon, reference=None):
    if falcon is None:
        return "missing", "the call did not run"
    if oracle["ok"] and falcon["ok"]:
        if isinstance(oracle["value"], dict) and "scale" in oracle["value"] and "box" in oracle["value"]:
            if step_equal(oracle["value"], falcon["value"], reference):
                return "equal", ""
            return "different", f"oracle {json.dumps(oracle['value'])[:300]} | reference {reference} | falcon {json.dumps(falcon['value'])[:300]}"
        if oracle["value"] == falcon["value"]:
            return "equal", ""
        return "different", f"oracle {json.dumps(oracle['value'])[:300]} | falcon {json.dumps(falcon['value'])[:300]}"
    if oracle["ok"] and not falcon["ok"]:
        if falcon["error"] in MISSING_ERRORS:
            return "missing", falcon["error"]
        return "different", f"oracle {json.dumps(oracle['value'])[:300]} | falcon raised {falcon['error']} {falcon.get('message', '')[:300]!r}"
    if not oracle["ok"] and not falcon["ok"]:
        if oracle["error"] == falcon["error"] and oracle.get("message") == falcon.get("message"):
            return "equal", ""
        return "different", f"oracle raised {oracle['error']} {oracle.get('message', '')[:200]!r} | falcon raised {falcon['error']} {falcon.get('message', '')[:200]!r}"
    return "different", f"oracle raised {oracle['error']} {oracle.get('message', '')[:300]!r} | falcon {json.dumps(falcon['value'])[:300]}"


def analyse(stem, oracle_run, falcon_run):
    oracle, falcon = parse(oracle_run["output"]), parse(falcon_run["output"])
    decode_step_calls(oracle)
    decode_step_calls(falcon)
    totals = {"calls": 0, "equal": 0, "different": 0, "missing": 0}
    lines = []
    for side, parsed, run in (("oracle", oracle, oracle_run), ("falcon", falcon, falcon_run)):
        problem = side_problem(side, parsed, run)
        if problem:
            lines.append(f"different: {stem}: {problem}")
            totals["calls"] += 1
            totals["different"] += 1
    if oracle["done"] is not None and falcon["done"] is not None and oracle["done"] != falcon["done"]:
        lines.append(f"different: {stem}: the DONE counts differ: oracle {oracle['done']}, falcon {falcon['done']}")
        totals["calls"] += 1
        totals["different"] += 1
    growth = []
    for name in oracle["order"]:
        reference = None
        value = oracle["calls"][name].get("value")
        if name.startswith(STEP_BOX_PREFIX) and isinstance(value, dict) and "scale" in value and value["box"] is not None:
            reference = step_reference(oracle["calls"], name, value)
            if reference is not None and ".saved" not in name:
                growth.append(max(abs(a - b) for a, b in zip(reference, value["box"])))
        state, detail = classify(oracle["calls"][name], falcon["calls"].get(name), reference)
        totals["calls"] += 1
        totals[state] += 1
        if state != "equal":
            lines.append(f"{state}: {stem}: {name}: {detail}")
    if growth:
        beyond = [size for size in growth if size > STEP_BOX_EXACT]
        lines.append(f"info: {stem}: the box of KiCad differs from its untouched box moved exactly in {len(beyond)} of {len(growth)} STEP model calls, largest {max(growth):.4f} mm")
    for name in falcon["order"]:
        if name not in oracle["calls"]:
            totals["calls"] += 1
            totals["different"] += 1
            lines.append(f"different: {stem}: {name}: only falcon")
    return totals, lines


def fake_run(calls, done, code=0):
    output = "".join(json.dumps({"call": name, "ok": True, "value": value}) + "\n" for name, value in calls)
    if done is not None:
        output += f"DONE {done}\n"
    return {"output": output, "code": code, "problem": None}


def self_check():
    box = [0.0, 0.0, 0.0, 10.0, 10.0, 10.0]
    oracle = {"box": box, "saved": True, "scale": 1.0}
    assert step_equal(oracle, dict(oracle, box=[0.0, 0.0, 0.0, 9.0, 10.0, 10.0]), box)
    assert not step_equal(oracle, dict(oracle, box=[0.0, 0.0, 0.0, 7.0, 10.0, 10.0]), box)
    assert not step_equal(oracle, dict(oracle, box=[0.0, 0.0, 0.0, 10.001, 10.0, 10.0]), box)
    assert not step_equal(oracle, dict(oracle, box=[-0.001, 0.0, 0.0, 10.0, 10.0, 10.0]), box)
    assert step_equal(oracle, dict(oracle, box=[-1e-7, 0.0, 0.0, 10.0000001, 10.0, 10.0]), box)
    assert not step_equal(oracle, dict(oracle, saved=False), box)
    both = [("a", 1), ("b", 2)]
    totals, _ = analyse("check", fake_run(both, 2), fake_run(both, 2))
    assert totals == {"calls": 2, "equal": 2, "different": 0, "missing": 0}, totals
    totals, lines = analyse("check", fake_run(both, 2, code=1), fake_run(both, 2))
    assert totals["different"] == 1 and "exited with code 1" in lines[0], (totals, lines)
    totals, lines = analyse("check", fake_run(both, None), fake_run(both, 2))
    assert totals["different"] == 1 and "no DONE line" in lines[0], (totals, lines)
    totals, lines = analyse("check", fake_run(both, 2), fake_run(both + [("c", 3)], 3))
    assert totals["different"] == 2, (totals, lines)
    assert any("only falcon" in line for line in lines) and any("DONE counts differ" in line for line in lines), lines


def main():
    self_check()
    if len(sys.argv) == 2 and sys.argv[1] == "--self-check":
        print("pcbnew-compare self-check: ok")
        return 0
    if len(sys.argv) < 4:
        print("usage: compare.py <falcon program> <KiCad python wrapper> <board.kicad_pcb>...")
        return 2
    falcon, wrapper, boards = sys.argv[1], sys.argv[2], sys.argv[3:]
    work = tempfile.mkdtemp(prefix="pcbnew-compare-", dir=os.environ.get("TMP"))
    totals = {"calls": 0, "equal": 0, "different": 0, "missing": 0}
    counts = {"zero": 0, "other": 0, "limit": 0, "cached": 0}

    def count_run(run):
        if run["problem"]:
            counts["limit"] += 1
        elif run["code"] == 0:
            counts["zero"] += 1
        else:
            counts["other"] += 1

    for board in boards:
        stem = os.path.splitext(os.path.basename(board))[0]
        oracle_board = copy_project(board, os.path.join(work, "oracle", stem))
        falcon_board = copy_project(board, os.path.join(work, "falcon", stem))
        oracle_cache = os.environ.get("FALCON_PCBNEW_ORACLE_CACHE")
        cache_file = os.path.join(oracle_cache, f"{stem}-{SCRIPT_NAME}-{cache_key(board, wrapper)}.jsonl") if oracle_cache else None
        if cache_file and os.path.isfile(cache_file):
            oracle_run = {"output": open(cache_file, encoding="utf-8").read(), "code": 0, "problem": None}
            counts["cached"] += 1
        else:
            oracle_run = run_calls([wrapper, "-I", CALLS, oracle_board], dict(os.environ), os.path.join(work, f"{stem}-oracle.log"))
            count_run(oracle_run)
            if cache_file and oracle_run["code"] == 0 and parse(oracle_run["output"])["done"] is not None:
                os.makedirs(oracle_cache, exist_ok=True)
                open(cache_file, "w", encoding="utf-8").write(oracle_run["output"])
        environment = dict(os.environ, FALCON_BINARY=falcon, FALCON_PCBNEW_PATH=PACKAGE_PATH)
        falcon_run = run_calls([sys.executable, "-I", CALLS, falcon_board], environment, os.path.join(work, f"{stem}-falcon.log"))
        count_run(falcon_run)
        board_totals, lines = analyse(stem, oracle_run, falcon_run)
        for line in lines:
            print(line)
        for key in totals:
            totals[key] += board_totals[key]
    print(f"pcbnew-compare: {totals['calls']} calls, {totals['equal']} equal, {totals['different']} different, {totals['missing']} missing")
    print(f"child processes: {counts['zero']} ended with exit code 0, {counts['other']} with another exit code, {counts['limit']} stopped at the time limit; oracle runs read from the cache: {counts['cached']} of {len(boards)}")
    shutil.rmtree(work, ignore_errors=True)
    return 0 if totals["different"] == 0 and totals["missing"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
