"""Compare all newly migrated lexer IDs in two Windows x64 notex applications.

The JSON migration fixtures determine the lexer names, keywords, properties and
representative text. A tiny isolated plugin activates each factory on the UI
thread: NPPM_CREATELEXER intentionally rejects cross-process pointer messages.
All document operations and observations then use the live Scintilla control.

Usage:
    python rust-port/tests/native_remaining_lexer_smoke.py OLD.exe NEW.exe

The plugin is built in the temporary test directory using g++ (or --compiler).
Only private portable executable copies, plugin files and profiles are used.
"""

import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import WM_CHAR, WM_CLOSE, WM_COMMAND, post, wait_for, windows
from upstream_inputs import upstream_dir


SCI_ADDTEXT = 2001
SCI_CLEARALL = 2004
SCI_CLEARDOCUMENTSTYLE = 2005
SCI_GETLENGTH = 2006
SCI_SETUNDOCOLLECTION = 2012
SCI_SETSAVEPOINT = 2014
SCI_GETSTYLEINDEXAT = 2038
SCI_SETLINESTATE = 2092
SCI_GETLINESTATE = 2093
SCI_GETLINECOUNT = 2154
SCI_SETSEL = 2160
SCI_EMPTYUNDOBUFFER = 2175
SCI_UNDO = 2176
SCI_GETTEXT = 2182
SCI_GETFOLDLEVEL = 2223
SCI_GETLEXER = 4002
SCI_COLOURISE = 4003
SCI_SETPROPERTY = 4004
SCI_SETKEYWORDS = 4005
SCI_GETLEXERLANGUAGE = 4012

HELPER_SOURCE = r'''
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <cstdlib>
#include <cwchar>
#include "PluginInterface.h"

static NppData host{};
static FuncItem command{};
static wchar_t requestPath[32768]{};
static wchar_t resultPath[32768]{};
static bool ready{};

static void activate() {
    FILE *request = _wfopen(requestPath, L"rb");
    if (!request) return;
    char number[64]{}, name[128]{};
    const bool valid = std::fgets(number, sizeof(number), request)
        && std::fgets(name, sizeof(name), request);
    std::fclose(request);
    if (!valid) return;
    const unsigned long long sequence = std::strtoull(number, nullptr, 10);
    wchar_t wideName[128]{};
    for (size_t index = 0; index < sizeof(name); ++index) {
        const unsigned char ch = static_cast<unsigned char>(name[index]);
        if (ch == 0 || ch == '\r' || ch == '\n') {
            name[index] = 0;
            break;
        }
        if (ch > 127) return;
        wideName[index] = ch;
    }
    int view = 0;
    SendMessageW(host._nppHandle, NPPM_GETCURRENTSCINTILLA, 0,
        reinterpret_cast<LPARAM>(&view));
    const HWND editor = view == 1 ? host._scintillaSecondHandle : host._scintillaMainHandle;
    const LRESULT lexer = SendMessageW(host._nppHandle, NPPM_CREATELEXER, 0,
        reinterpret_cast<LPARAM>(wideName));
    char actual[128]{};
    int identifier = -1;
    if (lexer && editor) {
        SendMessageW(editor, SCI_SETILEXER, 0, lexer);
        SendMessageW(editor, SCI_GETLEXERLANGUAGE, 0, reinterpret_cast<LPARAM>(actual));
        identifier = static_cast<int>(SendMessageW(editor, SCI_GETLEXER, 0, 0));
    }
    if (FILE *result = _wfopen(resultPath, L"wb")) {
        std::fprintf(result, "%llu %s %llu %d %s %llu\n", sequence, name,
            static_cast<unsigned long long>(lexer), identifier, actual,
            static_cast<unsigned long long>(reinterpret_cast<UINT_PTR>(editor)));
        std::fclose(result);
    }
}
extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) const wchar_t *getName() { return L"Remaining Lexer Smoke"; }
extern "C" __declspec(dllexport) void setInfo(NppData data) {
    host = data;
    GetEnvironmentVariableW(L"NOTEX_REMAINING_LEXER_REQUEST", requestPath, 32768);
    GetEnvironmentVariableW(L"NOTEX_REMAINING_LEXER_RESULT", resultPath, 32768);
    std::wcscpy(command._itemName, L"Activate fixture lexer");
    command._pFunc = activate;
}
extern "C" __declspec(dllexport) FuncItem *getFuncsArray(int *count) {
    *count = 1;
    return &command;
}
extern "C" __declspec(dllexport) void beNotified(SCNotification *notification) {
    if (!ready && command._cmdID != 0 && notification->nmhdr.code == NPPN_READY) {
        if (FILE *result = _wfopen(resultPath, L"wb")) {
            std::fprintf(result, "READY %d\n", command._cmdID);
            std::fclose(result);
        }
        ready = true;
    }
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }
'''

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
user32 = ctypes.WinDLL("user32", use_last_error=True)
for name, arguments, result in [
    ("OpenProcess", [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD], wintypes.HANDLE),
    ("CloseHandle", [wintypes.HANDLE], wintypes.BOOL),
    ("VirtualAllocEx", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t,
                        wintypes.DWORD, wintypes.DWORD], ctypes.c_void_p),
    ("VirtualFreeEx", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t,
                       wintypes.DWORD], wintypes.BOOL),
    ("WriteProcessMemory", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p,
                            ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)], wintypes.BOOL),
    ("ReadProcessMemory", [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p,
                           ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)], wintypes.BOOL),
]:
    function = getattr(kernel32, name)
    function.argtypes = arguments
    function.restype = result
user32.SendMessageTimeoutW.argtypes = [
    wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
    wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t),
]
user32.SendMessageTimeoutW.restype = ctypes.c_ssize_t


def send(hwnd, message, wparam=0, lparam=0):
    """A broken lexer must fail the smoke test instead of hanging its runner."""
    result = ctypes.c_size_t()
    if not user32.SendMessageTimeoutW(hwnd, message, wparam, lparam, 2, 10000,
                                      ctypes.byref(result)):
        raise ctypes.WinError(ctypes.get_last_error() or 1460)
    return ctypes.c_ssize_t(result.value).value


class RemoteMemory:
    def __init__(self, process):
        self.process = process
        self.handle = kernel32.OpenProcess(0x0038, False, process.pid)
        if not self.handle:
            raise ctypes.WinError(ctypes.get_last_error())
        self.allocations = set()

    def allocate(self, content=b"", capacity=None):
        size = max(1, capacity or len(content) + 1)
        if len(content) > size:
            raise ValueError("Remote buffer is too small")
        address = kernel32.VirtualAllocEx(self.handle, None, size, 0x3000, 4)
        if not address:
            raise ctypes.WinError(ctypes.get_last_error())
        self.allocations.add(address)
        if content:
            buffer = ctypes.create_string_buffer(content, len(content))
            written = ctypes.c_size_t()
            if not kernel32.WriteProcessMemory(self.handle, address, buffer, len(content),
                                                ctypes.byref(written)) or written.value != len(content):
                raise ctypes.WinError(ctypes.get_last_error())
        return address

    def read(self, address, size):
        buffer = ctypes.create_string_buffer(size)
        actual = ctypes.c_size_t()
        if not kernel32.ReadProcessMemory(self.handle, address, buffer, size,
                                           ctypes.byref(actual)) or actual.value != size:
            raise ctypes.WinError(ctypes.get_last_error())
        return buffer.raw

    def free(self, address):
        if address in self.allocations:
            if not kernel32.VirtualFreeEx(self.handle, address, 0, 0x8000):
                raise ctypes.WinError(ctypes.get_last_error())
            self.allocations.remove(address)

    def text_message(self, editor, message, text, wparam=0):
        pointer = self.allocate(text + b"\0")
        try:
            return send(editor, message, wparam, pointer)
        finally:
            self.free(pointer)

    def property(self, editor, name, value):
        first = self.allocate(name.encode("utf-8") + b"\0")
        second = self.allocate(str(value).encode("utf-8") + b"\0")
        try:
            send(editor, SCI_SETPROPERTY, first, second)
        finally:
            self.free(second)
            self.free(first)

    def close(self):
        # The only handle and allocations belong to the process launched here.
        if self.process.poll() is None:
            for address in list(self.allocations):
                self.free(address)
        self.allocations.clear()
        kernel32.CloseHandle(self.handle)


def pe_x64(path):
    with path.open("rb") as binary:
        if binary.read(2) != b"MZ":
            raise ValueError(f"Not a PE executable: {path}")
        binary.seek(0x3C)
        offset, = struct.unpack("<I", binary.read(4))
        binary.seek(offset)
        if binary.read(4) != b"PE\0\0" or binary.read(2) != b"\x64\x86":
            raise ValueError(f"Windows x64 binary required: {path}")


def build_helper(repository, folder, compiler):
    source = folder / "RemainingLexerSmoke.cxx"
    dll = folder / "RemainingLexerSmoke.dll"
    source.write_text(HELPER_SOURCE, encoding="utf-8")
    subprocess.run([
        compiler, "-std=c++17", "-shared", "-O2", "-DUNICODE", "-D_UNICODE",
        "-static-libstdc++", "-static-libgcc", "-fno-exceptions", "-fno-rtti",
        "-I", str(upstream_dir(repository) / "PowerEditor/src/MISC/PluginsManager"),
        "-I", str(upstream_dir(repository) / "scintilla/include"),
        str(source), "-o", str(dll), "-luser32",
    ], check=True, capture_output=True, text=True)
    pe_x64(dll)
    return dll


def fixtures(directory, names=None):
    selected = {}
    for path in sorted(directory.glob("*.json")):
        for case in json.loads(path.read_text(encoding="utf-8"))["cases"]:
            name = case["name"]
            if name in selected or names is not None and name not in names:
                continue
            text = next((text for text in case["texts"] if text.strip()), "")
            if not text:
                raise AssertionError(f"No representative text for {name}")
            properties = dict(case.get("properties", {}))
            properties.setdefault("fold", "1")
            selected[name] = {
                "name": name, "manifest": path.name, "text": text.encode("utf-8"),
                "keywords": case.get("keywords", []), "properties": properties,
            }
    missing = (names or set()) - selected.keys()
    if missing:
        raise AssertionError(f"Missing lexer fixtures: {sorted(missing)}")
    return [selected[name] for name in sorted(selected)]


def status(path):
    try:
        return path.read_text(encoding="ascii").strip().split()
    except (FileNotFoundError, PermissionError):
        return []


def editor_text(editor, memory):
    length = send(editor, SCI_GETLENGTH)
    pointer = memory.allocate(capacity=length + 1)
    try:
        send(editor, SCI_GETTEXT, length + 1, pointer)
        return memory.read(pointer, length + 1)[:length]
    finally:
        memory.free(pointer)


def snapshot(editor, memory, expected):
    actual = editor_text(editor, memory)
    if actual != expected:
        raise AssertionError(f"Live text changed unexpectedly: {actual!r} != {expected!r}")
    pointer = memory.allocate(capacity=256)
    try:
        send(editor, SCI_GETLEXERLANGUAGE, 0, pointer)
        language = memory.read(pointer, 256).split(b"\0", 1)[0].decode("ascii")
    finally:
        memory.free(pointer)
    lines = send(editor, SCI_GETLINECOUNT)
    return {
        "lexer": send(editor, SCI_GETLEXER), "name": language,
        "styles": [send(editor, SCI_GETSTYLEINDEXAT, position) for position in range(len(expected))],
        "folds": [send(editor, SCI_GETFOLDLEVEL, line) for line in range(lines)],
        "states": [send(editor, SCI_GETLINESTATE, line) for line in range(lines)],
    }


def smoke(executable, dll, folder, cases):
    folder.mkdir()
    binary = folder / "notex.exe"
    shutil.copy2(executable, binary)
    request = folder / "request.txt"
    result = folder / "result.txt"
    document = folder / "fixture.txt"
    document.write_bytes(b"")
    env = dict(os.environ,
               NOTEX_REMAINING_LEXER_REQUEST=str(request),
               NOTEX_REMAINING_LEXER_RESULT=str(result))
    env.pop("NOTEX_PROFILE_DIR", None)
    process = subprocess.Popen([
        str(binary), "--multi-instance", "--no-session", "--profile", str(folder / "profile"),
        "--plugin", str(dll), "--", str(document),
    ], cwd=folder, env=env)
    memory = None
    outcomes = []
    try:
        main = wait_for(process, "private smoke main window",
                        lambda: windows(process, class_name="notex"))[0]
        editor = wait_for(process, "private smoke Scintilla control", lambda:
                          windows(process, parent=main, class_name="Scintilla"))[0]
        ready = wait_for(process, "UI-thread factory helper ready", lambda:
                         (fields if (fields := status(result))[:1] == ["READY"] else None))
        command = int(ready[1])
        memory = RemoteMemory(process)
        for sequence, case in enumerate(cases, 1):
            temporary = request.with_suffix(".tmp")
            temporary.write_text(f"{sequence}\n{case['name']}\n", encoding="ascii")
            temporary.replace(request)
            post(main, WM_COMMAND, command)
            activated = wait_for(process, f"{case['name']} native factory", lambda:
                                 (fields if (fields := status(result))[:1] == [str(sequence)]
                                  and len(fields) >= 6 else None))
            if int(activated[2]) == 0 or activated[4].casefold() != case["name"].casefold():
                raise AssertionError(f"Factory activation failed: {activated}")
            editor = int(activated[5])
            send(editor, SCI_SETUNDOCOLLECTION, 0)
            send(editor, SCI_CLEARALL)
            text = case["text"]
            memory.text_message(editor, SCI_ADDTEXT, text, len(text))
            for slot, words in enumerate(case["keywords"]):
                memory.text_message(editor, SCI_SETKEYWORDS, words.encode("utf-8"), slot)
            for key, value in sorted(case["properties"].items()):
                memory.property(editor, key, value)
            send(editor, SCI_CLEARDOCUMENTSTYLE)
            for line in range(send(editor, SCI_GETLINECOUNT)):
                send(editor, SCI_SETLINESTATE, line, 0)
            send(editor, SCI_SETUNDOCOLLECTION, 1)
            send(editor, SCI_EMPTYUNDOBUFFER)
            send(editor, SCI_SETSAVEPOINT)
            send(editor, SCI_COLOURISE, 0, -1)
            before = snapshot(editor, memory, text)
            assert before["name"] == activated[4] and before["lexer"] == int(activated[3]), case["name"]
            # Replace an ASCII character so the edit preserves UTF-8 boundaries.
            position = next((i for i, ch in enumerate(text) if 48 <= ch <= 122 and ch != 92), 0)
            replacement = ord("Y") if text[position] == ord("X") else ord("X")
            send(editor, SCI_SETSEL, position, position + 1)
            send(editor, WM_CHAR, replacement)
            edited = text[:position] + bytes([replacement]) + text[position + 1:]
            send(editor, SCI_COLOURISE, position, -1)
            after = snapshot(editor, memory, edited)
            send(editor, SCI_UNDO)
            send(editor, SCI_COLOURISE, position, -1)
            undone = snapshot(editor, memory, text)
            outcomes.append((before, after, undone))
            print(f"{executable.name}: {case['name']} live full/edit/undo collected", flush=True)
        send(editor, SCI_SETSAVEPOINT)
        post(main, WM_CLOSE)
        if process.wait(timeout=20) != 0:
            raise AssertionError(f"Private smoke process exited with {process.returncode}")
    finally:
        try:
            if memory is not None:
                memory.close()
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=10)
    return outcomes


def difference(expected, actual):
    for phase, first, second in zip(("full", "edit", "undo"), expected, actual, strict=True):
        for key in ("lexer", "name", "styles", "folds", "states"):
            if first[key] != second[key]:
                if isinstance(first[key], list):
                    for position, (a, b) in enumerate(zip(first[key], second[key])):
                        if a != b:
                            return f"{phase} {key}[{position}]: original {a}, candidate {b}"
                    return f"{phase} {key} length: original {len(first[key])}, candidate {len(second[key])}"
                return f"{phase} {key}: original {first[key]!r}, candidate {second[key]!r}"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--compiler", default="g++")
    parser.add_argument("--filter", help="Comma-separated lexer names; default verifies every JSON fixture ID")
    parser.add_argument("--workspace", type=Path, help="Parent directory for private temporary files")
    parser.add_argument("--report", type=Path, help="Write the final comparison summary as JSON")
    args = parser.parse_args()
    if ctypes.sizeof(ctypes.c_void_p) != 8:
        parser.error("Run with 64-bit Python on Windows x64")
    original = args.original.resolve(strict=True)
    candidate = args.candidate.resolve(strict=True)
    pe_x64(original)
    pe_x64(candidate)
    repository = Path(__file__).resolve().parents[2]
    selected = set(args.filter.split(",")) if args.filter else None
    cases = fixtures(Path(__file__).with_name("lexer_fixtures"), selected)
    if selected is None and len(cases) != 66:
        raise AssertionError(f"Expected all 66 migrated lexer IDs, found {len(cases)}")
    with TemporaryDirectory(prefix="notex-remaining-lexers-", dir=args.workspace) as directory:
        root = Path(directory)
        try:
            dll = build_helper(repository, root, args.compiler)
        except subprocess.CalledProcessError as error:
            raise RuntimeError(f"Smoke helper build failed:\n{error.stdout}\n{error.stderr}") from error
        expected = smoke(original, dll, root / "original", cases)
        actual = smoke(candidate, dll, root / "candidate", cases)
    results = []
    for case, first, second in zip(cases, expected, actual, strict=True):
        error = difference(first, second)
        results.append({"name": case["name"], "manifest": case["manifest"],
                        "passed": error is None, "error": error})
        print(f"{'FAIL' if error else 'PASS'} {case['name']} live style/fold/state full/edit/undo"
              + (f": {error}" if error else ""), flush=True)
    failures = sum(not result["passed"] for result in results)
    report = {"original": str(original), "candidate": str(candidate),
              "lexer_ids": len(cases), "snapshots_compared": len(cases) * 3,
              "failures": failures, "results": results}
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2), encoding="utf-8")
    if failures:
        raise AssertionError(f"{failures}/{len(cases)} live lexer IDs differ")
    print(f"Verified {len(cases)} live Windows x64 lexer IDs, {len(cases) * 3} full/edit/undo snapshots.")


if __name__ == "__main__":
    main()
