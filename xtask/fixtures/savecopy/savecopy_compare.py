import json
import os
import sys


def difference(path, kicad, falcon, found):
    if isinstance(kicad, dict) and isinstance(falcon, dict):
        for key in sorted(set(kicad) | set(falcon)):
            if key not in kicad:
                found.append(f"{path}/{key}: only Falcon has it: {json.dumps(falcon[key])[:120]}")
            elif key not in falcon:
                found.append(f"{path}/{key}: only KiCad has it: {json.dumps(kicad[key])[:120]}")
            else:
                difference(f"{path}/{key}", kicad[key], falcon[key], found)
    elif kicad != falcon or type(kicad) is not type(falcon):
        found.append(f"{path}: KiCad {json.dumps(kicad)[:120]}, Falcon {json.dumps(falcon)[:120]}")


def read(path):
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf8", newline="") as file:
        return file.read()


def compare_file(case, suffix):
    kicad = read(os.path.join(case, "kicad", f"copy.{suffix}"))
    falcon = read(os.path.join(case, "falcon", f"copy.{suffix}"))
    if kicad is None and falcon is None:
        return True, "absent in both"
    if kicad is None or falcon is None:
        return False, "KiCad wrote it" if falcon is None else "only Falcon wrote it"
    if kicad == falcon:
        return True, f"byte-identical ({len(kicad)} bytes)"
    if suffix in ("kicad_pro", "kicad_prl"):
        found = []
        difference("", json.loads(kicad), json.loads(falcon), found)
        return False, f"{len(found)} differences:\n    " + "\n    ".join(found[:40])
    for number, (left, right) in enumerate(zip(kicad.splitlines(), falcon.splitlines()), 1):
        if left != right:
            return False, f"first difference at line {number}:\n    KiCad  {left[:160]}\n    Falcon {right[:160]}"
    return False, f"the files differ in length: KiCad {len(kicad)} bytes, Falcon {len(falcon)} bytes"


def main():
    run = sys.argv[1]
    cases = sorted(name for name in os.listdir(run) if os.path.isdir(os.path.join(run, name, "kicad")))
    failed = 0
    for name in cases:
        print(f"case {name}")
        for suffix in ("kicad_pcb", "kicad_pro", "kicad_prl", "kicad_dru"):
            equal, text = compare_file(os.path.join(run, name), suffix)
            failed += not equal
            print(f"  {suffix}: {'equal' if equal else 'DIFFERENT'}: {text}")
    print(f"RESULT: {len(cases)} cases, {failed} differences")
    sys.exit(1 if failed or not cases else 0)


main()
