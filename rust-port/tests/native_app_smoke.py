"""Exercise notex on a Windows desktop using an isolated portable copy."""

import argparse
import ctypes
import os
from ctypes import wintypes
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, sleep

# The checks read English texts, also on a Korean Windows.
os.environ.setdefault('NOTEX_UI_LANGUAGE', 'english')


WM_CLOSE = 0x0010
WM_SETTEXT = 0x000C
WM_COMMAND = 0x0111
WM_CHAR = 0x0102
IMPORT_USER_LANGUAGE = 800
CLONE_TO_OTHER_VIEW = 407
SCI_GETLENGTH = 2006
SCI_GETCHARAT = 2007
SCI_GETCURRENTPOS = 2008
SCI_GETSTYLEAT = 2010
SCI_GOTOPOS = 2025
SCI_SETSEL = 2160
SCI_UNDO = 2176
SCI_GETDOCPOINTER = 2357
SCI_COLOURISE = 4003
NPPMSG = 0x0400 + 1000
NPPM_GETBUFFERIDFROMPOS = NPPMSG + 59
NPPM_GETCURRENTBUFFERID = NPPMSG + 60
NPPM_GETBUFFERLANGTYPE = NPPMSG + 64

UDL = b'''<NotepadPlus>
  <UserLang name="Fixture UDL" ext="fixtureudl" udlVersion="2.1">
    <Settings>
      <Global caseIgnored="no" foldCompact="yes"/>
      <Prefix Keywords1="no"/>
    </Settings>
    <KeywordLists><Keywords name="Keywords1">UNICORN</Keywords></KeywordLists>
    <Styles>
      <WordsStyle name="KEYWORDS1" styleID="4" fgColor="112233" bgColor="FFFFFF" fontStyle="0"/>
    </Styles>
  </UserLang>
</NotepadPlus>'''

user32 = ctypes.WinDLL("user32", use_last_error=True)
window_callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
for name, arguments, result in [
    ("EnumWindows", [window_callback, wintypes.LPARAM], wintypes.BOOL),
    ("EnumChildWindows", [wintypes.HWND, window_callback, wintypes.LPARAM], wintypes.BOOL),
    ("GetWindowThreadProcessId", [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)], wintypes.DWORD),
    ("GetWindowTextW", [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int], ctypes.c_int),
    ("GetClassNameW", [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int], ctypes.c_int),
    ("GetDlgItem", [wintypes.HWND, ctypes.c_int], wintypes.HWND),
    ("IsWindowVisible", [wintypes.HWND], wintypes.BOOL),
    ("PostMessageW", [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM], wintypes.BOOL),
    ("SendMessageW", [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM], ctypes.c_ssize_t),
]:
    function = getattr(user32, name)
    function.argtypes = arguments
    function.restype = result


def windows(process, *, parent=None, class_name=None, title=None):
    handles = []

    @window_callback
    def visit(hwnd, _):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value != process.pid or not user32.IsWindowVisible(hwnd):
            return True
        text = ctypes.create_unicode_buffer(512)
        if class_name is not None:
            user32.GetClassNameW(hwnd, text, len(text))
            if text.value != class_name:
                return True
        if title is not None:
            user32.GetWindowTextW(hwnd, text, len(text))
            if text.value != title:
                return True
        handles.append(hwnd)
        return True

    if parent is None:
        user32.EnumWindows(visit, 0)
    else:
        user32.EnumChildWindows(parent, visit, 0)
    return handles


def wait_for(process, description, predicate):
    deadline = monotonic() + 10
    while monotonic() < deadline:
        value = predicate()
        if value:
            return value
        if process.poll() is not None:
            raise AssertionError(f"notex exited while waiting for {description}: {process.returncode}")
        sleep(0.04)
    raise AssertionError(f"Timed out waiting for {description}")


def post(hwnd, message, wparam=0, lparam=0):
    if not user32.PostMessageW(hwnd, message, wparam, lparam):
        raise ctypes.WinError(ctypes.get_last_error())


def send(hwnd, message, wparam=0, lparam=0):
    return user32.SendMessageW(hwnd, message, wparam, lparam)


def editor_bytes(hwnd):
    length = send(hwnd, SCI_GETLENGTH)
    return bytes(send(hwnd, SCI_GETCHARAT, position) & 0xFF for position in range(length))


def styled(hwnd):
    send(hwnd, SCI_COLOURISE, 0, -1)
    return all(send(hwnd, SCI_GETSTYLEAT, position) == 4 for position in range(len(b"UNICORN")))


def verify_visibility_messages(main):
    # The original host returns the old visible state for toolbar/status,
    # and the old hidden state for tab/menu.
    for setter, query, visible, hidden in [
        (51, 52, 0, 1),
        (70, 71, 1, 0),
        (72, 73, 0, 1),
        (74, 75, 1, 0),
    ]:
        assert send(main, NPPMSG + query) == 0
        assert send(main, NPPMSG + setter, 0, 1) == visible
        assert send(main, NPPMSG + query) == 1
        assert send(main, NPPMSG + setter, 0, 0) == hidden
        assert send(main, NPPMSG + query) == 0


def verify(executable):
    with TemporaryDirectory(prefix="notex-native-smoke-") as directory:
        root = Path(directory)
        copy = root / "NoteX.exe"
        profile = root / "profile"
        document = root / "sample.fixtureudl"
        definition = root / "fixture.xml"
        content = b"UNICORN plain\nsecond"
        document.write_bytes(content)
        definition.write_bytes(UDL)
        shutil.copyfile(executable, copy)
        processes = []

        def launch(*arguments):
            process = subprocess.Popen(
                [str(copy), "--profile", str(profile), *map(str, arguments)], cwd=root
            )
            processes.append(process)
            main = wait_for(
                process, "the editor window",
                lambda: windows(process, title=f"{document} - NoteX"),
            )[0]
            return process, main

        def editors(process, main, count):
            def ready():
                controls = windows(process, parent=main, class_name="Scintilla")
                return controls if len(controls) == count else None

            return wait_for(process, f"{count} native editor controls", ready)

        try:
            process, main = launch(document)
            editor, = editors(process, main, 1)
            verify_visibility_messages(main)
            assert send(main, NPPMSG + 95) == 1
            assert not styled(editor)
            post(main, WM_COMMAND, IMPORT_USER_LANGUAGE)
            dialog = wait_for(
                process, "the language import picker", lambda: windows(process, class_name="#32770")
            )[0]
            field = user32.GetDlgItem(dialog, 0x0480)
            if not field:
                field = windows(process, parent=dialog, class_name="Edit")[-1]
            path = ctypes.create_unicode_buffer(str(definition))
            assert send(field, WM_SETTEXT, 0, ctypes.addressof(path))
            post(dialog, WM_COMMAND, 1, user32.GetDlgItem(dialog, 1))
            wait_for(process, "the imported keyword style", lambda: styled(editor))

            post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
            first, second = editors(process, main, 2)
            assert send(first, SCI_GETDOCPOINTER) == send(second, SCI_GETDOCPOINTER) != 0
            buffer_id = send(main, NPPM_GETCURRENTBUFFERID)
            assert send(main, NPPM_GETBUFFERIDFROMPOS, 0, 0) == buffer_id != 0
            assert send(main, NPPM_GETBUFFERIDFROMPOS, 0, 1) == buffer_id
            assert send(main, NPPM_GETBUFFERLANGTYPE, buffer_id) == 15

            send(first, SCI_SETSEL, 0, 1)
            send(second, SCI_SETSEL, 3, 3)
            assert send(first, SCI_GETCURRENTPOS) == 1
            assert send(second, SCI_GETCURRENTPOS) == 3
            send(first, SCI_GOTOPOS, len(content))
            post(first, WM_CHAR, ord("!"), 1)
            wait_for(
                process, "the edit in both views",
                lambda: editor_bytes(first) == editor_bytes(second) == content + b"!",
            )
            send(second, SCI_UNDO)
            assert editor_bytes(first) == editor_bytes(second) == content

            post(main, WM_CLOSE)
            assert process.wait(timeout=10) == 0
            process, main = launch()
            assert all(styled(editor) for editor in editors(process, main, 2))
            post(main, WM_CLOSE)
            assert process.wait(timeout=10) == 0
        finally:
            for process in processes:
                if process.poll() is None:
                    process.kill()
                    process.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True))
    print("Passed native UDL import, shared views, undo, plugin IDs and visibility, and restart.")
