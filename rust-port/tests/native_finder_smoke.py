"""Verify exact Finder selections and legacy search preferences on Windows."""

import argparse
import ctypes
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import (
    WM_CLOSE, WM_COMMAND, WM_SETTEXT, editor_bytes, post, send, user32, wait_for, windows,
)
from native_document_sidebar_smoke import bounds


def set_text(hwnd, value):
    text = ctypes.create_unicode_buffer(str(value))
    assert send(hwnd, WM_SETTEXT, 0, ctypes.addressof(text))


def get_text(hwnd):
    text = ctypes.create_unicode_buffer(512)
    send(hwnd, 0x000D, len(text), ctypes.addressof(text))
    return text.value


def control(process, main, control_id):
    for dialog in windows(process, parent=main, class_name="#32770"):
        if child := user32.GetDlgItem(dialog, control_id):
            return dialog, child


def verify_results_drag(process, main, panel):
    splitter, = wait_for(process, "results divider", lambda: windows(
        process, parent=main, class_name="notex.SearchResultsSplitter"
    ))
    initial = bounds(panel).top

    down = 30 | (2 << 16)
    moved = 30 | ((-33 & 0xFFFF) << 16)
    post(splitter, 0x0201, 1, down)  # WM_LBUTTONDOWN
    post(splitter, 0x0200, 1, moved)  # WM_MOUSEMOVE
    wait_for(process, "results resize before release", lambda: bounds(panel).top < initial - 15)
    assert not windows(process, class_name="notex.ResizeGuide")
    # The splitter is already under the pointer, so mouse-up uses its new client coordinates.
    post(splitter, 0x0202, 0, down)  # WM_LBUTTONUP


def verify(executable):
    with TemporaryDirectory(prefix="notex-finder-x64-") as directory:
        root = Path(directory)
        profile = root / "profile"
        profile.mkdir()
        (profile / "config.xml").write_text(
            '<NotepadPlus><GUIConfigs><GUIConfig name="URL">4</GUIConfig>'
            '<GUIConfig name="uriCustomizedSchemes">custom6://</GUIConfig>'
            '<GUIConfig name="ScintillaPrimaryView" isChangeHistoryEnabled="2"/>'
            '</GUIConfigs></NotepadPlus>',
            encoding="utf-8",
        )
        host = root / "host.txt"
        bookmarked = b"custom6://example.test\r\n"
        host_text = bookmarked + b"unbookmarked text"
        host.write_bytes(host_text)
        folder = root / "folder"
        folder.mkdir()
        source = folder / "source.txt"
        prefix = "한글 🧪 ".encode()
        content = prefix + b"key key\r\nkey end\r\n"
        source.write_bytes(content)

        with subprocess.Popen(
            [str(executable), "--multi-instance", "--no-session", "--profile", str(profile), str(host)],
            cwd=root,
        ) as process:
            try:
                main = wait_for(process, "main window", lambda: windows(process, class_name="notex"))[0]
                editor = wait_for(process, "editor", lambda: windows(process, parent=main, class_name="Scintilla"))[0]
                wait_for(process, "custom URL marker", lambda: send(editor, 2507, 8, 0))
                assert send(editor, 2681, 8) == 16, "Legacy URL highlight box missing"
                assert send(editor, 2781) == 5, "Legacy change indicator mode missing"

                post(main, WM_COMMAND, 316)  # Find in Files
                dialog = wait_for(process, "Find in Files", lambda: windows(process, class_name="#32770", title="Find in Files"))[0]
                set_text(user32.GetDlgItem(dialog, 600), "key")
                set_text(user32.GetDlgItem(dialog, 601), "*.txt")
                set_text(user32.GetDlgItem(dialog, 602), folder)
                post(dialog, WM_COMMAND, 1)
                panel, rows = wait_for(process, "file results", lambda: control(process, main, 606))
                wait_for(process, "two result rows", lambda: send(rows, 395) == 2)
                post(dialog, WM_COMMAND, 2)
                wait_for(process, "Find in Files to close", lambda: not user32.IsWindowVisible(dialog))
                verify_results_drag(process, main, panel)

                send(rows, 389, 1, 0)  # LB_SETSEL
                send(rows, 414, 0)  # LB_SETCARETINDEX
                double_click = (2 << 16) | 606  # LBN_DBLCLK
                post(panel, WM_COMMAND, double_click, rows)

                def selected_at(start):
                    return (send(editor, 2143), send(editor, 2145)) == (start, start + 3)

                wait_for(process, "exact double-click selection", lambda: selected_at(len(prefix)))
                post(main, WM_COMMAND, 43046)  # F4
                wait_for(process, "next occurrence on the same row", lambda: selected_at(len(prefix) + 4))
                post(main, WM_COMMAND, 105)  # Close source tab
                wait_for(process, "host tab", lambda: "host.txt" in get_text(main))

                stamp = source.stat()
                replacement = folder / "replacement.tmp"
                replacement.write_bytes(content.replace(b"end", b"new"))
                os.utime(replacement, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
                replacement.replace(source)
                assert source.stat().st_mtime_ns == stamp.st_mtime_ns
                post(panel, WM_COMMAND, 1)  # Enter on the selected result
                status = user32.GetDlgItem(panel, 607)
                wait_for(process, "stale file result", lambda: "stale" in get_text(status))
                assert "host.txt" in get_text(main), "A changed source was opened"

                post(main, WM_COMMAND, 43005)  # Toggle first bookmark
                wait_for(process, "first bookmark", lambda: send(editor, 2046, 0) & (1 << 20))
                post(main, WM_COMMAND, 43051)  # Remove unbookmarked lines
                wait_for(process, "only bookmarked text", lambda: editor_bytes(editor) == bookmarked)
                post(editor, 2176)  # Undo
                wait_for(process, "undo unbookmarked line removal", lambda: editor_bytes(editor) == host_text)
                post(main, WM_CLOSE)
                assert process.wait(timeout=10) == 0
            finally:
                if process.poll() is None:
                    process.kill()
    print("PASS native Finder exact double-click and F4 selection, stale source, legacy URL and history, bookmark removal and undo")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    verify(parser.parse_args().executable.resolve(strict=True))
