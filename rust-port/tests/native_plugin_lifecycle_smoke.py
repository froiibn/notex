"""Run the original-header lifecycle DLL against an x64 notex build."""

import argparse
import ctypes
from ctypes import wintypes
import os
from pathlib import Path
import subprocess
import tempfile
import time


def wait_for_file(path, process, timeout=25):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline and process.poll() is None:
        if path.is_file():
            contents = path.read_text(encoding="ascii")
            if contents:
                return contents
        time.sleep(0.1)
    raise RuntimeError(f"did not receive {path.name}; exit code {process.poll()}")


def close_window(pid, system_session):
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    closed = False

    @callback_type
    def visit(window, _):
        nonlocal closed
        owner_pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner_pid))
        name = ctypes.create_unicode_buffer(30)
        if owner_pid.value == pid and user32.GetClassNameW(window, name, len(name)) and name.value == "notex":
            # Emulate the final system notification only in this isolated app.
            message, param = (0x0016, 1) if system_session else (0x0010, 0)
            closed = bool(user32.PostMessageW(window, message, param, 0))
            return False
        return True

    user32.EnumWindows(visit, 0)
    if not closed:
        raise RuntimeError("notex test window was not found")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("dll", type=Path)
    parser.add_argument("--end-session", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="notex-lifecycle-") as temp:
        root = Path(temp)
        (root / "first.txt").write_bytes(b"first")
        (root / "startup.txt").write_bytes(b"startup")
        (root / "opened.txt").write_bytes(b"old")
        process = subprocess.Popen(
            [
                str(args.exe.resolve(strict=True)),
                "--no-session",
                "--multi-instance",
                "--profile",
                str(root / "profile"),
                "--plugin",
                str(args.dll.resolve(strict=True)),
                str(root / "first.txt"),
                str(root / "startup.txt"),
            ],
            env={**os.environ, "NOTEX_TEST_LIFECYCLE": temp},
        )
        try:
            report = wait_for_file(root / "lifecycle.txt", process)
            print(report, flush=True)
            if not report.startswith("PASS "):
                raise RuntimeError("lifecycle notification assertions failed")
            close_window(process.pid, args.end_session)
            if process.wait(timeout=15) != 0:
                raise RuntimeError(f"notex exited with {process.returncode}")
            if (root / "shutdown.txt").read_text(encoding="ascii") != "shutdown":
                raise RuntimeError("DLL did not receive the shutdown notification")
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)


if __name__ == "__main__":
    main()
