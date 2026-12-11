"""Compare original and ported Python styling inside the x64 Windows editor."""

import argparse
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from native_app_smoke import (
    CLONE_TO_OTHER_VIEW,
    NPPM_GETBUFFERLANGTYPE,
    NPPM_GETCURRENTBUFFERID,
    SCI_COLOURISE,
    SCI_GETDOCPOINTER,
    SCI_GETSTYLEAT,
    SCI_SETSEL,
    SCI_UNDO,
    WM_CHAR,
    WM_CLOSE,
    WM_COMMAND,
    editor_bytes,
    post,
    send,
    wait_for,
    windows,
)


SOURCE = """@some.decorator
class Foo:
	def render(self, name):
		message = f'''first {name!r}
second {(
    name.upper()
)}'''
		present = rf'{{{name}}}'
		template = t'{name!s}'
		return message, present, template

한글 = Foo()
match response:
    case 1:
        result = .3e+5
"""
SCI_GETFOLDLEVEL = 2223
SCI_GETLINECOUNT = 2154
SCI_CLEAR = 2180
SCI_CANUNDO = 2174
L_PYTHON = 22
SC_FOLDLEVELHEADERFLAG = 0x2000


def snapshot(editor, content):
    assert editor_bytes(editor) == content, "Unexpected Python document contents"
    return (
        tuple(send(editor, SCI_GETSTYLEAT, offset) for offset in range(len(content))),
        tuple(send(editor, SCI_GETFOLDLEVEL, line)
              for line in range(send(editor, SCI_GETLINECOUNT))),
    )


def capture(executable, root):
    root.mkdir()
    binary = root / "NoteX.exe"
    path = root / "test-python.py"
    original = SOURCE.encode("utf-8")
    path.write_bytes(original)
    if executable.suffix.lower() == ".zip":
        with ZipFile(executable) as archive:
            # Archives from before the NoteX spelling name the member notex.exe.
            member = next(name for name in archive.namelist() if name.lower() == "notex.exe")
            binary.write_bytes(archive.read(member))
    else:
        shutil.copy2(executable, binary)
    process = subprocess.Popen(
        [str(binary), "--multi-instance", "--profile", str(root / "profile"), str(path)],
        cwd=root,
    )
    try:
        main = wait_for(process, "editor main window", lambda: windows(process, class_name="notex"))[0]
        editor = wait_for(process, "Scintilla window", lambda: windows(
            process, parent=main, class_name="Scintilla"))[0]
        wait_for(process, "opening Python", lambda: editor_bytes(editor) == original)
        buffer_id = send(main, NPPM_GETCURRENTBUFFERID)
        assert buffer_id != 0 and send(main, NPPM_GETBUFFERLANGTYPE, buffer_id) == L_PYTHON
        send(editor, SCI_COLOURISE, 0, -1)
        before = snapshot(editor, original)
        assert before[0][original.index(b"class")] == 5
        assert before[0][original.index(b"Foo")] == 8
        assert before[0][original.index(b"f'''first")] == 18
        assert before[0][original.index(b"t'{name")] == 17
        assert any(level & SC_FOLDLEVELHEADERFLAG for level in before[1])

        send(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
        views = wait_for(process, "shared document windows", lambda: found
                         if len(found := windows(process, parent=main, class_name="Scintilla")) == 2
                         else None)
        assert send(views[0], SCI_GETDOCPOINTER) == send(views[1], SCI_GETDOCPOINTER)
        assert snapshot(views[0], original) == snapshot(views[1], original) == before

        split = original.index(b"name.upper()")
        send(views[1], SCI_SETSEL, split, split + len(b"name.upper()"))
        send(views[1], SCI_CLEAR)
        replacement = b"other"  # Send bytes as ordinary keyboard messages across processes.
        send(views[1], SCI_SETSEL, split, split)
        for byte in replacement:
            send(views[1], WM_CHAR, byte)
        edited = original[:split] + replacement + original[split + len(b"name.upper()"):]
        send(views[1], SCI_COLOURISE, split, -1)
        after = snapshot(views[1], edited)
        assert snapshot(views[0], edited) == after

        while send(views[1], SCI_CANUNDO) and editor_bytes(views[1]) != original:
            send(views[1], SCI_UNDO)
        send(views[0], SCI_COLOURISE, split, -1)
        assert snapshot(views[0], original) == snapshot(views[1], original) == before
        post(main, WM_CLOSE)
        assert process.wait(timeout=20) == 0
        assert path.read_bytes() == original
        return before, after
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path, help="Earlier notex build linked to the original lexer")
    parser.add_argument("ported", type=Path, help="New notex build linked to the Rust Python lexer")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="notex-python-smoke-") as directory:
        root = Path(directory)
        original = capture(args.original.resolve(), root / "original")
        ported = capture(args.ported.resolve(), root / "ported")
        assert original == ported, "Python style or fold mismatch in the edit-flow comparison"
    print("PASS Windows x64 Python highlighting, folding, partial recolor, split document and undo")


if __name__ == "__main__":
    main()
