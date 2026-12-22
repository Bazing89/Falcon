import ast
import importlib.abc
import importlib.machinery
import inspect
import pathlib
import sys
import types

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "crates" / "api" / "python"
INDEX = ROOT / "crates" / "ax" / "src" / "ax" / "ipc_docs" / "pcbnew_index.tsv"
FILE_CALLS = {f"_files.{name}" for name in ("write", "copy", "move", "remove", "remove_folder", "make_folder", "tracking")} | {"os.makedirs", "self._plotter._run"}
FALCON_CALLS = {"_host.run", "Session.serve", "subprocess.Popen", "self._plotter._run"}
BOARD_CALLS = {"_touch", "_mark_changed", "_title_block_changed", "update_items", "create_items", "delete_items", "set_title_block", "set_item_settings",
               "move_items", "rotate_items", "flip_items", "refill_zones", "fill_zones", "import_specctra_session"}
# A read reaches these to refresh a cache or to answer a query, so the effect named here does not pass to the caller.
CACHE_ONLY = {"_flush": {"files", "falcon", "board"}, "_sync_outline": {"board"}, "_dim_slots": {"board"}, "GetField": {"board"}, "_query": {"files"}}


class _Stub:
    def __init__(self, *_args, **_kwargs):
        pass

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return _Stub()

    def __call__(self, *_args, **_kwargs):
        return _Stub()

    def __iter__(self):
        return iter(())

    def __int__(self):
        return 0

    __index__ = __int__

    def __or__(self, _other):
        return self


class _StubModule(types.ModuleType):
    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return _Stub()


class _StubImports(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    def find_spec(self, name, path=None, target=None):
        if name.split(".")[0] in ("kipy", "google", "wx"):
            return importlib.machinery.ModuleSpec(name, self, is_package=True)
        return None

    def create_module(self, spec):
        return _StubModule(spec.name)

    def exec_module(self, module):
        pass


def _load():
    sys.meta_path.insert(0, _StubImports())
    sys.path.insert(0, str(PACKAGE))
    sys.dont_write_bytecode = True
    import pcbnew

    return pcbnew


def _ours(value):
    return (getattr(value, "__module__", None) or "").split(".")[0] == "pcbnew"


def _shape_signature(overloads, defaults, result):
    inputs = {
        "i": "int", "u": "uint64", "b": "bool", "f": "float", "n": "None",
        "v": "VECTOR2I", "s": "SEG", "e": "EDA_ANGLE", "c": "SHAPE_LINE_CHAIN",
        "a": "SHAPE_ARC", "p": "SHAPE_POLY_SET",
    }
    outputs = {
        "i": "int", "b": "bool", "f": "float", "n": "None", "s": "str",
        "v": "VECTOR2I", "seg": "SEG", "box": "BOX2I", "angle": "EDA_ANGLE",
        "chain": "SHAPE_LINE_CHAIN", "arc": "SHAPE_ARC", "poly": "SHAPE_POLY_SET",
    }
    signatures = []
    for overload in overloads:
        fields = [
            inputs[code.rstrip("?")] + (f"={defaults[i]!r}" if code.endswith("?") else "")
            for i, code in enumerate(overload)
        ]
        signatures.append("(" + ", ".join(fields) + ")")
    return " | ".join(signatures) + " -> " + outputs[result]


def _signature(value, bound):
    if hasattr(value, "_shape_signature"):
        return _shape_signature(*value._shape_signature)
    parameters = list(inspect.signature(value).parameters.values())
    if bound:
        parameters = parameters[1:]
    shown = []
    keyword_marker = False
    positional_only = False
    for parameter in parameters:
        kind = parameter.kind
        if positional_only and kind != parameter.POSITIONAL_ONLY:
            shown.append("/")
            positional_only = False
        positional_only = positional_only or kind == parameter.POSITIONAL_ONLY
        if kind == parameter.KEYWORD_ONLY and not keyword_marker:
            shown.append("*")
            keyword_marker = True
        keyword_marker = keyword_marker or kind == parameter.VAR_POSITIONAL
        text = {parameter.VAR_POSITIONAL: "*", parameter.VAR_KEYWORD: "**"}.get(kind, "") + parameter.name
        if parameter.default is not parameter.empty:
            text += "=" + _default(parameter.default)
        shown.append(text)
    if positional_only:
        shown.append("/")
    return "(" + ", ".join(shown) + ")"


def _default(value):
    if value is None or isinstance(value, (bool, int, float, str, tuple)):
        return repr(value)
    return "..."


def _origin(function):
    function = inspect.unwrap(function)
    path = pathlib.Path(function.__code__.co_filename)
    return path.name, function.__qualname__


def _doc(value):
    return " ".join((value.__doc__ or "").split()) or "-"


def _dotted(node):
    if isinstance(node, ast.Attribute):
        return f"{_dotted(node.value)}.{node.attr}"
    return node.id if isinstance(node, ast.Name) else ""


def _always_raises(node):
    body = node.body[1:] if ast.get_docstring(node) is not None else node.body
    inner = list(ast.walk(node))
    return bool(body) and isinstance(body[-1], ast.Raise) and not any(isinstance(held, (ast.Return, ast.Yield, ast.YieldFrom)) for held in inner)


def _effects():
    nodes, lines, functions, methods = [], {}, {}, {}

    def visit(path, parent, in_class):
        for node in ast.iter_child_nodes(parent):
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                nodes.append((path.name, node))
                for line in (node.lineno, *(held.lineno for held in node.decorator_list)):
                    lines[path.name, line] = node
                if in_class or isinstance(parent, ast.Module):
                    (methods if in_class else functions).setdefault(node.name, []).append((path.name, node))
            visit(path, node, isinstance(node, ast.ClassDef) or in_class and not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)))

    for path in sorted((PACKAGE / "pcbnew").glob("*.py")):
        visit(path, ast.parse(path.read_text(encoding="utf-8")), False)
    found, edges = {}, {}
    for module, node in nodes:
        effects, targets = set(), []
        for call in (held for held in ast.walk(node) if isinstance(held, ast.Call)):
            dotted = _dotted(call.func)
            head, _, name = dotted.rpartition(".")
            name = name or getattr(call.func, "attr", "")
            if dotted in FILE_CALLS:
                effects.add("files")
            if dotted in FALCON_CALLS:
                effects.add("falcon")
            if name == "query" and any(keyword.arg == "output" for keyword in call.keywords):
                effects.add("files")
            edited = name in BOARD_CALLS and not (name == "_touch" and module == "_netclass.py")
            if edited or dotted.endswith(("_added.append", "_removed.append", "session.command")):
                effects.add("board")
            if isinstance(call.func, ast.Name):
                held = functions.get(name, [])
                targets += [one for one in held if one[0] == module] or (held if len(held) == 1 else [])
            elif f"{head}.py" in {held[0] for held in functions.get(name, [])}:
                targets += [one for one in functions[name] if one[0] == f"{head}.py"]
            elif name.startswith("_") or name[:1].isupper():
                held = methods.get(name, [])
                targets += [one for one in held if one[0] == module and head == "self"] or (held if len(held) == 1 else [])
        if len(node.body) == 1 and _dotted(getattr(getattr(node.body[0], "value", None), "func", None)) == "self._flush":
            effects.add("board")
        if module == "_session.py":
            effects |= {"files"} if node.name in ("save", "save_as") else set()
            effects |= {"board"} if node.name in BOARD_CALLS | {"command"} else set()
        found[node], edges[node] = effects, [target for _, target in targets]
    raising = {node for _, node in nodes if _always_raises(node)}
    for node, targets in edges.items():
        only = len(node.body) == 1 and isinstance(node.body[0], (ast.Return, ast.Expr)) and isinstance(node.body[0].value, ast.Call)
        if only and any(target in raising and _dotted(node.body[0].value.func).endswith(target.name) for target in targets):
            raising.add(node)
    changed = True
    while changed:
        changed = False
        for node, targets in edges.items():
            more = set().union(*(found[target] - CACHE_ONLY.get(target.name, set()) for target in targets)) - found[node]
            found[node] |= more
            changed = changed or bool(more)

    def effects_of(function):
        function = inspect.unwrap(function)
        module = pathlib.Path(function.__code__.co_filename).name
        node = lines.get((module, function.__code__.co_firstlineno))
        if node is None:
            return "-"
        if node in raising:
            return "raises"
        held = found[node]
        if "files" in held and module == "_plotter.py":
            held = held - {"files"} | {"plot"}
        return ",".join(sorted(held)) or "-"

    return effects_of


def _member(value):
    if isinstance(value, staticmethod):
        return value.__func__, False, "static"
    if isinstance(value, classmethod):
        return value.__func__, True, "class"
    if isinstance(value, property) and value.fget:
        return value.fget, True, "property"
    if inspect.isfunction(value):
        return value, True, "method"
    return None


def _key(pcbnew, held):
    name = held.__name__
    if vars(pcbnew).get(name) is held:
        return name
    return f"{held.__module__.rsplit('.', 1)[-1]}.{name}"


def rows():
    pcbnew = _load()
    effects = _effects()
    names = sorted(name for name in vars(pcbnew) if not name.startswith("_"))
    classes = {}
    found = []
    for name in names:
        value = getattr(pcbnew, name)
        if inspect.isfunction(value) and _ours(value):
            found.append(("F", name, _signature(value, False), *_origin(value), _doc(value), effects(value)))
        elif inspect.isclass(value) and _ours(value):
            lineage = [held for held in value.__mro__ if _ours(held)]
            found.append(("C", name, ",".join(_key(pcbnew, held) for held in lineage)))
            for held in lineage:
                if classes.setdefault(_key(pcbnew, held), held) is not held:
                    raise SystemExit(f"two pcbnew classes are named {_key(pcbnew, held)}")
    for owner, held in sorted(classes.items()):
        for name, raw in sorted(vars(held).items()):
            member = None if name.startswith("_") else _member(raw)
            if member and _ours(member[0]):
                function, bound, kind = member
                found.append(("M", owner, name, kind, _signature(function, bound), *_origin(function), _doc(function), effects(function)))
    return found


def render():
    lines = ["\t".join(row) for row in rows()]
    return "\n".join(lines) + "\n"


def main():
    text = render()
    if sys.argv[1:] == ["--check"]:
        if INDEX.read_text(encoding="utf-8") != text:
            raise SystemExit(f"{INDEX} is stale: run python tools/ax/pcbnew_index.py")
    else:
        INDEX.write_text(text, encoding="utf-8", newline="\n")
        print(f"{INDEX}: {text.count(chr(10))} rows")


if __name__ == "__main__":
    main()
