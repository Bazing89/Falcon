import os
import shutil
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path.cwd() / "crates/api/python"))
import pcbnew
from kipy.errors import ApiError
from pcbnew import _files


@contextmanager
def loaded():
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(os.environ["KELVIN_REF"]) / "kicad/demos/pic_programmer"
        directory = shutil.copytree(src, Path(tmp) / src.name, ignore=shutil.ignore_patterns("*-backups", "*.kicad_prl", "fp-info-cache"))
        path = directory / "pic_programmer.kicad_pcb"
        board = pcbnew.LoadBoard(str(path))
        try:
            yield board, path
        finally:
            board._session.close()


def snapshot(path):
    return {p.name: p.read_bytes() for p in path.parent.glob("*.kicad_*")}


def refused(board, path, expected, **kwargs):
    before = snapshot(path)
    try:
        pcbnew.FalconCheckedSave(board, **kwargs)
    except ApiError as error:
        assert snapshot(path) == before, "a refused save changed a design file"
        assert expected in str(error), str(error)[:500]
        print("held", expected, "with original files intact")
        return getattr(error, "gate", {})
    raise AssertionError(f"unexpected save, expected {expected}")


def main():
    with loaded() as (board, path):
        before = snapshot(path)
        board.GetTitleBlock().SetRevision("PROOF17")
        for wrong, exc in [({"expected_rules": "rules"}, ValueError), ({"expected_rules": []}, ValueError), ({"refill": "false"}, TypeError)]:
            try:
                pcbnew.FalconCheckedSave(board, **wrong)
            except exc:
                assert snapshot(path) == before
            else:
                raise AssertionError("wildcard or empty approval was accepted")
        os.environ["FALCON_PREVIEW"] = str(path.parent / "preview")
        try:
            pcbnew.FalconCheckedSave(board)
        except PermissionError:
            assert snapshot(path) == before
        else:
            raise AssertionError("preview wrote to the open design")
        finally:
            del os.environ["FALCON_PREVIEW"]
        board.SetFileName(str(path.with_name("other.kicad_pcb")))
        try:
            pcbnew.FalconCheckedSave(board)
        except ValueError:
            assert snapshot(path) == before
        else:
            raise AssertionError("saved a renamed board")
        board.SetFileName(str(path))
        board._flush()
        with board._session.commit():
            refused(board, path, "EndCommit")
        assert pcbnew.FalconCheckedSave(board)
        assert "PROOF17" in path.read_text(encoding="utf-8")
        assert str(path) in _files.report()["files_written"]
        print("title saved after EndCommit and reported")

    with loaded() as (board, path):
        track = pcbnew.PCB_TRACK(board)
        track.SetStart(pcbnew.VECTOR2I(87_630_000, 118_110_000))
        track.SetEnd(pcbnew.VECTOR2I(97_790_000, 118_110_000))
        track.SetWidth(250_000)
        track.SetLayer(pcbnew.F_Cu)
        board.Add(track)
        gate = refused(board, path, "shorting_items")
        assert any(item["no"] == "new_error" for item in gate["blocks"])
        assert "render {" not in str(gate)
        assert str(path) not in _files.report()["files_written"]

    with loaded() as (board, path):
        project = path.with_suffix(".kicad_pro")
        before = snapshot(path)
        board._session.command("text_variables.set", variables={"RUN": "PROOF17"})
        board._session.command("constraints.set", min_track_mm=0.075)
        assert before == snapshot(path)
        gate = refused(board, path, "rules_changed")
        changes = gate["rule_diff"]
        assert changes and all(set(row) == {"path", "before", "after"} for row in changes)
        stale = [dict(changes[0], after="wrong"), *changes[1:]]
        refused(board, path, "rule_mismatch", expected_rules=stale)
        gate = refused(board, path, "may_be_stale", expected_rules=changes)
        assert gate["verify"]["drc"]["coverage"]["zones"] == "may_be_stale"
        assert pcbnew.FalconCheckedSave(board, expected_rules=changes, refill=True)
        assert "PROOF17" in project.read_text(encoding="utf-8")
        print("exact rule approval saved staged variables")
        refused(board, path, "rule_mismatch", expected_rules=changes)


if __name__ == "__main__":
    main()
