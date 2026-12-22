"""Time opening and scrolling large files in a real window under a temporary profile.

python rust-port/tests/large_file_benchmark.py <NoteX.exe> <fixture>... [--wrap] [--json out]

The fixtures come from large_file_fixtures.py; each ends with a marker line.

For each file it measures, from the process start:
  window   the main window exists
  loaded   the editor holds the whole file and answers messages
  painted  the first forced repaint of the editor after that has finished
then the longest time the window did not answer during the next seconds (idle work),
and the time of each of these, with a repaint after each step:
  PageDown x40, jumps to 25 positions (what dragging the thumb does), Ctrl+End, Ctrl+Home.
It checks that Ctrl+End puts the caret at the end and shows the last line.
"""

import argparse
import ctypes
import os
from ctypes import wintypes
import json
from pathlib import Path
import random
import statistics
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, perf_counter, sleep

user32 = ctypes.WinDLL('user32', use_last_error=True)
kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
psapi = ctypes.WinDLL('psapi', use_last_error=True)
ENUM = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


class Memory(ctypes.Structure):
    _fields_ = [('cb', wintypes.DWORD), ('faults', wintypes.DWORD)] + [(name, ctypes.c_size_t) for name in (
        'peak_working', 'working', 'peak_paged_pool', 'paged_pool',
        'peak_nonpaged_pool', 'nonpaged_pool', 'pagefile', 'peak_pagefile', 'private')]


for library, name, arguments, result in [
    (user32, 'EnumWindows', [ENUM, wintypes.LPARAM], wintypes.BOOL),
    (user32, 'EnumChildWindows', [wintypes.HWND, ENUM, wintypes.LPARAM], wintypes.BOOL),
    (user32, 'GetWindowThreadProcessId', [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)], wintypes.DWORD),
    (user32, 'GetClassNameW', [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int], ctypes.c_int),
    (user32, 'IsWindowVisible', [wintypes.HWND], wintypes.BOOL),
    (user32, 'PostMessageW', [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM], wintypes.BOOL),
    (user32, 'SendMessageTimeoutW', [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
                                     wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t)], ctypes.c_ssize_t),
    (user32, 'RedrawWindow', [wintypes.HWND, ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT], wintypes.BOOL),
    (psapi, 'GetProcessMemoryInfo', [wintypes.HANDLE, ctypes.POINTER(Memory), wintypes.DWORD], wintypes.BOOL),
]:
    function = getattr(library, name)
    function.argtypes, function.restype = arguments, result

WM_NULL, WM_CLOSE, WM_KEYDOWN, WM_KEYUP = 0x0000, 0x0010, 0x0100, 0x0101
VK_NEXT = 0x22
RDW_INVALIDATE, RDW_UPDATENOW, RDW_ERASE = 0x1, 0x100, 0x4
SCI_GETLENGTH, SCI_GETCHARAT, SCI_GETCURRENTPOS = 2006, 2007, 2008
SCI_GETLINECOUNT, SCI_GETFIRSTVISIBLELINE, SCI_LINESONSCREEN = 2154, 2152, 2370
SCI_SETFIRSTVISIBLELINE, SCI_DOCUMENTEND, SCI_DOCUMENTSTART = 2613, 2318, 2316
SCI_VISIBLEFROMDOCLINE, SCI_GETWRAPMODE, SCI_GETLEXER, SCI_GETENDSTYLED = 2220, 2269, 4002, 2028
MIB = 1024 * 1024


def send(hwnd, message, wparam=0, lparam=0, timeout=600_000):
    value = ctypes.c_size_t()
    # A short poll gives up on a window Windows considers hung; a measured call waits for it.
    flags = 0x2 if timeout < 1000 else 0
    if not user32.SendMessageTimeoutW(hwnd, message, wparam, lparam, flags, timeout, ctypes.byref(value)):
        return None
    return ctypes.c_ssize_t(value.value).value


def windows(pid, class_name, parent=None):
    found = []
    buffer = ctypes.create_unicode_buffer(64)

    @ENUM
    def visit(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            user32.GetClassNameW(hwnd, buffer, len(buffer))
            if buffer.value == class_name:
                found.append(hwnd)
        return True

    if parent is None:
        user32.EnumWindows(visit, 0)
    else:
        user32.EnumChildWindows(parent, visit, 0)
    return found


END = b'__NOTEX_LARGE_FILE_END__'


def ends_with_marker(hwnd):
    length = send(hwnd, SCI_GETLENGTH, timeout=50)
    if not length or length < 64:
        return False
    tail = bytes((send(hwnd, SCI_GETCHARAT, position) or 0) & 0xFF for position in range(length - 32, length))
    return END in tail


def repaint(hwnd):
    start = perf_counter()
    user32.RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW)
    send(hwnd, WM_NULL)
    return perf_counter() - start


def timed(hwnd, action):
    start = perf_counter()
    action()
    user32.RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_UPDATENOW)
    send(hwnd, WM_NULL)
    return perf_counter() - start


def summary(values):
    milliseconds = [value * 1000 for value in values]
    return {'median_ms': round(statistics.median(milliseconds), 1), 'max_ms': round(max(milliseconds), 1)}


def measure(executable, path, wrap, idle_seconds, settings=None):
    expected = path.stat().st_size
    with TemporaryDirectory(prefix='notex-large-file-', ignore_cleanup_errors=True) as temporary:
        root = Path(temporary)
        profile = root / 'profile'
        profile.mkdir()
        values = json.loads(settings.read_text(encoding='utf-8')) if settings else {'appearance': 'light'}
        values['word_wrap'] = wrap
        (profile / 'editor-settings.json').write_text(json.dumps(values), encoding='utf-8')
        (profile / 'window-placement.json').write_text(
            '{"bounds":[120,100,1560,1000],"maximized":false}', encoding='utf-8')
        start = perf_counter()
        process = subprocess.Popen([executable, '--profile', profile, '--multi-instance', '--', path], cwd=root)
        result = {'file': path.name, 'bytes': expected, 'wrap': wrap}
        try:
            deadline = monotonic() + 600
            main = None
            while main is None:
                if monotonic() > deadline or process.poll() is not None:
                    raise AssertionError('no main window')
                found = windows(process.pid, 'notex')
                main = found[0] if found else None
                sleep(0.005)
            result['window_s'] = round(perf_counter() - start, 3)
            editor = None
            while editor is None:
                if monotonic() > deadline or process.poll() is not None:
                    raise AssertionError('file not loaded')
                for hwnd in windows(process.pid, 'Scintilla', main):
                    # The whole file is there when its end marker is.
                    if ends_with_marker(hwnd):
                        editor = hwnd
                        break
                else:
                    sleep(0.01)
            result['loaded_s'] = round(perf_counter() - start, 3)
            repaint(editor)
            result['painted_s'] = round(perf_counter() - start, 3)
            # The longest time the window did not answer while it did idle work.
            longest = 0
            until = perf_counter() + idle_seconds
            while perf_counter() < until:
                before = perf_counter()
                send(main, WM_NULL)
                longest = max(longest, perf_counter() - before)
                sleep(0.01)
            result['idle_unresponsive_max_ms'] = round(longest * 1000, 1)
            lines = send(editor, SCI_GETLINECOUNT)
            result['lines'] = lines
            result['lexer'] = send(editor, SCI_GETLEXER)
            result['wrap_mode'] = send(editor, SCI_GETWRAPMODE)
            result['length'] = send(editor, SCI_GETLENGTH)
            result['end_styled'] = send(editor, SCI_GETENDSTYLED)

            page_down = [timed(editor, lambda: (send(editor, WM_KEYDOWN, VK_NEXT, 0x01510001),
                                               send(editor, WM_KEYUP, VK_NEXT, 0xC1510001)))
                         for _ in range(40)]
            result['page_down'] = summary(page_down)
            rng = random.Random(3)
            targets = [int(lines * rng.random()) for _ in range(25)]
            jumps = [timed(editor, lambda line=line: send(editor, SCI_SETFIRSTVISIBLELINE, line)) for line in targets]
            result['thumb_jumps'] = summary(jumps)
            result['ctrl_end_ms'] = round(timed(editor, lambda: send(editor, SCI_DOCUMENTEND)) * 1000, 1)
            caret = send(editor, SCI_GETCURRENTPOS)
            first = send(editor, SCI_GETFIRSTVISIBLELINE)
            on_screen = send(editor, SCI_LINESONSCREEN)
            last_visible = send(editor, SCI_VISIBLEFROMDOCLINE, lines - 1)
            result['end'] = {
                'caret_at_end': caret == send(editor, SCI_GETLENGTH),
                'last_line_shown': first <= last_visible < first + on_screen,
                'first_visible': first,
                'last_line_display': last_visible,
                'lines_on_screen': on_screen,
            }
            result['ctrl_home_ms'] = round(timed(editor, lambda: send(editor, SCI_DOCUMENTSTART)) * 1000, 1)
            memory = Memory()
            memory.cb = ctypes.sizeof(memory)
            psapi.GetProcessMemoryInfo(int(process._handle), ctypes.byref(memory), memory.cb)
            result['private_mib'] = round(memory.private / MIB)
            result['peak_working_mib'] = round(memory.peak_working / MIB)
        finally:
            process.kill()
            process.wait()
        return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('executable', type=Path)
    parser.add_argument('files', type=Path, nargs='+')
    parser.add_argument('--wrap', action='store_true')
    parser.add_argument('--idle', type=float, default=3.0)
    parser.add_argument('--json', type=Path)
    parser.add_argument('--settings', type=Path, help='editor-settings.json to start from')
    arguments = parser.parse_args()
    results = []
    for path in arguments.files:
        result = measure(arguments.executable.resolve(), path.resolve(), arguments.wrap, arguments.idle, arguments.settings)
        print(json.dumps(result), flush=True)
        results.append(result)
    if arguments.json:
        arguments.json.parent.mkdir(parents=True, exist_ok=True)
        arguments.json.write_text(json.dumps(results, indent=1), encoding='utf-8')


if __name__ == '__main__':
    main()
