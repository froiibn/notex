"""Compare lexer behavior in two Windows x64 notex builds."""

import argparse
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from native_app_smoke import WM_CHAR, WM_CLOSE, editor_bytes, post, send, wait_for, windows


SCI_GETSTYLEINDEXAT = 2038
SCI_GETLINECOUNT = 2154
SCI_GETLINESTATE = 2093
SCI_GETFOLDLEVEL = 2223
SCI_SETSEL = 2160
SCI_UNDO = 2176
SCI_GETLEXER = 4002
SCI_COLOURISE = 4003
NPPM_ACTIVATEDOC = 1024 + 1000 + 28

SAMPLES = (
    (
        "sample.cpp",
        b"#define ENABLE 1\n#if ENABLE\nint main() {\n  return 0;\n}\n"
        b"#else\nint skipped;\n#endif\n#undef ENABLE\n",
        b"1\n#if",
        "0",
    ),
    (
        "sample.html",
        b"<div class='src'>\n<script>\nlet item = `head ${`nested ${2}`} tail`;\n"
        b"var pattern = /[a\\/]+/gi;\n</script>\n<script language='vbscript'>\nREM comment\n"
        b"</script>\n<script language='python'>\n  if True:\n    print('text')\n</script>\n</div>\n",
        b"`head",
        "'",
    ),
    (
        "sample.xml",
        b"<?xml version='1.0'?>\n<!DOCTYPE root [<!ENTITY item 'value'>]>\n"
        b"<root>\n<![CDATA[<literal>]]>\n&item;\n</root>\n",
        b"CDATA[",
        "X",
    ),
    (
        "sample.php",
        b"<html>\n<?php\n$v = <<<TEXT\n$value\nTEXT;\necho \"$v\";\n?>\n</html>\n",
        b"TEXT;",
        "N",
    ),
    (
        "sample.py",
        b"def sample(value):\n    message = f'{value!r}'\n    return message\n",
        b"f'{",
        "X",
    ),
)


def snapshot(editor, text):
    lines = send(editor, SCI_GETLINECOUNT)
    return (
        send(editor, SCI_GETLEXER),
        tuple(send(editor, SCI_GETSTYLEINDEXAT, position) for position in range(len(text))),
        tuple(send(editor, SCI_GETFOLDLEVEL, line) for line in range(lines)),
        tuple(send(editor, SCI_GETLINESTATE, line) for line in range(lines)),
    )


def smoke(executable, folder):
    binary = folder / "NoteX.exe"
    if executable.suffix.lower() == ".zip":
        with ZipFile(executable) as archive:
            # Archives from before the NoteX spelling name the member notex.exe.
            member = next(name for name in archive.namelist() if name.lower() == "notex.exe")
            binary.write_bytes(archive.read(member))
    else:
        shutil.copy2(executable, binary)
    paths = []
    for name, text, _, _ in SAMPLES:
        source = folder / name
        source.write_bytes(text)
        paths.append(source)
    profile = folder / "profile"
    process = subprocess.Popen(
        [binary, "--multi-instance", "--no-session", "--profile", profile, "--", *paths],
        cwd=folder,
    )
    outcomes = []
    try:
        main = wait_for(process, "main window", lambda: windows(process, class_name="notex"))[0]
        editor = wait_for(
            process,
            "editor view",
            lambda: windows(process, parent=main, class_name="Scintilla"),
        )[0]
        wait_for(process, "startup files", lambda: editor_bytes(editor) == SAMPLES[-1][1])
        for index, (name, text, marker, replacement) in enumerate(SAMPLES):
            assert send(main, NPPM_ACTIVATEDOC, 0, index), name
            assert editor_bytes(editor) == text, name
            send(editor, SCI_COLOURISE, 0, -1)
            before = snapshot(editor, text)
            position = text.index(marker)
            send(editor, SCI_SETSEL, position, position + 1)
            send(editor, WM_CHAR, ord(replacement))
            expected = text[:position] + replacement.encode("ascii") + text[position + 1:]
            assert editor_bytes(editor) == expected, name
            send(editor, SCI_COLOURISE, position, -1)
            after = snapshot(editor, expected)
            send(editor, SCI_UNDO)
            assert editor_bytes(editor) == text, f"{name} undo"
            send(editor, SCI_COLOURISE, position, -1)
            undone = snapshot(editor, text)
            outcomes.append((before, after, undone))
        post(main, WM_CLOSE)
        assert process.wait(timeout=15) == 0
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
    return outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="notex-priority-lexers-") as directory:
        root = Path(directory)
        original = root / "original"
        candidate = root / "candidate"
        original.mkdir()
        candidate.mkdir()
        expected = smoke(args.original.resolve(strict=True), original)
        actual = smoke(args.candidate.resolve(strict=True), candidate)
    for (name, *_), first, second in zip(SAMPLES, expected, actual, strict=True):
        assert first == second, f"{name} style, fold or lexer-state regression"
        print(f"PASS {name} style, folds and line state after open, edit and undo")


if __name__ == "__main__":
    main()
