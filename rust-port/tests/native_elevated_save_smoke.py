"""Windows x64 protected-save regression; --accept-uac needs human UAC consent."""
import argparse
import ctypes
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from native_app_smoke import (
    CLONE_TO_OTHER_VIEW, SCI_GOTOPOS, SCI_UNDO, WM_CHAR, WM_COMMAND,
    editor_bytes, post, send, user32, wait_for, windows,
)
from native_language_preferences_smoke import launch

SCI_GETMODIFY, SCI_CANUNDO = 2159, 2174


def acl(path, *arguments):
    result = subprocess.run(["icacls.exe", str(path), *arguments], capture_output=True)
    if result.returncode:
        raise AssertionError(f"Fixture ACL change failed: {result.stdout!r} {result.stderr!r}")


def verify(executable, accept):
    identity = subprocess.check_output(["whoami.exe", "/user", "/fo", "csv", "/nh"])
    sid = re.search(rb"S-1-[0-9-]+", identity).group().decode("ascii")
    with TemporaryDirectory(prefix="notex-protected-save-") as directory:
        root = Path(directory)
        protected = root / "protected"
        protected.mkdir()
        document = protected / "한글 & document.txt"
        text = "보호된 문서\r\n"
        original = b"\xff\xfe" + text.encode("utf-16-le")
        document.write_bytes(original)
        profile = root / "profile"
        profile.mkdir()
        try:
            # Owner can restore this fixture's DACL, but a filtered admin token
            # cannot write document data. Elevated Administrators can write.
            acl(protected, "/inheritance:r", "/grant:r", f"*{sid}:(OI)(CI)(RX)",
                "*S-1-5-32-544:(OI)(CI)(F)", "*S-1-5-18:(OI)(CI)(F)")
            denied = False
            try:
                with (protected / "ordinary-write-probe").open("xb"):
                    pass
            except PermissionError:
                denied = True
            assert denied, "Run this fixture from a normal, non-elevated Windows session"
            with launch(executable, profile, document) as (process, main, editor):
                post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
                panes = wait_for(process, "shared editors", lambda:
                    result if len(result := windows(process, parent=main, class_name="Scintilla")) == 2 else None)
                content = text.encode("utf-8")
                assert all(editor_bytes(pane) == content for pane in panes)
                send(editor, SCI_GOTOPOS, len(content))
                post(editor, WM_CHAR, ord("!"), 1)
                wait_for(process, "shared edit", lambda: all(editor_bytes(pane) == content + b"!" for pane in panes))
                post(main, WM_COMMAND, 102)
                prompt = wait_for(process, "administrator save prompt", lambda:
                    windows(process, title="Save with administrator permission", class_name="#32770"))[0]
                post(prompt, WM_COMMAND, 7)  # Decline our application prompt.
                wait_for(process, "prompt dismissed", lambda: not user32.IsWindowVisible(prompt))
                assert document.read_bytes() == original
                assert send(editor, SCI_GETMODIFY) and send(editor, SCI_CANUNDO)
                assert all(editor_bytes(pane) == content + b"!" for pane in panes)
                print("PASS: access denial offers UAC; declining preserves disk, both panes and undo", flush=True)
                if accept:
                    post(main, WM_COMMAND, 102)
                    prompt = wait_for(process, "second administrator save prompt", lambda:
                        windows(process, title="Save with administrator permission", class_name="#32770"))[0]
                    post(prompt, WM_COMMAND, 6)
                    print("ACTION: approve Windows UAC for this notex test build; waiting up to 180 seconds", flush=True)
                    expected = original + "!".encode("utf-16-le")
                    deadline = monotonic() + 180
                    while document.read_bytes() != expected and monotonic() < deadline:
                        if process.poll() is not None:
                            raise AssertionError("Editor exited during UAC save")
                        sleep(0.15)
                    assert document.read_bytes() == expected, "UAC save was not approved or did not complete"
                    wait_for(process, "saved flag", lambda: not send(editor, SCI_GETMODIFY))
                    assert all(editor_bytes(pane) == content + b"!" for pane in panes)
                    assert send(editor, SCI_CANUNDO)
                    print("PASS: real UAC helper saved exact UTF-16 bytes; original views and undo retained", flush=True)
                send(editor, SCI_UNDO)
                assert all(editor_bytes(pane) == content for pane in panes)
                # A successful save followed by Undo is intentionally dirty;
                # redo restores the saved generation before normal shutdown.
                if accept:
                    send(editor, 2011)  # SCI_REDO
                    assert not send(editor, SCI_GETMODIFY)
        finally:
            # Only this newly-created fixture receives permissions changes.
            acl(protected, "/grant:r", f"*{sid}:(OI)(CI)(F)", "/T", "/C")
    print("PASS: protected-save fixture cleaned without touching user installations", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    parser.add_argument("--accept-uac", action="store_true")
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.accept_uac)
