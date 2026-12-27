"""Move the pointer over the controls of the windows and count unfinished pictures.

A control that erases itself before it draws shows the empty state for a moment, and
under a moving pointer that is a flicker. For every control this tool takes the picture
at rest and under the pointer, then moves the pointer inside the control and in and out
of it, and samples the window all the time. A sample that is neither of the two pictures
is a state that nobody should see. The run fails if a control shows one.

Moves the real pointer. Run it from an interactive desktop and not together with another
GUI smoke test.

    python rust-port/tests/ui_hover_flicker.py rust-port/target/release/NoteX.exe [--only style-configurator,main]
"""

import argparse
import ctypes
import subprocess
from ctypes import wintypes
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter, sleep

from ui_dialog_capture import (DIALOGS, IDCANCEL, TCM_SETCURFOCUS, WM_CLOSE, WM_COMMAND, callback, class_of, children,
                               gdi32, text_of, top_windows, user32, wait_for)

# Text fields blink their caret, and the bars and columns are looked at through their parts.
SKIPPED = {'edit', 'scintilla', 'richedit50w', 'tooltips_class32', '#32770', 'static', 'msctls_updown32'}
# The Markdown preview and its editing tools, then one panel at a time.
PREVIEW = [44183, 44192]
PANELS = {'function-list': 408, 'workspace': 411, 'document-list': 44070, 'document-map': 44080, 'project': 44081,
          'characters': 42051, 'clipboard-history': 42052, 'incremental-search': 43011}
DROP_LIST = 0x014F
WIDTH, HEIGHT = 260, 90

user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND] + [ctypes.c_int] * 4 + [wintypes.UINT]
user32.WindowFromPoint.argtypes = [wintypes.POINT]
user32.WindowFromPoint.restype = wintypes.HWND
gdi32.BitBlt.argtypes = [wintypes.HDC] + [ctypes.c_int] * 4 + [wintypes.HDC, ctypes.c_int, ctypes.c_int, wintypes.DWORD]
gdi32.CreateDIBSection.argtypes = [wintypes.HDC, ctypes.c_void_p, wintypes.UINT, ctypes.POINTER(ctypes.c_void_p),
                                   wintypes.HANDLE, wintypes.DWORD]
gdi32.CreateDIBSection.restype = wintypes.HBITMAP


class Sampler:
    """The part of a control around the pointer."""

    def __init__(self, control, x, y, width, height):
        self.control = control
        self.left, self.top = max(0, x - WIDTH // 2), max(0, y - HEIGHT // 2)
        self.width, self.height = min(WIDTH, width - self.left), min(HEIGHT, height - self.top)
        self.source = user32.GetDC(control)
        self.memory = gdi32.CreateCompatibleDC(self.source)
        header = (ctypes.c_uint32 * 10)(40, self.width, (-self.height) & 0xFFFFFFFF, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
        self.bits = ctypes.c_void_p()
        self.bitmap = gdi32.CreateDIBSection(self.source, header, 0, ctypes.byref(self.bits), None, 0)
        self.previous = gdi32.SelectObject(self.memory, self.bitmap)

    def take(self):
        gdi32.BitBlt(self.memory, 0, 0, self.width, self.height, self.source, self.left, self.top, 0x00CC0020)
        gdi32.GdiFlush()
        return ctypes.string_at(self.bits, self.width * self.height * 4)

    def watch(self, seconds, allowed, bad):
        end, count = perf_counter() + seconds, 0
        while perf_counter() < end:
            picture = self.take()
            count += 1
            if picture not in allowed:
                bad.append(picture)
        return count

    def settle(self):
        last, same = None, 0
        for _ in range(60):
            picture = self.take()
            same = same + 1 if picture == last else 0
            if same == 6:
                return picture
            last = picture
            sleep(0.01)
        return None

    def close(self):
        gdi32.SelectObject(self.memory, self.previous)
        gdi32.DeleteObject(self.bitmap)
        gdi32.DeleteDC(self.memory)
        user32.ReleaseDC(self.control, self.source)


def descendants(parent):
    found = []

    @callback
    def visit(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            found.append(hwnd)
        return True

    user32.EnumChildWindows(parent, visit, 0)
    return found


def probe(control, rest):
    """Counts the unfinished pictures of one control, or returns None if it is covered."""
    bounds = wintypes.RECT()
    user32.GetClientRect(control, ctypes.byref(bounds))
    width, height = bounds.right, bounds.bottom
    if width < 8 or height < 8:
        return None
    # Below the header that a list view may have.
    spot = (min(width // 2, 60), min(height // 2, 70 if class_of(control).lower() == 'syslistview32' else 30))

    def move(x, y):
        point = wintypes.POINT(x, y)
        user32.MapWindowPoints(control, None, ctypes.byref(point), 1)
        user32.SetCursorPos(point.x, point.y)
        return point

    if user32.WindowFromPoint(move(*spot)) != control:
        return None
    sampler = Sampler(control, *spot, width, height)
    try:
        hot = sampler.settle()
        user32.SetCursorPos(*rest)
        idle = sampler.settle()
        if hot is None or idle is None:
            return None
        inside, crossing = [], []
        for step in range(6):
            move(*spot)
            sampler.watch(0.012, (idle, hot), crossing)
            user32.SetCursorPos(*rest)
            sampler.watch(0.012, (idle, hot), crossing)
        move(*spot)
        sampler.settle()
        for step in range(12):
            move(spot[0] + (step % 2) * 2, spot[1])
            sampler.watch(0.008, (idle, hot), inside)
        return len(inside), len(crossing)
    finally:
        sampler.close()


class ComboInfo(ctypes.Structure):
    _fields_ = [('size', wintypes.DWORD), ('item', wintypes.RECT), ('button', wintypes.RECT), ('state', wintypes.DWORD),
                ('combo', wintypes.HWND), ('edit', wintypes.HWND), ('list', wintypes.HWND)]


def probe_combo(combo):
    """Opens the list of a combo box and moves the pointer between its first rows."""
    info = ComboInfo(size=ctypes.sizeof(ComboInfo))
    if not user32.GetComboBoxInfo(wintypes.HWND(combo), ctypes.byref(info)):
        return None
    user32.SendMessageW(wintypes.HWND(combo), DROP_LIST, 1, 0)
    sleep(0.35)
    found = probe_rows(info.list, 0, user32.SendMessageW(wintypes.HWND(info.list), 0x01A1, 0, 0))
    user32.SendMessageW(wintypes.HWND(combo), DROP_LIST, 0, 0)
    sleep(0.1)
    return found


def probe_rows(listing, top, height):
    """Moves the pointer between two rows of a list."""
    bounds = wintypes.RECT()
    user32.GetClientRect(listing, ctypes.byref(bounds))
    if not user32.IsWindowVisible(listing) or bounds.bottom < top + height * 2 or bounds.right < 40:
        return None

    def move(index, shift=0):
        point = wintypes.POINT(30 + shift, top + height * index + height // 2)
        user32.MapWindowPoints(listing, None, ctypes.byref(point), 1)
        user32.SetCursorPos(point.x, point.y)

    sampler = Sampler(listing, min(120, bounds.right // 2), min(top + height, bounds.bottom // 2), bounds.right, bounds.bottom)
    try:
        pictures = []
        for index in (0, 1):
            move(index)
            pictures.append(sampler.settle())
        inside, crossing = [], []
        for step in range(12):
            move(step % 2)
            sampler.watch(0.015, pictures, crossing)
        for step in range(12):
            move(1, step % 2 * 2)
            sampler.watch(0.008, pictures, inside)
        return (len(inside), len(crossing)) if None not in pictures else None
    finally:
        sampler.close()


def survey(name, window, results, seen):
    bounds = wintypes.RECT()
    user32.GetWindowRect(window, ctypes.byref(bounds))
    # A place in the window's title, where no control reacts.
    rest = ((bounds.left + bounds.right) // 2, bounds.top + 6)
    for control in descendants(window):
        kind = class_of(control).lower()
        if kind in SKIPPED or not user32.IsWindowEnabled(control):
            continue
        label = text_of(control)[:32]
        style = user32.GetWindowLongW(control, -16) & 0xF
        main = name == 'main' or name in PANELS
        key = (kind, style, name if kind != 'button' else '', label if kind != 'button' or main else '')
        if seen.get(key, 0) >= 2:
            continue
        found = probe(control, rest)
        if found is None:
            continue
        seen[key] = seen.get(key, 0) + 1
        results.append((name, kind, style, label, *found))
        rows = probe_combo(control) if kind == 'combobox' else None
        if kind in ('listbox', 'syslistview32', 'systreeview32'):
            rows = probe_rows(control, 60 if kind == 'syslistview32' else 32, 28)
        if rows is not None:
            results.append((name, f'rows of {kind}', style, label, *rows))


def run(executable, only):
    results, seen = [], {}
    cursor = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(cursor))
    with TemporaryDirectory(prefix='notex-hover-', ignore_cleanup_errors=True) as temp:
        directory = Path(temp)
        sample = directory / 'sample.md'
        sample.write_text('# Title\n\ntext\n\n- item\n', encoding='utf-8')
        process = subprocess.Popen([str(executable), '--profile', str(directory / 'profile'), '--multi-instance',
                                    '--no-session', '--', str(sample)], cwd=directory)
        try:
            main = wait_for(process, lambda: next((w for w in top_windows(process) if class_of(w) == 'notex'), None), 20)
            assert main, 'the main window did not appear'
            sleep(0.8)
            user32.SetWindowPos(main, -1, 40, 40, 1300, 850, 0x40)
            if not only or 'main' in only:
                for command in PREVIEW:
                    user32.PostMessageW(main, WM_COMMAND, command, 0)
                    sleep(0.5)
                survey('main', main, results, seen)
                user32.PostMessageW(main, WM_COMMAND, PREVIEW[0], 0)
            for name, command in PANELS.items():
                if only and name not in only:
                    continue
                user32.PostMessageW(main, WM_COMMAND, command, 0)
                sleep(0.6)
                survey(name, main, results, seen)
                user32.PostMessageW(main, WM_COMMAND, command, 0)
                sleep(0.2)
            for name, steps in DIALOGS:
                if only and name not in only:
                    continue
                opened = []
                for action, value in steps:
                    before = set(top_windows(process))
                    if action == 'command':
                        user32.PostMessageW(main, WM_COMMAND, value, 0)
                    elif action == 'tab':
                        sleep(0.5)
                        tabs = next(c for c in children(opened[-1]) if class_of(c) == 'SysTabControl32')
                        user32.PostMessageW(tabs, TCM_SETCURFOCUS, value, 0)
                        continue
                    else:
                        target = next(c for c in children(opened[-1]) if user32.GetWindowLongW(c, -12) & 0xFFFF == value)
                        user32.PostMessageW(target, 0xF5, 0, 0)
                    dialog = wait_for(process, lambda: next(
                        (w for w in top_windows(process) if w not in before
                         and class_of(w) not in ('tooltips_class32', 'IME', 'MSCTFIME UI')), None))
                    if dialog:
                        opened.append(dialog)
                if opened:
                    sleep(0.5)
                    user32.SetWindowPos(opened[-1], -1, 0, 0, 0, 0, 0x13)
                    survey(name, opened[-1], results, seen)
                for dialog in reversed(opened):
                    user32.PostMessageW(dialog, WM_COMMAND, IDCANCEL, 0)
                    if not wait_for(process, lambda: not user32.IsWindowVisible(dialog), 1):
                        user32.PostMessageW(dialog, WM_CLOSE, 0, 0)
                        wait_for(process, lambda: not user32.IsWindowVisible(dialog), 1)
        finally:
            process.kill()
            process.wait()
            user32.SetCursorPos(cursor.x, cursor.y)
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('--only', default='', help='comma-separated dialog names, or main')
    parser.add_argument('--list', action='store_true', help='also print every control that was measured')
    arguments = parser.parse_args()
    found = run(arguments.executable.resolve(strict=True), set(filter(None, arguments.only.split(','))))
    print('\n'.join(f'  {name}: {kind} {label!r}' for name, kind, _, label, *_ in found)) if arguments.list else None
    failed = [entry for entry in found if entry[4] or entry[5]]
    for name, kind, style, label, inside, crossing in failed:
        print(f'{name}: {kind}/{style} {label!r}: {inside} unfinished pictures inside, {crossing} on entering and leaving')
    print(f'{"FAIL" if failed else "PASS"} {len(failed)} of {len(found)} controls flicker under the pointer')
    raise SystemExit(bool(failed))
