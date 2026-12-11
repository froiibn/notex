"""Exercise the Windows shell drop and persisted side-panel splitters."""

import argparse
from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import WM_CLOSE, WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows

user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetWindowRect.restype = wintypes.BOOL
user32.GetParent.argtypes = [wintypes.HWND]
user32.GetParent.restype = wintypes.HWND
user32.ScreenToClient.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.ScreenToClient.restype = wintypes.BOOL
user32.GetPropW.argtypes = [wintypes.HWND, wintypes.LPCWSTR]
user32.GetPropW.restype = wintypes.HANDLE


@contextmanager
def launch(executable, plugin, profile, paths, initial=None):
    profile.mkdir(exist_ok=True)
    env = dict(os.environ, NOTEX_TEST_DROP_FIRST=str(paths[0]))
    if len(paths) > 1:
        env["NOTEX_TEST_DROP_SECOND"] = str(paths[1])
    else:
        env.pop("NOTEX_TEST_DROP_SECOND", None)
    args = [str(executable), "--multi-instance", "--no-session", "--profile", str(profile), "--plugin", str(plugin)]
    if initial is not None:
        args.append(str(initial))
    with subprocess.Popen(args, cwd=profile.parent, env=env) as process:
        try:
            main = wait_for(process, "notex main window", lambda: windows(process, class_name="notex"))[0]
            wait_for(process, "native test commands installed", lambda: user32.GetPropW(main, "notex.TestShellDropReady"))
            yield process, main
            post(main, WM_CLOSE)
            assert process.wait(timeout=10) == 0
        finally:
            if process.poll() is None:
                process.kill()


def tree(process, main):
    return next(iter(windows(process, parent=main, class_name="SysTreeView32")), None)


def width(window):
    rect = wintypes.RECT()
    assert user32.GetWindowRect(window, ctypes.byref(rect))
    return rect.right - rect.left


def window_rect(window):
    rect = wintypes.RECT()
    assert user32.GetWindowRect(window, ctypes.byref(rect))
    return rect.left, rect.top, rect.right, rect.bottom


def position(window, main, edge="left"):
    rect = wintypes.RECT()
    assert user32.GetWindowRect(window, ctypes.byref(rect))
    point = wintypes.POINT(rect.right + 1 if edge == "left" else rect.left - 2, rect.top + 25)
    assert user32.ScreenToClient(main, ctypes.byref(point))
    return point.x, point.y


def drag(main, message, x, y):
    post(main, message, 1 if message != 0x202 else 0, (x & 65535) | ((y & 65535) << 16))


def verify(executable, plugin):
    with TemporaryDirectory(prefix="notex-shell-x64-") as directory:
        root = Path(directory)
        folders = [root / "한글 루트", root / "Second folder"]
        for folder in folders:
            folder.mkdir()
        nested = folders[0] / "Nested"
        nested.mkdir()
        child = nested / "child.txt"
        child.write_bytes(b"child file")
        initial = root / "primary.txt"
        initial.write_bytes(b"primary")
        dropped = root / "dropped 한글.txt"
        dropped.write_bytes(b"dropped")

        profile = root / "workspace"
        with launch(executable, plugin, profile, folders) as (process, main):
            post(main, WM_COMMAND, 22000)
            workspace = wait_for(process, "workspace tree", lambda: tree(process, main))
            wait_for(process, "two root nodes", lambda: send(workspace, 0x1105) >= 2)
            before = width(workspace)
            x, y = position(workspace, main)
            drag(main, 0x201, x, y)
            drag(main, 0x200, x - 60, y)
            wait_for(process, "workspace shrinks before release", lambda: width(workspace) < before - 35)
            assert not windows(process, class_name="notex.ResizeGuide")
            post(main, 0x0100, 0x1B)
            wait_for(process, "Escape restores the original width", lambda: width(workspace) == before)
            assert not (profile / "panel-widths.json").exists()
            drag(main, 0x201, x, y)
            drag(main, 0x202, x - 55, y)
            stored = profile / "panel-widths.json"
            wait_for(process, "stored workspace width", stored.is_file)
            saved_width = width(workspace)
            assert json.loads(stored.read_text())["left"] is not None
            # The left group continues to reserve its width when the right
            # group is resized independently.
            post(main, WM_COMMAND, 44080)  # Document Map
            map_window = wait_for(process, "Document Map", lambda: next(iter(
                windows(process, parent=main, title="Document Map")
            ), None))
            map_host = user32.GetParent(map_window)
            x, y = position(map_host, main, "right")
            before = width(map_host)
            drag(main, 0x201, x, y)
            drag(main, 0x200, x - 45, y)
            wait_for(process, "right panel grows before release", lambda: width(map_host) > before + 25)
            drag(main, 0x202, x - 45, y)
            assert not windows(process, class_name="notex.ResizeGuide")
            wait_for(process, "right width persisted", lambda: json.loads(stored.read_text())["right"] is not None)
            assert width(workspace) == saved_width

        with launch(executable, plugin, profile, folders) as (process, main):
            post(main, WM_COMMAND, 22000)
            workspace = wait_for(process, "restored workspace tree", lambda: tree(process, main))
            wait_for(process, "persisted panel width", lambda: width(workspace) == saved_width)

        with launch(executable, plugin, root / "mixed", [folders[0], dropped]) as (process, main):
            post(main, WM_COMMAND, 22000)
            dialog = wait_for(process, "mixed drop rejected", lambda: windows(process, class_name="#32770", title="NoteX"))[0]
            post(dialog, WM_CLOSE)
            wait_for(process, "mixed error dismissed", lambda: not user32.IsWindowVisible(dialog))
            assert tree(process, main) is None

        profile = root / "recursive"
        profile.mkdir()
        (profile / "config.xml").write_text(
            '<NotepadPlus><GUIConfigs><GUIConfig name="MISC" isFolderDroppedOpenFiles="yes"/>'
            '</GUIConfigs></NotepadPlus>', encoding="utf-8",
        )
        with launch(executable, plugin, profile, [folders[0]]) as (process, main):
            editor = wait_for(process, "editor", lambda: windows(process, parent=main, class_name="Scintilla"))[0]
            post(main, WM_COMMAND, 22000)
            wait_for(process, "recursively opened file", lambda: editor_bytes(editor) == b"child file")
            assert tree(process, main) is None

        with launch(executable, plugin, root / "split", [dropped], initial) as (process, main):
            post(main, WM_COMMAND, 407)
            editors = wait_for(process, "cloned editors", lambda: (
                controls if len(controls := windows(process, parent=main, class_name="Scintilla")) == 2 else None
            ))
            post(main, WM_COMMAND, 22000)
            wait_for(process, "file opens in secondary pane", lambda: editor_bytes(editors[1]) == b"dropped")
            assert editor_bytes(editors[0]) == b"primary"

        profile = root / "placement"
        profile.mkdir()
        (profile / "config.xml").write_text(
            '<NotepadPlus><GUIConfigs><GUIConfig name="AppPosition" x="150" y="100" '
            'width="640" height="480" isMaximized="no"/></GUIConfigs></NotepadPlus>',
            encoding="utf-8",
        )
        with launch(executable, plugin, profile, [dropped]) as (process, main):
            left, top, right, bottom = window_rect(main)
            # GetWindowRect is DPI-virtualized in an unaware Python process.
            assert abs((right - left) * 480 - (bottom - top) * 640) < 640
        placement = json.loads((profile / "window-placement.json").read_text())
        assert placement == {"bounds": [150, 100, 790, 580], "maximized": False}
    print("PASS shell drop, mixed rejection, recursive option, target pane, splitter drag/cancel/restart, legacy placement")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("plugin", type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.plugin.resolve(strict=True))
