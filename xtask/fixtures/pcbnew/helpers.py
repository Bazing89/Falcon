import json
import math
import os
import random
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PACKAGE_PATH = os.path.normpath(os.path.join(HERE, "..", "..", "..", "crates", "api", "python"))
SEED = 20261216
COUNT = 10000
SHOWN = 3
INT_MIN, INT_MAX = -(1 << 31), (1 << 31) - 1

LAYER_PREDICATES = (
    "IsValidLayer", "IsPcbLayer", "IsCopperLayer", "IsNonCopperLayer", "IsExternalCopperLayer", "IsInnerCopperLayer",
    "IsViaPadLayer", "IsHoleLayer", "IsSolderMaskLayer", "IsUserLayer", "IsFrontLayer", "IsBackLayer", "IsNetnameLayer",
    "IsZoneFillLayer", "IsPadCopperLayer", "IsViaCopperLayer", "IsClearanceLayer", "IsPointsLayer", "IsDCodeLayer",
    "CopperLayerToOrdinal", "FlipLayer",
)
TYPE_PREDICATES = (
    "BaseType", "IsNullType", "IsInstantiableType", "IsEeschemaType", "IsPcbnewType", "IsGerbviewType",
    "IsPageLayoutEditorType", "IsMiscType", "IsTypeCorrect",
)
UNITS = ("EDA_UNITS_UM", "EDA_UNITS_MM", "EDA_UNITS_CM", "EDA_UNITS_MILS", "EDA_UNITS_INCH", "EDA_UNITS_DEGREES", "EDA_UNITS_PERCENT", "EDA_UNITS_UNSCALED")
DATA_TYPES = ("EDA_DATA_TYPE_DISTANCE", "EDA_DATA_TYPE_AREA", "EDA_DATA_TYPE_VOLUME", "EDA_DATA_TYPE_UNITLESS")
SCALES = ("pcbIUScale", "schIUScale")
SUFFIXES = ("", "mm", " mm", "mil", " mils", "in", '"', "um", "cm", "th", "oz", "deg", "x")


def constant(name):
    return {"$": name}


def cases():
    source = random.Random(SEED)

    def number():
        kind = source.randrange(4)
        if kind == 0:
            return source.choice((0.0, -0.0, 0.5, -0.5, 1.5, 2.5, -2.5, 1e-7, 0.0000005, 25.4, 2147.483647, -2147.483648, 3000.0, 1e12, -1e12))
        if kind == 1:
            return source.randrange(-100000, 100000) + 0.5
        if kind == 2:
            return round(source.uniform(-3000.0, 3000.0), 6)
        return source.uniform(-3e9, 3e9)

    def internal():
        if source.randrange(4) == 0:
            return source.choice((0, 1, -1, 254, 12700, 25400, -25400, 1000000, INT_MAX, INT_MIN))
        if source.randrange(2):
            return source.randrange(INT_MIN, INT_MAX + 1)
        return source.randrange(-300000000, 300000000)

    def scale():
        return constant(source.choice(SCALES))

    def units():
        return constant(source.choice(UNITS))

    def data_type():
        return constant(source.choice(DATA_TYPES))

    def typed():
        text = repr(round(source.uniform(-2000.0, 2000.0), source.randrange(7)))
        if source.randrange(8) == 0:
            text = text.replace(".", ",")
        return text + source.choice(SUFFIXES)

    def grid():
        return source.choice((0.001, 0.0254, 0.05, 0.1, 0.5, 1.0, 1.27, 2.54))

    generated = {
        "KiROUND": lambda: [number()],
        "FromMM": lambda: [number()],
        "FromMils": lambda: [number()],
        "ToMM": lambda: [internal()],
        "ToMils": lambda: [internal()],
        "Mm2mils": lambda: [number()],
        "Mils2mm": lambda: [number()],
        "Mils2IU": lambda: [constant("pcbIUScale"), source.randrange(-100000, 100000)],
        "PutOnGridMM": lambda: [internal(), grid()],
        "PutOnGridMils": lambda: [internal(), source.choice((1, 5, 10, 25, 50, 100))],
        "StringFromValue": lambda: [scale(), units(), source.choice((internal(), number())), source.random() < 0.5, data_type()],
        "MessageTextFromValue": lambda: [scale(), units(), source.choice((internal(), number())), source.random() < 0.5, data_type()],
        "ValueFromString": lambda: [scale(), units(), typed(), data_type()],
        "DoubleValueFromString": lambda: [scale(), units(), typed(), data_type()],
    }
    for method in ("mmToIU", "IUTomm", "MilsToIU", "IUToMils"):
        argument = number if method == "mmToIU" else internal
        for name in SCALES:
            generated[f"{name}.{method}"] = lambda argument=argument: [argument()]
    found = [[helper, make()] for helper, make in generated.items() for _ in range(COUNT)]
    for helper in LAYER_PREDICATES:
        found.extend([helper, [layer]] for layer in range(0, 128))
    for layer in range(0, 128):
        found.append(["IsCopperLayer", [layer, True]])
        found.extend(["FlipLayer", [layer, count]] for count in range(0, 34, 2))
        found.extend(["IsCopperLayerLowerThan", [layer, other]] for other in range(0, 128))
    for helper in TYPE_PREDICATES:
        found.extend([helper, [type_id]] for type_id in range(-1, 200))
    found.extend(["LayerName", [layer]] for layer in range(0, 128))
    return found


def resolve(module, name):
    value = module
    for part in name.split("."):
        value = getattr(value, part)
    return value


def encode(value):
    if value is None or isinstance(value, str):
        return value
    if isinstance(value, bool):
        return ["b", value]
    if isinstance(value, int):
        return int(value)
    if isinstance(value, float):
        return ["f", "nan" if math.isnan(value) else value.hex()]
    if isinstance(value, (tuple, list)):
        return ["t", [encode(item) for item in value]]
    if hasattr(value, "x") and hasattr(value, "y"):
        return ["v", encode(value.x), encode(value.y)]
    return ["type", type(value).__name__]


def outcome(module, helper, arguments):
    try:
        function = resolve(module, helper)
        values = [resolve(module, item["$"]) if isinstance(item, dict) else item for item in arguments]
    except AttributeError as error:
        return ["absent", str(error)]
    try:
        return ["ok", encode(function(*values))]
    except Exception as error:
        return ["raise", type(error).__name__]


def evaluate(module, found, stream):
    previous = None
    for helper, arguments in found:
        if helper != previous:
            stream.flush()
            previous = helper
        stream.write(json.dumps(outcome(module, helper, arguments)) + "\n")


def compare(found, oracle, falcon):
    totals = {}
    lines = []
    for index, (helper, arguments) in enumerate(found):
        total = totals.setdefault(helper, [0, 0])
        total[0] += 1
        expected = oracle[index] if index < len(oracle) else None
        got = falcon[index] if index < len(falcon) else None
        if expected is None or got is None or expected != got or '"absent"' in expected:
            total[1] += 1
            if total[1] <= SHOWN:
                lines.append(f"different: {helper}{json.dumps(arguments)}: KiCad {expected} | Falcon {got}")
    return totals, lines


def side(interpreter, package, cases_path, output_path):
    command = [interpreter, "-I", os.path.abspath(__file__), "--evaluate", cases_path, output_path]
    if package:
        command.append(package)
    code = subprocess.run(command, check=False, timeout=120).returncode
    if not os.path.isfile(output_path):
        return code, []
    with open(output_path, encoding="utf-8") as stream:
        return code, [line.rstrip("\n") for line in stream if line.endswith("\n")]


def main():
    if len(sys.argv) in (4, 5) and sys.argv[1] == "--evaluate":
        if len(sys.argv) == 5:
            sys.path.insert(0, sys.argv[4])
        import pcbnew
        if len(sys.argv) == 4:
            import wx

            wx.DisableAsserts()

        with open(sys.argv[2], encoding="utf-8") as source, open(sys.argv[3], "w", encoding="utf-8") as stream:
            evaluate(pcbnew, json.load(source), stream)
        return 0
    if len(sys.argv) != 2:
        print("usage: helpers.py <KiCad python>")
        return 2
    found = cases()
    with tempfile.TemporaryDirectory(prefix="pcbnew-helpers-", dir=os.environ.get("TMP")) as work:
        cases_path = os.path.join(work, "cases.json")
        with open(cases_path, "w", encoding="utf-8") as stream:
            json.dump(found, stream)
        oracle_code, oracle = side(sys.argv[1], None, cases_path, os.path.join(work, "oracle.jsonl"))
        falcon_code, falcon = side(sys.executable, PACKAGE_PATH, cases_path, os.path.join(work, "falcon.jsonl"))
    totals, lines = compare(found, oracle, falcon)
    for line in lines:
        print(line)
    for helper, (count, different) in totals.items():
        if different:
            print(f"{helper}: {different} of {count} different")
    for name, code, answered in (("KiCad", oracle_code, oracle), ("Falcon", falcon_code, falcon)):
        if code != 0 or len(answered) != len(found):
            last = found[min(len(answered), len(found) - 1)]
            print(f"{name} side ended with code {code} after {len(answered)} of {len(found)} cases, at {last[0]}{json.dumps(last[1])}")
    different = sum(total[1] for total in totals.values())
    print(f"pcbnew-helpers: {len(totals)} helpers, {len(found)} cases, {different} different")
    return 0 if different == 0 and oracle_code == 0 and falcon_code == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
