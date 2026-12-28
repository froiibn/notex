"""Capture every app-owned dialog and measure it against rust-port/UI_DESIGN.md.

Starts NoteX under a temporary profile, opens each dialog through its command,
saves a PNG and records control geometry in dialog units. The report lists
labels that do not fit their control and deviations from the layout standard,
so a layout change can be compared before and after without opening each
dialog by hand. Run from an interactive Windows desktop; do not run together
with another GUI smoke test.

    python rust-port/tests/ui_dialog_capture.py rust-port/target/release/NoteX.exe OUTPUT_DIR
"""

import argparse
import ctypes
import os
import json
import subprocess
from ctypes import wintypes
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from PIL import Image

# The checks read English texts, also on a Korean Windows.
os.environ.setdefault('NOTEX_UI_LANGUAGE', 'english')

user32 = ctypes.WinDLL('user32', use_last_error=True)
gdi32 = ctypes.WinDLL('gdi32', use_last_error=True)
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

WM_CLOSE = 0x0010
TCM_SETCURFOCUS = 0x1330
WM_COMMAND = 0x0111
BM_CLICK = 0x00F5
IDCANCEL = 2
GWL_STYLE = -16
GWL_ID = -12
WS_VISIBLE = 0x10000000
PW_RENDERFULLCONTENT = 2

# (name, steps). A step is ('command', id) for the main window or
# ('click', control id) for the dialog opened by the previous step.
LARGE_FILES, EDITOR_DISPLAY, ALL_CATEGORIES = 1237, 1250, 1251

DIALOGS = [
    ('find', [('command', 310)]),
    ('replace', [('command', 311)]),
    ('mark', [('command', 43054)]),
    ('find-in-files', [('command', 316)]),
    ('go-to', [('command', 43004)]),
    ('find-characters', [('command', 43052)]),
    ('column-editor', [('command', 42034)]),
    ('run', [('command', 49000)]),
    ('hash-md5', [('command', 48501)]),
    ('shortcut-mapper', [('command', 48009)]),
    ('user-languages', [('command', 46250)]),
    ('language-menu', [('command', 9145)]),
    ('style-configurator', [('command', 46001)]),
    ('preferences', [('command', 48011)]),
    ('preferences-documents', [('command', 48011), ('tab', 1)]),
    ('preferences-session', [('command', 48011), ('tab', 2)]),
    ('preferences-icon-bar', [('command', 48011), ('tab', 3)]),
    ('preferences-large-files', [('command', 48011), ('tab', 1), ('click', LARGE_FILES)]),
    ('preferences-editor-display', [('command', 48011), ('click', EDITOR_DISPLAY)]),
    ('preferences-all-categories', [('command', 48011), ('click', ALL_CATEGORIES)]),
    ('windows', [('command', 11001)]),
    ('about', [('command', 47000)]),
    ('arguments', [('command', 47010)]),
    ('debug-info', [('command', 47012)]),
    ('summary', [('command', 44049)]),
    ('prompt-tab-width', [('command', 9063)]),
    ('prompt-menu-language', [('command', 9088)]),
    ('date-time-format', [('command', 9116)]),
    ('column-guides', [('command', 9164)]),
    ('link-schemes', [('command', 9117)]),
    ('default-directory', [('command', 9115)]),
    ('quick-open', [('command', 44174)]),
]

callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
for function, arguments, result in [
    (user32.EnumWindows, [callback, wintypes.LPARAM], wintypes.BOOL),
    (user32.EnumChildWindows, [wintypes.HWND, callback, wintypes.LPARAM], wintypes.BOOL),
    (user32.GetWindowThreadProcessId, [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)], wintypes.DWORD),
    (user32.IsWindowVisible, [wintypes.HWND], wintypes.BOOL),
    (user32.IsWindow, [wintypes.HWND], wintypes.BOOL),
    (user32.GetClassNameW, [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int], ctypes.c_int),
    (user32.GetWindowTextW, [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int], ctypes.c_int),
    (user32.GetWindowRect, [wintypes.HWND, ctypes.POINTER(wintypes.RECT)], wintypes.BOOL),
    (user32.GetClientRect, [wintypes.HWND, ctypes.POINTER(wintypes.RECT)], wintypes.BOOL),
    (user32.GetParent, [wintypes.HWND], wintypes.HWND),
    (user32.GetWindowLongW, [wintypes.HWND, ctypes.c_int], wintypes.LONG),
    (user32.MapWindowPoints, [wintypes.HWND, wintypes.HWND, ctypes.c_void_p, wintypes.UINT], ctypes.c_int),
    (user32.PostMessageW, [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM], wintypes.BOOL),
    (user32.GetDpiForWindow, [wintypes.HWND], wintypes.UINT),
    (user32.GetDC, [wintypes.HWND], wintypes.HDC),
    (user32.ReleaseDC, [wintypes.HWND, wintypes.HDC], ctypes.c_int),
    (user32.PrintWindow, [wintypes.HWND, wintypes.HDC, wintypes.UINT], wintypes.BOOL),
    (user32.SetForegroundWindow, [wintypes.HWND], wintypes.BOOL),
    (gdi32.CreateCompatibleDC, [wintypes.HDC], wintypes.HDC),
    (gdi32.CreateCompatibleBitmap, [wintypes.HDC, ctypes.c_int, ctypes.c_int], wintypes.HBITMAP),
    (gdi32.SelectObject, [wintypes.HDC, wintypes.HGDIOBJ], wintypes.HGDIOBJ),
    (gdi32.DeleteObject, [wintypes.HGDIOBJ], wintypes.BOOL),
    (gdi32.DeleteDC, [wintypes.HDC], wintypes.BOOL),
    (gdi32.GetDIBits, [wintypes.HDC, wintypes.HBITMAP, wintypes.UINT, wintypes.UINT, ctypes.c_void_p,
                       ctypes.c_void_p, wintypes.UINT], ctypes.c_int),
    (gdi32.CreateFontW, [ctypes.c_int] * 5 + [wintypes.DWORD] * 8 + [wintypes.LPCWSTR], wintypes.HFONT),
    (gdi32.GetTextExtentPoint32W, [wintypes.HDC, wintypes.LPCWSTR, ctypes.c_int, ctypes.POINTER(wintypes.SIZE)],
     wintypes.BOOL),
    (gdi32.GetTextMetricsW, [wintypes.HDC, ctypes.c_void_p], wintypes.BOOL),
]:
    function.argtypes = arguments
    function.restype = result


def text_of(hwnd, getter=None):
    buffer = ctypes.create_unicode_buffer(1024)
    (getter or user32.GetWindowTextW)(hwnd, buffer, len(buffer))
    return buffer.value


def class_of(hwnd):
    return text_of(hwnd, user32.GetClassNameW)


def top_windows(process):
    found = []

    @callback
    def visit(hwnd, _):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == process.pid and user32.IsWindowVisible(hwnd):
            found.append(hwnd)
        return True

    user32.EnumWindows(visit, 0)
    return found


def children(parent):
    found = []

    @callback
    def visit(hwnd, _):
        if user32.GetParent(hwnd) == parent:
            found.append(hwnd)
        return True

    user32.EnumChildWindows(parent, visit, 0)
    return found


def wait_for(process, predicate, seconds=6):
    deadline = monotonic() + seconds
    while monotonic() < deadline:
        value = predicate()
        if value:
            return value
        if process.poll() is not None:
            raise RuntimeError(f'notex exited: {process.returncode}')
        sleep(0.05)
    return None


def capture(hwnd, path):
    bounds = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(bounds))
    width, height = bounds.right - bounds.left, bounds.bottom - bounds.top
    if width <= 0 or height <= 0:
        return None
    screen = user32.GetDC(None)
    memory = gdi32.CreateCompatibleDC(screen)
    bitmap = gdi32.CreateCompatibleBitmap(screen, width, height)
    previous = gdi32.SelectObject(memory, bitmap)
    try:
        user32.PrintWindow(hwnd, memory, PW_RENDERFULLCONTENT)
        header = (ctypes.c_uint32 * 10)(40, width, (-height) & 0xFFFFFFFF, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
        pixels = ctypes.create_string_buffer(width * height * 4)
        gdi32.SelectObject(memory, previous)
        gdi32.GetDIBits(memory, bitmap, 0, height, pixels, header, 0)
        Image.frombuffer('RGB', (width, height), pixels, 'raw', 'BGRX', 0, 1).save(path)
    finally:
        gdi32.DeleteObject(bitmap)
        gdi32.DeleteDC(memory)
        user32.ReleaseDC(None, screen)
    return [width, height]


class Measure:
    """Text extents in the standard dialog font at the dialog's DPI."""

    def __init__(self, dpi):
        self.dc = gdi32.CreateCompatibleDC(None)
        self.font = gdi32.CreateFontW(-((9 * dpi + 36) // 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, 'Segoe UI')
        gdi32.SelectObject(self.dc, self.font)
        metrics = (ctypes.c_long * 20)()
        gdi32.GetTextMetricsW(self.dc, metrics)
        sample = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'
        # Dialog base units: average character width and font height.
        self.base_x = (self.width(sample) // 26 + 1) // 2
        self.base_y = metrics[0]

    def width(self, text):
        size = wintypes.SIZE()
        gdi32.GetTextExtentPoint32W(self.dc, text, len(text), ctypes.byref(size))
        return size.cx

    def close(self):
        gdi32.DeleteDC(self.dc)
        gdi32.DeleteObject(self.font)


def describe(dialog):
    dpi = user32.GetDpiForWindow(dialog) or 96
    measure = Measure(dpi)
    scale = lambda pixels: pixels * dpi / 96
    client = wintypes.RECT()
    user32.GetClientRect(dialog, ctypes.byref(client))
    to_x = lambda pixels: round(pixels * 4 / measure.base_x, 1)
    to_y = lambda pixels: round(pixels * 8 / measure.base_y, 1)
    controls, clipped = [], []
    for child in children(dialog):
        style = user32.GetWindowLongW(child, GWL_STYLE) & 0xFFFFFFFF
        if not style & WS_VISIBLE:
            continue
        rect = wintypes.RECT()
        user32.GetWindowRect(child, ctypes.byref(rect))
        user32.MapWindowPoints(None, dialog, ctypes.byref(rect), 2)
        kind, label = class_of(child), text_of(child)
        width, height = rect.right - rect.left, rect.bottom - rect.top
        role = kind.lower()
        if role == 'button':
            role = {0: 'push', 1: 'push', 2: 'check', 3: 'check', 4: 'radio', 5: 'check', 6: 'check',
                    7: 'group', 9: 'radio'}.get(style & 0xF, 'button')
        entry = {
            'id': user32.GetWindowLongW(child, GWL_ID) & 0xFFFF, 'role': role, 'text': label,
            'dlu': [to_x(rect.left), to_y(rect.top), to_x(width), to_y(height)],
            'px': [rect.left, rect.top, width, height],
        }
        controls.append(entry)
        plain = label.replace('&&', '\0').replace('&', '').replace('\0', '&')
        if not plain or role not in ('push', 'check', 'radio', 'static', 'group'):
            continue
        need = max(measure.width(line) for line in plain.splitlines() or [''])
        need += {'push': scale(12), 'check': scale(20), 'radio': scale(20), 'group': scale(12)}.get(role, 0)
        lines = max(1, int(height // max(1, measure.base_y))) if role == 'static' else 1
        if need > width * lines + 1:
            clipped.append({'id': entry['id'], 'role': role, 'text': label, 'needs_px': round(need),
                            'has_px': width * lines})
    measure.close()
    visible = [c for c in controls if c['px'][2] > 0]
    margins = None
    if visible:
        margins = {
            'left': min(c['dlu'][0] for c in visible), 'top': min(c['dlu'][1] for c in visible),
            'right': round(to_x(client.right) - max(c['dlu'][0] + c['dlu'][2] for c in visible), 1),
            'bottom': round(to_y(client.bottom) - max(c['dlu'][1] + c['dlu'][3] for c in visible), 1),
        }
    pushes = sorted({(c['dlu'][2], c['dlu'][3]) for c in controls if c['role'] == 'push'})
    return {
        'title': text_of(dialog), 'class': class_of(dialog), 'dpi': dpi,
        'client_dlu': [to_x(client.right), to_y(client.bottom)], 'margins_dlu': margins,
        'push_button_sizes_dlu': pushes, 'clipped': clipped, 'controls': controls,
    }


def run(executable, output, only=(), locale='', appearance=''):
    output.mkdir(parents=True, exist_ok=True)
    report = {}
    with TemporaryDirectory(prefix='notex-ui-capture-', ignore_cleanup_errors=True) as temp:
        directory = Path(temp)
        sample = directory / 'sample.txt'
        sample.write_text('notex dialog capture\nsecond line\n', encoding='utf-8')
        profile = directory / 'profile'
        profile.mkdir()
        if locale:
            (profile / 'locale.json').write_text(json.dumps(locale), encoding='utf-8')
        if appearance:
            (profile / 'editor-settings.json').write_text(json.dumps({'appearance': appearance}), encoding='utf-8')
        process = subprocess.Popen([str(executable), '--profile', str(directory / 'profile'),
                                    '--multi-instance', '--no-session', '--', str(sample)], cwd=directory)
        try:
            main = wait_for(process, lambda: next((w for w in top_windows(process) if class_of(w) == 'notex'), None),
                            seconds=20)
            if not main:
                raise RuntimeError('notex main window did not appear')
            sleep(1.0)
            user32.SetForegroundWindow(main)
            report['main'] = {'size_px': capture(main, output / 'main.png')}
            for name, steps in DIALOGS:
                if only and name not in only:
                    continue
                opened = []
                try:
                    for action, value in steps:
                        before = set(top_windows(process))
                        if action == 'command':
                            user32.PostMessageW(main, WM_COMMAND, value, 0)
                        elif action == 'tab':
                            # Selecting through focus notifies the dialog like a click on the tab.
                            sleep(1.0)
                            tabs = next(c for c in children(opened[-1]) if class_of(c) == 'SysTabControl32')
                            user32.PostMessageW(tabs, TCM_SETCURFOCUS, value, 0)
                            continue
                        else:
                            target = next((c for c in children(opened[-1])
                                           if user32.GetWindowLongW(c, GWL_ID) & 0xFFFF == value), None)
                            if not target:
                                raise RuntimeError(f'control {value} not found')
                            user32.PostMessageW(target, BM_CLICK, 0, 0)
                        dialog = wait_for(process, lambda: next(
                            (w for w in top_windows(process) if w not in before
                             and class_of(w) not in ('tooltips_class32', 'IME', 'MSCTFIME UI')), None))
                        if not dialog:
                            raise RuntimeError(f'no window after {action} {value}')
                        opened.append(dialog)
                    # The first paint of a themed dialog is not immediate.
                    sleep(1.2)
                    entry = describe(opened[-1])
                    entry['size_px'] = capture(opened[-1], output / f'{name}.png')
                    report[name] = entry
                except RuntimeError as error:
                    report[name] = {'error': str(error)}
                    if process.poll() is not None:
                        raise
                for dialog in reversed(opened):
                    user32.PostMessageW(dialog, WM_COMMAND, IDCANCEL, 0)
                    if not wait_for(process, lambda: not user32.IsWindowVisible(dialog), seconds=2):
                        user32.PostMessageW(dialog, WM_CLOSE, 0, 0)
                        wait_for(process, lambda: not user32.IsWindowVisible(dialog), seconds=2)
                sleep(0.15)
        finally:
            if process.poll() is None:
                process.kill()
            process.wait(timeout=10)
    (output / 'report.json').write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding='utf-8')
    for name, entry in report.items():
        if 'error' in entry:
            print(f'{name}: ERROR {entry["error"]}')
        elif 'margins_dlu' in entry:
            print(f'{name}: client {entry["client_dlu"]} margins {entry["margins_dlu"]} '
                  f'buttons {entry["push_button_sizes_dlu"]} clipped {len(entry["clipped"])}')
            for item in entry['clipped']:
                print(f'    clipped {item["role"]} {item["id"]} {item["text"]!r}: '
                      f'needs {item["needs_px"]}px, has {item["has_px"]}px')
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--only', default='', help='comma-separated dialog names to capture')
    parser.add_argument('--locale', default='', help='menu language id: english or korean')
    parser.add_argument('--appearance', default='', choices=('', 'light', 'dark', 'follow_windows'))
    arguments = parser.parse_args()
    run(arguments.executable.resolve(), arguments.output.resolve(), tuple(filter(None, arguments.only.split(','))),
        arguments.locale, arguments.appearance)
