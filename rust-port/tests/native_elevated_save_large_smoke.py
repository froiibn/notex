"""Actual canonical Windows x64 app, >1GiB UTF16 save, human UAC consent.

This script never controls the secure desktop. Root must coordinate the user
before --accept-uac/--cancel-uac. Default mode declines the app's own prompt.
All source generation, editor reads and disk hashing use bounded chunks.
"""
import argparse
from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
from time import monotonic, sleep

from native_app_smoke import (
    CLONE_TO_OTHER_VIEW, SCI_GETDOCPOINTER, SCI_GETLENGTH, SCI_GOTOPOS,
    SCI_UNDO, WM_CHAR, WM_CLOSE, WM_COMMAND, post, user32, windows,
)
from native_elevated_save_smoke import acl
from native_remaining_lexer_smoke import RemoteMemory, kernel32

SCI_GETMODIFY, SCI_CANUNDO, SCI_REDO = 2159, 2174, 2011
SCI_GETTEXTRANGEFULL, SCI_GETREADONLY = 2039, 2140
CONVERT_UTF16LE, SAVE = 45013, 102
CHUNK = 1024 * 1024
SOURCE_BYTES = 512 * CHUNK + 4096
user32.SendMessageTimeoutW.argtypes = [
    wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
    wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t),
]
user32.SendMessageTimeoutW.restype = ctypes.c_ssize_t
user32.IsWindowEnabled.argtypes = [wintypes.HWND]
user32.IsWindowEnabled.restype = wintypes.BOOL


def progress(stage, **facts):
    print(json.dumps({"progress": stage, **facts}), flush=True)


def request_app_prompt(process, main, timeout=60, max_posts=3, retry_after=1.0):
    """Retry ordinary Save only before seeing a prompt and while main is idle.

    This controls the application's consent dialog, never Windows UAC.
    A visible dialog stops retries even before its buttons finish construction.
    """
    deadline = monotonic() + timeout
    last_post = None
    posts = 0
    seen = None
    progress("save-prompt: waiting for app consent")
    while monotonic() < deadline:
        if process.poll() is not None:
            raise AssertionError(f"App exited before save prompt: {process.returncode}")
        prompts = windows(process, title="Save with administrator permission", class_name="#32770")
        if prompts:
            seen = prompts[0]
        if seen is not None:
            if not user32.IsWindowVisible(seen):
                raise AssertionError("App save prompt disappeared before Yes/No were ready")
            buttons = [user32.GetDlgItem(seen, identity) for identity in (6, 7)]
            if all(button and user32.IsWindowVisible(button) and user32.IsWindowEnabled(button)
                   for button in buttons):
                progress("save-prompt: Yes/No ready", ordinarySavePosts=posts)
                return seen
        elif (user32.IsWindowEnabled(main) and not windows(process, class_name="#32770")
              and posts < max_posts
              and (last_post is None or monotonic() - last_post >= retry_after)):
            post(main, WM_COMMAND, SAVE)
            posts += 1
            last_post = monotonic()
            progress("save-prompt: posted ordinary Save", attempt=posts)
        sleep(0.1)
    raise AssertionError(f"App consent prompt did not become ready; ordinary Save posts={posts}, "
                         f"promptSeen={seen}, mainEnabled={bool(user32.IsWindowEnabled(main))}")


def send(hwnd, message, wparam=0, lparam=0, timeout=30_000):
    result = ctypes.c_size_t()
    if not user32.SendMessageTimeoutW(hwnd, message, wparam, lparam, 2, timeout,
                                      ctypes.byref(result)):
        raise TimeoutError(f"Window message {message} failed/timed out")
    return ctypes.c_ssize_t(result.value).value


def wait(process, description, predicate, timeout=600):
    deadline = monotonic() + timeout
    while monotonic() < deadline:
        if process.poll() is not None:
            raise AssertionError(f"App exited while waiting for {description}: {process.returncode}")
        try:
            value = predicate()
        except TimeoutError:
            value = None
        if value:
            return value
        sleep(0.1)
    raise AssertionError(f"Timed out waiting for {description}")


def sha_file(path):
    result = hashlib.sha256()
    with path.open("rb") as file:
        for block in iter(lambda: file.read(CHUNK), b""):
            result.update(block)
    return result.hexdigest().upper()


def generate_source(path, length):
    assert length > 512 * CHUNK and length % 128 == 0
    block = (b"A" * 126 + b"\r\n") * (CHUNK // 128)
    source, encoded = hashlib.sha256(), hashlib.sha256(b"\xff\xfe")
    with path.open("xb") as file:
        remaining = length
        while remaining:
            part = block[:min(remaining, len(block))]
            file.write(part)
            source.update(part)
            encoded.update(part.decode("ascii").encode("utf-16-le"))
            remaining -= len(part)
    edited = source.copy()
    edited.update(b"!")
    encoded.update(b"!\0")
    return source.hexdigest().upper(), edited.hexdigest().upper(), encoded.hexdigest().upper()


def editor_hash(process, editor):
    remote = RemoteMemory(process)
    data = remote.allocate(capacity=CHUNK + 1)
    descriptor = remote.allocate(capacity=24)
    result = hashlib.sha256()
    try:
        length = send(editor, SCI_GETLENGTH)
        for start in range(0, length, CHUNK):
            count = min(CHUNK, length - start)
            layout = ctypes.create_string_buffer(struct.pack("<qqQ", start, start + count, data))
            written = ctypes.c_size_t()
            assert kernel32.WriteProcessMemory(remote.handle, descriptor, layout, 24,
                                                ctypes.byref(written)) and written.value == 24
            assert send(editor, SCI_GETTEXTRANGEFULL, 0, descriptor) == count
            result.update(remote.read(data, count))
        return result.hexdigest().upper()
    finally:
        remote.close()


def assert_views(panes, document_id, length, modified=None, undo=None):
    assert len(panes) == 2
    for pane in panes:
        assert send(pane, SCI_GETDOCPOINTER) == document_id, "Shared document identity changed"
        assert send(pane, SCI_GETLENGTH) == length, "Shared text length changed"
        if modified is not None:
            assert bool(send(pane, SCI_GETMODIFY)) == modified
        if undo is not None:
            assert bool(send(pane, SCI_CANUNDO)) == undo


def signature_preflight(executable):
    repo = Path(__file__).resolve().parents[2]
    assert executable == (repo / "rust-port/target/release/NoteX.exe").resolve(strict=True), "Use the canonical release executable"
    with executable.open("rb") as file:
        file.seek(0x3C)
        pe = struct.unpack("<I", file.read(4))[0]
        file.seek(pe)
        assert file.read(4) == b"PE\0\0" and file.read(2) == b"\x64\x86", "Expected x64 PE"
    environment = dict(os.environ, NOTEX_TEST_EXE=str(executable),
                       NOTEX_TEST_SIGN_HELPER=str(repo / "rust-port/release-signing.ps1"))
    command = "$ErrorActionPreference='Stop'; . $env:NOTEX_TEST_SIGN_HELPER; $null=Assert-NotexAuthenticode $env:NOTEX_TEST_EXE @('AzureArtifactProfile:1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539')"
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", command],
                   env=environment, check=True, capture_output=True)
    return sha_file(executable)


@contextmanager
def launch_large(executable, profile, document):
    process = subprocess.Popen([str(executable), "--multi-instance", "--no-session", "-noPlugin",
                                "--profile", str(profile), "--", str(document)], cwd=profile.parent)
    try:
        main = wait(process, "large-file main window", lambda: windows(process, class_name="notex"))[0]
        editor = wait(process, "large document loaded", lambda:
                      next((pane for pane in windows(process, parent=main, class_name="Scintilla")
                            if send(pane, SCI_GETLENGTH, timeout=1000) == SOURCE_BYTES), None))
        yield process, main, editor
    finally:
        if process.poll() is None:
            handles = windows(process, class_name="notex")
            if handles:
                post(handles[0], WM_CLOSE)
                deadline = monotonic() + 10
                while process.poll() is None and monotonic() < deadline:
                    # Discard only this private test document on shutdown.
                    for dialog in windows(process, class_name="#32770"):
                        post(dialog, WM_COMMAND, 7)
                    sleep(0.1)
            if process.poll() is None:
                process.kill()
            process.wait(timeout=15)


def verify(executable, accept_uac=False, cancel_uac=False, target_change=False, report=None):
    exe_hash = signature_preflight(executable)
    identity = subprocess.check_output(["whoami.exe", "/user", "/fo", "csv", "/nh"])
    sid = __import__("re").search(rb"S-1-[0-9-]+", identity).group().decode("ascii")
    evidence = {"schema": 1, "executable": str(executable), "exeSha256": exe_hash,
                "sourceBytes": SOURCE_BYTES, "encodedBytes": 2 + 2 * (SOURCE_BYTES + 1),
                "actualUacApproved": False, "checks": []}
    with tempfile.TemporaryDirectory(prefix="notex-large-protected-save-") as directory:
        root = Path(directory).resolve()
        protected, profile = root / "protected", root / "profile"
        protected.mkdir()
        profile.mkdir()
        document = protected / "큰 문서 & UTF16.txt"
        original_sha, edited_sha, saved_sha = generate_source(document, SOURCE_BYTES)
        evidence.update(originalSha256=original_sha, editedEditorSha256=edited_sha,
                        expectedEncodedSha256=saved_sha)
        assert evidence["encodedBytes"] > 1024 * CHUNK

        def restrict():
            acl(protected, "/inheritance:r", "/grant:r", f"*{sid}:(OI)(CI)(RX)",
                "*S-1-5-32-544:(OI)(CI)(F)", "*S-1-5-18:(OI)(CI)(F)")

        try:
            restrict()
            try:
                with (protected / "ordinary-probe").open("xb"):
                    pass
            except PermissionError:
                pass
            else:
                raise AssertionError("Use a normal non-elevated Windows session")
            with launch_large(executable, profile, document) as (process, main, editor):
                assert not send(editor, SCI_GETREADONLY)
                assert editor_hash(process, editor) == original_sha
                post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
                panes = wait(process, "shared large editors", lambda:
                             value if len(value := windows(process, parent=main, class_name="Scintilla")) == 2 else None)
                document_id = send(editor, SCI_GETDOCPOINTER)
                assert_views(panes, document_id, SOURCE_BYTES)
                post(main, WM_COMMAND, CONVERT_UTF16LE)
                send(editor, SCI_GOTOPOS, SOURCE_BYTES)
                post(editor, WM_CHAR, ord("!"), 1)
                wait(process, "large shared edit", lambda: send(editor, SCI_GETLENGTH, timeout=1000) == SOURCE_BYTES + 1)
                assert_views(panes, document_id, SOURCE_BYTES + 1, modified=True, undo=True)
                assert editor_hash(process, editor) == edited_sha

                def prompt():
                    return request_app_prompt(process, main)

                own_prompt = prompt()
                post(own_prompt, WM_COMMAND, 7)
                wait(process, "declined app prompt", lambda: not user32.IsWindowVisible(own_prompt))
                assert sha_file(document) == original_sha
                assert_views(panes, document_id, SOURCE_BYTES + 1, modified=True, undo=True)
                evidence["checks"].append("app-consent decline preserves disk, shared DocId/text and Undo")

                if cancel_uac:
                    progress("cancel: requesting app consent")
                    own_prompt = prompt()
                    post(own_prompt, WM_COMMAND, 6)
                    print("ACTION: CANCEL Windows UAC for the large notex test; secure desktop is not automated", flush=True)
                    sleep(1)
                    wait(process, "human UAC cancellation", lambda:
                         not windows(process, class_name="#32770") and
                         user32.IsWindowEnabled(main) and
                         send(editor, SCI_GETMODIFY, timeout=1000) == 1)
                    progress("cancel: app responsive after human cancellation")
                    progress("cancel: checking unchanged disk hash")
                    assert sha_file(document) == original_sha
                    assert_views(panes, document_id, SOURCE_BYTES + 1, modified=True, undo=True)
                    progress("cancel: disk hash, shared document and Undo verified")
                    evidence["checks"].append("human UAC cancel preserves disk, both views and Undo")

                if accept_uac:
                    progress("approve: requesting next app consent")
                    own_prompt = prompt()
                    changed_sha = None
                    if target_change:
                        acl(protected, "/grant:r", f"*{sid}:(OI)(CI)(F)", "/T", "/C")
                        document.write_bytes(b"external target changed during approval\r\n")
                        changed_sha = sha_file(document)
                        restrict()
                    post(own_prompt, WM_COMMAND, 6)
                    print("ACTION: APPROVE Windows UAC for canonical notex; waiting for the actual large helper", flush=True)
                    if target_change:
                        error = wait(process, "changed-target rejection", lambda:
                                     next((dialog for dialog in windows(process, class_name="#32770")
                                           if dialog != own_prompt), None))
                        post(error, WM_COMMAND, 1)
                        assert sha_file(document) == changed_sha
                        assert_views(panes, document_id, SOURCE_BYTES + 1, modified=True, undo=True)
                        evidence["checks"].append("human-approved helper rejects changed target and retains views/Undo")
                    else:
                        wait(process, "large transactional commit", lambda: document.stat().st_size == evidence["encodedBytes"])
                        wait(process, "saved flag", lambda: send(editor, SCI_GETMODIFY, timeout=1000) == 0)
                        assert sha_file(document) == saved_sha
                        assert_views(panes, document_id, SOURCE_BYTES + 1, modified=False, undo=True)
                        evidence["actualUacApproved"] = True
                        evidence["actualEncodedSha256"] = saved_sha
                        evidence["checks"].append("actual UAC >1GiB UTF16LE file length/SHA256 and both views/Undo match")

                send(editor, SCI_UNDO)
                assert_views(panes, document_id, SOURCE_BYTES)
                assert editor_hash(process, editor) == original_sha
                evidence["checks"].append("Undo restores exact whole-document SHA256 in shared document")
                if accept_uac and not target_change:
                    send(editor, SCI_REDO)
                    assert_views(panes, document_id, SOURCE_BYTES + 1, modified=False, undo=True)
                    assert editor_hash(process, editor) == edited_sha
                    evidence["checks"].append("Redo restores saved shared document and clean savepoint")
        finally:
            # Every ACL mutation/removal stays inside this freshly created root.
            assert root.parent == Path(tempfile.gettempdir()).resolve()
            assert root.name.startswith("notex-large-protected-save-")
            assert protected.resolve().parent == root and not protected.is_symlink()
            acl(protected, "/grant:r", f"*{sid}:(OI)(CI)(F)", "/T", "/C")
    evidence["status"] = "passed"
    if report:
        report = report.resolve()
        report.parent.mkdir(parents=True, exist_ok=True)
        report.write_text(json.dumps(evidence, indent=2), encoding="utf-8")
    print(json.dumps(evidence, indent=2), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--accept-uac", action="store_true", help="Requires prior human coordination")
    parser.add_argument("--cancel-uac", action="store_true", help="Requires human to cancel secure-desktop UAC")
    parser.add_argument("--target-change-before-uac", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    if args.target_change_before_uac and not args.accept_uac:
        parser.error("--target-change-before-uac requires --accept-uac")
    verify(args.executable.resolve(strict=True), args.accept_uac, args.cancel_uac,
           args.target_change_before_uac, args.report)
