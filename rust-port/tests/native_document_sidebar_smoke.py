"""Exercise the left document sidebar in an isolated Windows x64 profile."""

import argparse
import ctypes
from ctypes import wintypes
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import (
    NPPM_GETBUFFERIDFROMPOS, NPPM_GETCURRENTBUFFERID, SCI_GETDOCPOINTER, SCI_UNDO,
    WM_CHAR, WM_CLOSE, WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows,
)

WM_KEYDOWN = 0x0100
WM_LBUTTONDOWN = 0x0201
WM_LBUTTONUP = 0x0202
WM_MOUSEMOVE = 0x0200
WM_MOUSELEAVE = 0x02A3
WM_MBUTTONUP = 0x0208
LVM_GETITEMCOUNT = 0x1004
LVM_GETITEMRECT = 0x100E
SCI_SETSAVEPOINT = 2014
SCI_GOTOPOS = 2025
CLONE = 407
SHOW_SIDEBAR = 409
WORKSPACE = 411
FOCUS_SIDEBAR = 420
PIN = 124
FIRST_PROJECT_PANEL = 44081
NPPM_ACTIVATEDOC = 0x0400 + 1000 + 28

user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetWindowRect.restype = wintypes.BOOL
user32.GetDpiForWindow.argtypes = [wintypes.HWND]
user32.GetDpiForWindow.restype = wintypes.UINT
user32.GetDC.argtypes = [wintypes.HWND]
user32.GetDC.restype = wintypes.HDC
user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]
user32.UpdateWindow.argtypes = [wintypes.HWND]
user32.ClientToScreen.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
user32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
user32.SetThreadDpiAwarenessContext.argtypes = [ctypes.c_void_p]
user32.SetThreadDpiAwarenessContext.restype = ctypes.c_void_p
get_pixel = ctypes.WinDLL('gdi32').GetPixel
get_pixel.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
get_pixel.restype = wintypes.DWORD
kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.VirtualAllocEx.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD, wintypes.DWORD]
kernel32.VirtualAllocEx.restype = ctypes.c_void_p
kernel32.VirtualFreeEx.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD]
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.ReadProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p]
kernel32.WriteProcessMemory.argtypes = kernel32.ReadProcessMemory.argtypes


def bounds(window):
    rectangle = wintypes.RECT()
    assert user32.GetWindowRect(window, ctypes.byref(rectangle))
    return rectangle


def row_bounds(listing, row):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(listing, ctypes.byref(pid))
    process = kernel32.OpenProcess(0x0038, False, pid.value)
    assert process
    rectangle = wintypes.RECT()
    size = ctypes.sizeof(rectangle)
    memory = kernel32.VirtualAllocEx(process, None, size, 0x3000, 4)
    try:
        assert memory
        assert kernel32.WriteProcessMemory(process, memory, ctypes.byref(rectangle), size, None)
        assert send(listing, LVM_GETITEMRECT, row, memory)
        assert kernel32.ReadProcessMemory(process, memory, ctypes.byref(rectangle), size, None)
        return rectangle
    finally:
        if memory:
            kernel32.VirtualFreeEx(process, memory, 0, 0x8000)
        kernel32.CloseHandle(process)


def row_point(listing, row, x=50):
    area = row_bounds(listing, row)
    y = (area.top + area.bottom) // 2
    dpi = user32.GetDpiForWindow(listing)
    # The test process is not DPI-aware. Common-control rectangles are
    # returned in physical pixels while USER32 scales injected coordinates.
    return (round(y * 96 / dpi) << 16) | round(x * 96 / dpi)


def click_row(listing, row):
    at = row_point(listing, row)
    post(listing, WM_LBUTTONDOWN, 1, at)
    post(listing, WM_LBUTTONUP, 0, at)


def open_app(binary, directory, files=()):
    arguments = [binary, '--profile', directory / 'profile', '--multi-instance', '--', *files]
    process = subprocess.Popen(arguments, cwd=directory)
    window = wait_for(process, 'app window', lambda: windows(process, class_name='notex'))[0]
    editors = lambda: windows(process, parent=window, class_name='Scintilla')
    lists = lambda: sorted(
        windows(process, parent=window, title='Open Editors', class_name='SysListView32'),
        key=lambda hwnd: bounds(hwnd).top,
    )
    return process, window, editors, lists


def close_app(process, window):
    post(window, WM_CLOSE)
    assert process.wait(timeout=10) == 0


def row_appearance(listing, row):
    area = row_bounds(listing, row)
    dpi = user32.GetDpiForWindow(listing)
    scale = lambda pixels: (pixels * dpi + 48) // 96
    middle = (area.top + area.bottom) // 2
    dc = user32.GetDC(listing)
    assert dc
    try:
        background = get_pixel(dc, area.left + scale(8), middle)
        icons = []
        for slot in range(2):
            right = area.right - scale(10 + slot * 17)
            icons.append(any(get_pixel(dc, x, y) != background
                             for y in range(middle - scale(7), middle + scale(7))
                             for x in range(right - scale(14), right)))
        return background, *icons
    finally:
        user32.ReleaseDC(listing, dc)


def verify_hover(binary, appearance):
    with TemporaryDirectory(prefix=f'notex-sidebar-hover-{appearance}-') as temp:
        directory = Path(temp)
        profile = directory / 'profile'
        profile.mkdir()
        (profile / 'editor-settings.json').write_text(
            f'{{"appearance":"{appearance}"}}', encoding='utf-8')
        files = [directory / name for name in ('one.txt', 'two.txt', 'three.txt')]
        for index, file in enumerate(files):
            file.write_text(f'Document {index}\n', encoding='utf-8')
        process, window, editors, lists = open_app(binary, directory, files)
        original_pointer = wintypes.POINT()
        assert user32.GetCursorPos(ctypes.byref(original_pointer))
        try:
            listing, = wait_for(process, 'three hover test documents', lambda:
                                lists() if lists() and send(lists()[0], LVM_GETITEMCOUNT) == 3 else None)
            active = send(window, NPPM_GETCURRENTBUFFERID)
            identities = [send(window, NPPM_GETBUFFERIDFROMPOS, index, 0) for index in range(3)]
            sidebar = 0x202020 if appearance == 'dark' else 0xF2F4F4
            hover = 0x2B2A2A if appearance == 'dark' else 0xE8EBEB
            assert row_appearance(listing, 0) == (sidebar, False, False)

            def hover_row(index):
                previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
                assert previous
                try:
                    row = row_bounds(listing, index)
                    point = wintypes.POINT(row.left + 50, (row.top + row.bottom) // 2)
                    assert user32.ClientToScreen(listing, ctypes.byref(point))
                    assert user32.SetCursorPos(point.x, point.y)
                finally:
                    user32.SetThreadDpiAwarenessContext(previous)
                post(listing, WM_MOUSEMOVE, 0, row_point(listing, index))

            hover_row(0)
            wait_for(process, 'hover highlights the row and reveals pin and close', lambda:
                     row_appearance(listing, 0) == (hover, True, True))
            hover_row(1)
            wait_for(process, 'hover moves to the next row and clears the previous row', lambda:
                     row_appearance(listing, 1) == (hover, True, True)
                     and row_appearance(listing, 0) == (sidebar, False, False))
            send(listing, WM_MOUSELEAVE)
            user32.UpdateWindow(listing)
            wait_for(process, 'leaving the list clears hover actions', lambda:
                     row_appearance(listing, 1) == (sidebar, False, False))
            assert send(window, NPPM_GETCURRENTBUFFERID) == active

            def click_action(index, slot):
                hover_row(index)
                row = row_bounds(listing, index)
                dpi = user32.GetDpiForWindow(listing)
                at = row_point(listing, index, row.right - (17 + slot * 17) * dpi // 96)
                post(listing, WM_LBUTTONDOWN, 1, at)
                post(listing, WM_LBUTTONUP, 0, at)

            click_action(1, 1)
            wait_for(process, 'pin hovered inactive document', lambda:
                     send(window, NPPM_GETBUFFERIDFROMPOS, 0, 0) == identities[1])
            assert send(window, NPPM_GETCURRENTBUFFERID) == active
            close_index = next(index for index in range(3)
                               if send(window, NPPM_GETBUFFERIDFROMPOS, index, 0) == identities[0])
            click_action(close_index, 0)
            wait_for(process, 'close hovered inactive document', lambda:
                     send(listing, LVM_GETITEMCOUNT) == 2)
            assert send(window, NPPM_GETCURRENTBUFFERID) == active
            assert all(file.read_text(encoding='utf-8') == f'Document {index}\n'
                       for index, file in enumerate(files))
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
            user32.SetCursorPos(original_pointer.x, original_pointer.y)
    print(f'PASS {appearance} hover highlight, pin and close visibility, leave cleanup and inactive document actions')


def verify(binary):
    with TemporaryDirectory(prefix='notex-sidebar-') as temp:
        directory = Path(temp)
        program = directory / 'NoteX.exe'
        shutil.copyfile(binary, program)
        files = [directory / name for name in ('README.md', '코드.py', 'settings.json')]
        for index, file in enumerate(files, 1):
            file.write_bytes(f'before edit {index}\n'.encode())
        process, window, editors, lists = open_app(program, directory, files)
        try:
            listing, = wait_for(process, 'document rows', lambda: lists() if len(lists()) == 1 and send(lists()[0], LVM_GETITEMCOUNT) == 3 else None)
            editor, = editors()
            assert bounds(listing).right <= bounds(editor).left
            assert bounds(editor).top < bounds(listing).top < bounds(editor).bottom
            assert send(window, NPPM_ACTIVATEDOC, 0, 2)
            click_row(listing, 0)
            wait_for(process, 'activate first row', lambda: editor_bytes(editor) == files[0].read_bytes())
            send(window, WM_COMMAND, FOCUS_SIDEBAR)
            post(listing, WM_KEYDOWN, 0x28)
            wait_for(process, 'activate second row with Down', lambda: editor_bytes(editor) == files[1].read_bytes())
            post(listing, WM_KEYDOWN, 0x0D)
            send(window, WM_COMMAND, PIN)
            pinned = send(window, NPPM_GETCURRENTBUFFERID)
            assert send(window, NPPM_GETBUFFERIDFROMPOS, 0, 0) == pinned
            print('PASS left geometry, Korean filename, mouse and keyboard activation, pinning')

            first = row_point(listing, 1)
            last = row_point(listing, 2)
            moved = send(window, NPPM_GETBUFFERIDFROMPOS, 1, 0)
            post(listing, WM_LBUTTONDOWN, 1, first)
            post(listing, WM_MOUSEMOVE, 1, last)
            post(listing, WM_LBUTTONUP, 0, last)
            wait_for(process, 'vertical drag reorder', lambda: send(window, NPPM_GETBUFFERIDFROMPOS, 2, 0) == moved)
            print('PASS vertical drag reordering')

            click_row(listing, 0)
            wait_for(process, 'select pinned tab', lambda: send(window, NPPM_GETCURRENTBUFFERID) == pinned)
            send(window, WM_COMMAND, CLONE)
            rows = wait_for(process, 'two sidebar groups', lambda: lists() if len(lists()) == 2 else None)
            visible_editors = wait_for(process, 'two editors', lambda: editors() if len(editors()) == 2 else None)
            assert bounds(rows[0]).left == bounds(rows[1]).left
            # GetWindowRect virtualizes each boundary independently for this DPI-unaware test.
            assert abs(bounds(rows[0]).bottom - bounds(rows[1]).top) <= 1
            assert all(bounds(rows[1]).right <= bounds(item).left for item in visible_editors)
            first_editor, second_editor = visible_editors
            assert send(first_editor, SCI_GETDOCPOINTER) == send(second_editor, SCI_GETDOCPOINTER)
            send(second_editor, SCI_GOTOPOS, 0)
            send(second_editor, WM_CHAR, ord('X'))
            assert editor_bytes(first_editor) == editor_bytes(second_editor) == b'X' + files[1].read_bytes()
            send(first_editor, SCI_UNDO)
            assert editor_bytes(second_editor) == files[1].read_bytes()
            send(first_editor, SCI_SETSAVEPOINT)
            post(rows[1], WM_MBUTTONUP, 0, row_point(rows[1], 0))
            wait_for(process, 'close only second view', lambda: len(editors()) == 1 and len(lists()) == 1)
            assert send(rows[0], LVM_GETITEMCOUNT) == 3
            print('PASS shared split document, undo, and closing only the duplicate view')

            send(window, WM_COMMAND, WORKSPACE)
            tree, = wait_for(process, 'workspace tree', lambda: windows(process, parent=window, class_name='SysTreeView32'))
            assert bounds(rows[0]).bottom <= bounds(tree).top < bounds(editors()[0]).bottom
            assert bounds(rows[0]).left == bounds(tree).left
            send(window, WM_COMMAND, FIRST_PROJECT_PANEL)
            # The two panels are tabs of one group, which shows the project panel now.
            trees = wait_for(process, 'project tree in place of the workspace tree', lambda: [panel for panel in windows(process, parent=window, class_name='SysTreeView32') if panel != tree])
            assert len(windows(process, parent=window, class_name='SysTreeView32')) == 1
            assert all(bounds(rows[0]).bottom <= bounds(panel).top < bounds(editors()[0]).bottom for panel in trees)
            send(window, WM_COMMAND, SHOW_SIDEBAR)
            assert not lists()
            send(window, WM_COMMAND, SHOW_SIDEBAR)
            assert lists()
            send(window, WM_COMMAND, FIRST_PROJECT_PANEL)
            send(window, WM_COMMAND, WORKSPACE)
            print('PASS workspace, project panel and document rows coexist in the left sidebar')

            click_row(listing, 0)
            wait_for(process, 'select pinned tab for restart', lambda: send(window, NPPM_GETCURRENTBUFFERID) == pinned)
            send(window, WM_COMMAND, CLONE)
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()

        process, window, editors, lists = open_app(program, directory)
        try:
            wait_for(process, 'restored sidebar groups', lambda: len(lists()) == 2 and len(editors()) == 2)
            first_editor, second_editor = editors()
            assert send(first_editor, SCI_GETDOCPOINTER) == send(second_editor, SCI_GETDOCPOINTER)
            assert editor_bytes(first_editor) == files[1].read_bytes()
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
        print('PASS session restoration with a shared document')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    binary = parser.parse_args().executable.resolve(strict=True)
    for appearance in ('light', 'dark'):
        verify_hover(binary, appearance)
    verify(binary)
