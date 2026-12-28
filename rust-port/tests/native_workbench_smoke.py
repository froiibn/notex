"""Exercise Explorer file actions, the file picker, and split view on Windows x64."""

import argparse
import ctypes
from ctypes import wintypes
from pathlib import Path
from tempfile import TemporaryDirectory
from time import sleep

from native_app_smoke import NPPMSG, NPPM_GETCURRENTBUFFERID, SCI_GETDOCPOINTER, SCI_GETLENGTH, WM_CHAR, WM_CLOSE, WM_COMMAND, editor_bytes, post, send, user32, wait_for, window_callback, windows
from native_document_sidebar_smoke import LVM_GETITEMCOUNT, bounds, close_app, open_app, row_bounds, row_point

BM_CLICK = 0x00F5
WM_KEYDOWN = 0x0100
LB_GETCOUNT = 0x018B
LB_GETCURSEL = 0x0188
GET_STYLE_BACKGROUND = 2482
DEFAULT_STYLE = 32
WS_CAPTION = 0x00C00000
WM_LBUTTONDOWN = 0x0201
WM_LBUTTONUP = 0x0202
WM_RBUTTONDOWN = 0x0204
WM_RBUTTONUP = 0x0205
WM_MOUSEMOVE = 0x0200
QUICK_SWITCH = 44174
SCI_GETFIRSTVISIBLELINE = 2152
SCI_SETSCROLLWIDTH = 2274
SCI_GETXOFFSET = 2398
LVM_GETCOUNTPERPAGE = 0x1028
LVM_GETBKCOLOR = 0x1000
DWMWA_BORDER_COLOR = 34
DWMWA_COLOR_DEFAULT = 0xFFFFFFFF
WS_EX_DLGMODALFRAME = 0x0001
WS_BORDER = 0x00800000
WS_EX_CLIENTEDGE = 0x00000200
TTM_GETTOOLCOUNT = 1037
RDW_INVALIDATE = 0x0001
RDW_ERASE = 0x0004
RDW_ALLCHILDREN = 0x0080
RDW_UPDATENOW = 0x0100


class MonitorInfo(ctypes.Structure):
    _fields_ = [('size', wintypes.DWORD), ('monitor', wintypes.RECT),
                ('work', wintypes.RECT), ('flags', wintypes.DWORD)]

user32.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
user32.GetWindowLongW.restype = wintypes.LONG
user32.GetMenu.argtypes = [wintypes.HWND]
user32.GetMenu.restype = wintypes.HMENU
user32.IsZoomed.argtypes = [wintypes.HWND]
user32.IsZoomed.restype = wintypes.BOOL
user32.ScreenToClient.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.ScreenToClient.restype = wintypes.BOOL
user32.SetThreadDpiAwarenessContext.argtypes = [ctypes.c_void_p]
user32.SetThreadDpiAwarenessContext.restype = ctypes.c_void_p
user32.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
user32.MonitorFromWindow.restype = wintypes.HANDLE
user32.GetMonitorInfoW.argtypes = [wintypes.HANDLE, ctypes.POINTER(MonitorInfo)]
user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int,
                                ctypes.c_int, ctypes.c_int, wintypes.UINT]
user32.GetDC.argtypes = [wintypes.HWND]
user32.GetDC.restype = wintypes.HDC
user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]
user32.RedrawWindow.argtypes = [wintypes.HWND, ctypes.c_void_p, wintypes.HANDLE, wintypes.UINT]
user32.MapWindowPoints.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_void_p, wintypes.UINT]
user32.EnumThreadWindows.argtypes = [wintypes.DWORD, window_callback, wintypes.LPARAM]
get_pixel = ctypes.WinDLL('gdi32').GetPixel
get_pixel.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
get_pixel.restype = wintypes.DWORD
gdi = ctypes.WinDLL('gdi32')
gdi.CreateCompatibleDC.argtypes = [wintypes.HDC]
gdi.CreateCompatibleDC.restype = wintypes.HDC
gdi.CreateCompatibleBitmap.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
gdi.CreateCompatibleBitmap.restype = wintypes.HBITMAP
gdi.SelectObject.argtypes = [wintypes.HDC, wintypes.HANDLE]
gdi.SelectObject.restype = wintypes.HANDLE
gdi.BitBlt.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                       wintypes.HDC, ctypes.c_int, ctypes.c_int, wintypes.DWORD]
gdi.GetDIBits.argtypes = [wintypes.HDC, wintypes.HBITMAP, wintypes.UINT, wintypes.UINT, ctypes.c_void_p,
                          ctypes.c_void_p, wintypes.UINT]
gdi.DeleteObject.argtypes = [wintypes.HANDLE]
gdi.DeleteDC.argtypes = [wintypes.HDC]
dwm_get_attribute = ctypes.WinDLL('dwmapi').DwmGetWindowAttribute
dwm_get_attribute.argtypes = [wintypes.HWND, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD]
dwm_get_attribute.restype = wintypes.LONG


def button_for(process, window, title):
    button, = windows(process, parent=window, class_name='Button', title=title)
    return button


def verify_frame(process, window):
    assert user32.GetWindowLongW(window, -16) & WS_CAPTION == 0
    assert not user32.GetMenu(window)
    assert send(window, NPPMSG + 25, 1)  # NPPM_GETMENUHANDLE, NPPMAINMENU
    assert not windows(process, parent=window, class_name='ToolbarWindow32')
    assert not windows(process, parent=window, class_name='Button', title='Go to open file')
    assert max(tooltip_counts(window), default=0) >= 14
    maximize = button_for(process, window, 'Maximize or restore')
    wait_for(process, 'separator below the title buttons', lambda: title_separator_fits(process, window))
    post(maximize, BM_CLICK)
    wait_for(process, 'maximize from custom title bar', lambda: user32.IsZoomed(window))
    wait_for(process, 'maximized client fits the taskbar work area', lambda: fits_work_area(window))
    wait_for(process, 'separator below maximized title buttons', lambda: title_separator_fits(process, window))
    post(maximize, BM_CLICK)
    wait_for(process, 'restore from custom title bar', lambda: not user32.IsZoomed(window))


def title_separator_fits(process, window):
    buttons = [button_for(process, window, title) for title in (
        'Hide Tabs', 'File', 'Minimize', 'Maximize or restore', 'Close window',
    )]
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        client = wintypes.RECT()
        assert user32.GetClientRect(window, ctypes.byref(client))
        user32.MapWindowPoints(window, None, ctypes.byref(client), 2)
        bands = [rect for control in windows(process, parent=window, class_name='Static')
                 if (rect := bounds(control)).left == client.left
                 and rect.right == client.right and rect.top == client.top]
        return len(bands) == 1 and all(bounds(button).bottom == bands[0].bottom - 1 for button in buttons)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def verify_menu_hover(process, window, headings, popups):
    """An open menu follows the pointer to the other headings."""
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    pointer = wintypes.POINT()
    assert user32.GetCursorPos(ctypes.byref(pointer))
    place = lambda order: user32.SetWindowPos(window, wintypes.HWND(order), 0, 0, 0, 0, 0x0013)

    def rest_on(heading):
        area = bounds(heading)
        assert user32.SetCursorPos((area.left + area.right) // 2, (area.top + area.bottom) // 2)

    def below(heading):
        shown = popups()
        area = wintypes.RECT()
        # The menu that was found can close before its place is read.
        return (len(shown) == 1 and user32.GetWindowRect(shown[0], ctypes.byref(area))
                and abs(area.left - bounds(heading).left) < 8 and shown)

    try:
        assert place(-1)  # topmost: the pointer has to reach this window
        rest_on(headings[2])
        sleep(0.2)
        assert not popups(), 'a closed menu opened without a click'
        post(headings[0], BM_CLICK)
        wait_for(process, 'File menu opens', lambda: below(headings[0]))
        sleep(0.3)
        assert below(headings[0]), 'a resting pointer moved the menu'
        for heading in (*headings[1:], headings[0]):
            rest_on(heading)
            menu, = wait_for(process, 'the open menu follows the pointer', lambda: below(heading))
        area = bounds(menu)
        assert user32.SetCursorPos((area.left + area.right) // 2, area.top + 40)
        sleep(0.2)
        assert below(headings[0]), 'a pointer inside the menu moved it'
        post(menu, WM_KEYDOWN, 0x1B)
        wait_for(process, 'Escape closes the menu that followed the pointer', lambda: not popups())
    finally:
        place(-2)
        user32.SetCursorPos(pointer.x, pointer.y)
        user32.SetThreadDpiAwarenessContext(previous)


def verify_title_menus(process, window, lists):
    toggle = button_for(process, window, 'Hide Tabs')
    headings = [button_for(process, window, title) for title in ('File', 'Edit', 'Search', 'View')]
    row = [toggle, *headings, button_for(process, window, 'Minimize')]
    def aligned():
        previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
        assert previous
        try:
            areas = [bounds(button) for button in row]
            return all(left.right <= right.left and left.top == right.top
                       for left, right in zip(areas, areas[1:]))
        finally:
            user32.SetThreadDpiAwarenessContext(previous)

    wait_for(process, 'top-left toggle, menus and captions are in order', aligned)
    assert not windows(process, parent=window, class_name='Button', title='Application menu')

    buffer_id = wait_for(process, 'current document before hiding tabs', lambda:
                         send(window, NPPM_GETCURRENTBUFFERID))
    post(toggle, BM_CLICK)
    wait_for(process, 'top-left button hides Open Editors', lambda: not lists())
    assert send(window, NPPMSG + 52)
    assert button_for(process, window, 'Show Tabs') == toggle
    post(toggle, BM_CLICK)
    wait_for(process, 'top-left button restores Open Editors', lists)
    assert not send(window, NPPMSG + 52)
    wait_for(process, 'same document after restoring tabs', lambda:
             send(window, NPPM_GETCURRENTBUFFERID) == buffer_id)

    def popups():
        return windows(process, class_name='#32768')

    post(headings[0], BM_CLICK)
    menu, = wait_for(process, 'File menu from the title bar', popups)
    post(menu, WM_KEYDOWN, 0x1B)
    wait_for(process, 'close the File menu', lambda: not popups())
    verify_menu_hover(process, window, headings, popups)

    frame = bounds(window)
    width, height = frame.right - frame.left, frame.bottom - frame.top
    size_flags = 0x0016  # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    assert user32.SetWindowPos(window, None, 0, 0, min(width, 365), height, size_flags)
    try:
        more, = wait_for(process, 'overflow button at narrow window width', lambda:
                         windows(process, parent=window, class_name='Button', title='More Menus'))
        assert bounds(more).right <= bounds(button_for(process, window, 'Minimize')).left
        assert not windows(process, parent=window, class_name='Button', title='Help')
        post(more, BM_CLICK)
        menu, = wait_for(process, 'overflow menu opens', popups)
        post(menu, WM_KEYDOWN, 0x1B)
        wait_for(process, 'close the overflow menu', lambda: not popups())
    finally:
        assert user32.SetWindowPos(window, None, 0, 0, width, height, size_flags)


def verify_sidebar_actions(process, window):
    replace = button_for(process, window, 'Find')
    compare = button_for(process, window, 'Compare Files')
    split = button_for(process, window, 'Show document in both editors')
    macros = button_for(process, window, 'Macros')
    manage = button_for(process, window, 'Manage')
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        rows = [bounds(button) for button in (replace, compare, split, macros, manage)]
        assert all(first.bottom <= second.top and first.left == second.left
                   for first, second in zip(rows, rows[1:]))
    finally:
        user32.SetThreadDpiAwarenessContext(previous)
    post(replace, BM_CLICK)
    dialog, = wait_for(process, 'Find and Replace opens from the sidebar', lambda:
                       windows(process, class_name='#32770', title='Find and Replace'))
    assert not windows(process, parent=window, class_name='Button', title='Find and Replace')
    assert not windows(process, parent=window, class_name='Button', title='Search in files')
    post(dialog, WM_CLOSE)
    wait_for(process, 'close Find and Replace', lambda: not user32.IsWindowVisible(dialog))

    def popups():
        return windows(process, class_name='#32768')

    for button, title in ((compare, 'Compare Files'), (macros, 'Macros')):
        post(button, BM_CLICK)
        popup, = wait_for(process, f'{title} popup from the sidebar', popups)
        post(popup, WM_KEYDOWN, 0x1B)
        wait_for(process, f'close {title} popup', lambda: not popups())

    frame = bounds(window)
    width, height = frame.right - frame.left, frame.bottom - frame.top
    size_flags = 0x0016  # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    assert user32.SetWindowPos(window, None, 0, 0, width, min(height, 265), size_flags)
    try:
        more, = wait_for(process, 'action overflow in shorter window', lambda:
                         windows(process, parent=window, class_name='Button', title='More Sidebar Actions'))
        assert not user32.IsWindowVisible(macros)
        assert user32.IsWindowVisible(manage) and bounds(more).bottom <= bounds(manage).top
        post(more, BM_CLICK)
        popup, = wait_for(process, 'hidden sidebar actions are accessible', popups)
        post(popup, WM_KEYDOWN, 0x1B)
        wait_for(process, 'close sidebar overflow', lambda: not popups())
    finally:
        assert user32.SetWindowPos(window, None, 0, 0, width, height, size_flags)
    wait_for(process, 'icons return after restoring window height', lambda: user32.IsWindowVisible(macros))


def control_pixels(control):
    client = wintypes.RECT()
    assert user32.GetClientRect(control, ctypes.byref(client))
    width, height = client.right, client.bottom
    if not width or not height:
        return b''
    dc = user32.GetDC(control)
    assert dc
    memory = gdi.CreateCompatibleDC(dc)
    bitmap = gdi.CreateCompatibleBitmap(dc, width, height)
    previous = gdi.SelectObject(memory, bitmap)
    try:
        assert gdi.BitBlt(memory, 0, 0, width, height, dc, 0, 0, 0xCC0020)
        gdi.SelectObject(memory, previous)
        header = (ctypes.c_uint32 * 10)(40, width, (-height) & 0xFFFFFFFF, 1 | (32 << 16))
        pixels = ctypes.create_string_buffer(width * height * 4)
        assert gdi.GetDIBits(memory, bitmap, 0, height, pixels, header, 0) == height
        return pixels.raw
    finally:
        gdi.DeleteObject(bitmap)
        gdi.DeleteDC(memory)
        user32.ReleaseDC(control, dc)


def verify_external_resize(process, window):
    """A synchronous SetWindowPos from this process must leave no control with old pixels."""
    def snapshot():
        # The caret blinks in the editor, which does not depend on its parent for drawing.
        editors = windows(process, parent=window, class_name='Scintilla')
        return {control: control_pixels(control) for control in windows(process, parent=window)
                if control not in editors}

    def settled():
        def unchanged():
            before = snapshot()
            sleep(0.15)
            return before if before == snapshot() else None
        return wait_for(process, 'painting to finish', unchanged)

    def name(control):
        text = ctypes.create_unicode_buffer(80)
        user32.GetClassNameW(control, text, len(text))
        class_name = text.value
        user32.GetWindowTextW(control, text, len(text))
        return f'{class_name} {text.value!r}'

    frame = bounds(window)
    original = frame.right - frame.left, frame.bottom - frame.top
    size_flags = 0x0016  # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        for width, height in ((820, 900), (1500, 900), (1100, 500), (1100, 900)):
            assert user32.SetWindowPos(window, None, 0, 0, width, height, size_flags)
            shown = settled()
            assert user32.RedrawWindow(window, None, None,
                                       RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW)
            redrawn = settled()
            stale = [name(control) for control in redrawn if shown.get(control) != redrawn[control]]
            assert not stale, f'old pixels after a resize to {width}x{height}: {stale}'
    finally:
        user32.SetThreadDpiAwarenessContext(previous)
        assert user32.SetWindowPos(window, None, 0, 0, *original, size_flags)


def fits_work_area(window):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        info = MonitorInfo(size=ctypes.sizeof(MonitorInfo))
        monitor = user32.MonitorFromWindow(window, 2)  # MONITOR_DEFAULTTONEAREST
        assert user32.GetMonitorInfoW(monitor, ctypes.byref(info))
        client = wintypes.RECT()
        assert user32.GetClientRect(window, ctypes.byref(client))
        user32.MapWindowPoints(window, None, ctypes.byref(client), 2)
        visible = wintypes.RECT()
        assert dwm_get_attribute(window, 9, ctypes.byref(visible), ctypes.sizeof(visible)) == 0
        return bytes(client) == bytes(info.work) and bytes(visible) == bytes(info.work)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def tooltip_counts(window):
    counts = []

    @window_callback
    def visit(handle, _):
        name = ctypes.create_unicode_buffer(40)
        user32.GetClassNameW(handle, name, len(name))
        if name.value == 'tooltips_class32':
            counts.append(send(handle, TTM_GETTOOLCOUNT))
        return True

    user32.EnumThreadWindows(user32.GetWindowThreadProcessId(window, None), visit, 0)
    return counts


def verify_scrollbars(process, window, editor):
    send(editor, SCI_SETSCROLLWIDTH, 3000)
    for title, position, vertical in [
        ('Vertical editor scroll', SCI_GETFIRSTVISIBLELINE, True),
        ('Horizontal editor scroll', SCI_GETXOFFSET, False),
    ]:
        scrollbar, = windows(process, parent=window, class_name='Static', title=title)
        area = bounds(scrollbar)
        width, height = area.right - area.left, area.bottom - area.top
        x, y = (width // 2, height - 3) if vertical else (width - 3, height // 2)
        point = x | (y << 16)
        initial = send(editor, position)
        post(scrollbar, WM_LBUTTONDOWN, 1, point)
        post(scrollbar, WM_LBUTTONUP, 0, point)
        wait_for(process, title, lambda: send(editor, position) > initial)


def verify_file_actions(process, window, editor, lists):
    create = button_for(process, window, 'New File')
    open_file = button_for(process, window, 'Open File…')
    recent = button_for(process, window, 'Recent Files')
    listing, = lists()
    assert bounds(create).bottom <= bounds(open_file).top
    assert bounds(open_file).bottom <= bounds(recent).top
    assert bounds(recent).bottom <= bounds(listing).top
    assert bounds(create).right <= bounds(editor).left
    wait_for(process, 'uniform right edge below the Open Editors rows', lambda: sidebar_background_fits(listing))
    verify_sidebar_drag(process, window, listing, [create, open_file, recent])
    verify_sidebar_context(process, listing, create)

    workspace = button_for(process, window, 'Folder as Workspace')
    post(workspace, BM_CLICK)
    wait_for(process, 'workspace tree shown', lambda: windows(process, parent=window, class_name='SysTreeView32'))
    assert send(listing, LVM_GETCOUNTPERPAGE) >= 4
    post(workspace, BM_CLICK)
    wait_for(process, 'workspace tree hidden', lambda: not windows(process, parent=window, class_name='SysTreeView32'))

    post(open_file, BM_CLICK)
    picker = wait_for(process, 'Windows file chooser', lambda: windows(process, class_name='#32770'))[0]
    post(picker, WM_CLOSE)
    wait_for(process, 'file chooser closed', lambda: not windows(process, class_name='#32770'))


def sidebar_background_fits(listing):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        client = wintypes.RECT()
        assert user32.GetClientRect(listing, ctypes.byref(client))
        last_row = row_bounds(listing, send(listing, LVM_GETITEMCOUNT) - 1)
        assert last_row.bottom + 4 < client.bottom - 8
        background = send(listing, LVM_GETBKCOLOR)
        dc = user32.GetDC(listing)
        assert dc
        try:
            return all(get_pixel(dc, x, y) == background
                       for y in (last_row.bottom + 4, client.bottom - 8)
                       for x in range(client.right - 4, client.right))
        finally:
            user32.ReleaseDC(listing, dc)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def client_pixel(control, position):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        dc = user32.GetDC(control)
        assert dc
        try:
            return get_pixel(dc, *position())
        finally:
            user32.ReleaseDC(control, dc)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def row_background(listing, index):
    def position():
        row = row_bounds(listing, index)
        return row.right * 3 // 4, (row.top + row.bottom) // 2

    return client_pixel(listing, position)


def button_background(button):
    def position():
        client = wintypes.RECT()
        assert user32.GetClientRect(button, ctypes.byref(client))
        return client.right * 4 // 5, client.bottom // 2

    return client_pixel(button, position)


def verify_sidebar_drag(process, window, listing, actions):
    initial = bounds(listing)
    point = wintypes.POINT(initial.right + 1, initial.bottom - 20)
    assert user32.ScreenToClient(window, ctypes.byref(point))
    selected = send(listing, LVM_GETITEMCOUNT) - 1
    color = row_background(listing, selected)
    assert color not in (send(listing, LVM_GETBKCOLOR), 0xFFFFFFFF)
    action_colors = [button_background(button) for button in actions]
    post(window, WM_LBUTTONDOWN, 1, point.x | (point.y << 16))
    post(window, WM_MOUSEMOVE, 1, (point.x + 40) | (point.y << 16))
    wait_for(process, 'Open Editors grows before release', lambda: bounds(listing).right > initial.right + 20)
    wait_for(process, 'selected row repainted at wider width', lambda: row_background(listing, selected) == color)
    assert [button_background(button) for button in actions] == action_colors
    post(window, WM_KEYDOWN, 0x1B)
    wait_for(process, 'Escape restores Open Editors width', lambda: bounds(listing).right == initial.right)


def verify_sidebar_context(process, listing, create):
    count = send(listing, LVM_GETITEMCOUNT)
    color = row_background(listing, count - 1)
    action_color = button_background(create)
    dpi = user32.GetDpiForWindow(listing)
    point = row_point(listing, 0, row_bounds(listing, 0).right - dpi // 8)
    post(listing, WM_RBUTTONDOWN, 2, point)
    post(listing, WM_RBUTTONUP, 0, point)
    menu, = wait_for(process, 'Open Editors context menu', lambda: windows(process, class_name='#32768'))
    for control in (listing, create):
        assert user32.RedrawWindow(control, None, None, RDW_INVALIDATE | RDW_ERASE)
    wait_for(process, 'rows stay painted while the menu is open', lambda: row_background(listing, 0) == color)
    assert button_background(create) == action_color
    post(menu, WM_KEYDOWN, 0x1B)
    wait_for(process, 'close Open Editors context menu', lambda: not user32.IsWindowVisible(menu))
    assert send(listing, LVM_GETITEMCOUNT) == count


def verify_dialog_frames(process, window, dark):
    for command, title in [(310, 'Find and Replace'), (316, 'Find in Files'), (48011, 'Preferences')]:
        post(window, WM_COMMAND, command)
        dialog = wait_for(process, title, lambda: windows(process, class_name='#32770', title=title))[0]
        border = wintypes.DWORD()
        status = dwm_get_attribute(dialog, DWMWA_BORDER_COLOR, ctypes.byref(border), ctypes.sizeof(border))
        if status == 0:  # Explicit frame colors are available on Windows 11.
            assert border.value == (0x303030 if dark else DWMWA_COLOR_DEFAULT), (title, hex(border.value))
        if title == 'Preferences':
            edit = user32.GetDlgItem(dialog, 1201)  # Tab width
            border_style = user32.GetWindowLongW(edit, -16) & WS_BORDER
            client_edge = user32.GetWindowLongW(edit, -20) & WS_EX_CLIENTEDGE
            assert border_style or client_edge
        post(dialog, WM_CLOSE)
        wait_for(process, f'close {title}', lambda: not user32.IsWindowVisible(dialog))


def verify_split_drag(process, window, first, second):
    left, right = sorted((bounds(first), bounds(second)), key=lambda pane: pane.left)
    assert right.left > left.right
    # The left editor's standalone scrollbar and the edge of the right one take the rest of this gap.
    point = wintypes.POINT(right.left - 5, left.top + 40)
    assert user32.ScreenToClient(window, ctypes.byref(point))

    def drag(message, offset, buttons=1):
        post(window, message, buttons, ((point.x + offset) & 0xFFFF) | (point.y << 16))

    def boundary():
        return min(bounds(pane).right for pane in (first, second))

    drag(WM_LBUTTONDOWN, 0)
    drag(WM_MOUSEMOVE, 28)
    wait_for(process, 'editors resize before release', lambda: boundary() > left.right + 15)
    first_resize = boundary()
    drag(WM_MOUSEMOVE, 52)
    wait_for(process, 'editors keep following pointer', lambda: boundary() > first_resize + 15)
    final = boundary()
    assert not windows(process, class_name='notex.ResizeGuide')
    drag(WM_LBUTTONUP, 52, buttons=0)
    assert send(first, SCI_GETDOCPOINTER) == send(second, SCI_GETDOCPOINTER)
    assert boundary() == final


def verify(executable, dark):
    with TemporaryDirectory(prefix='notex-workbench-') as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        appearance = 'dark' if dark else 'light'
        (profile / 'editor-settings.json').write_text(f'{{"appearance":"{appearance}"}}', encoding='utf-8')
        files = [root / name for name in ('README.md', 'alpha.rs', 'alphabet.json', '설정.toml')]
        for index, file in enumerate(files):
            file.write_bytes(f'Buffer {index}\n'.encode())
        files[-1].write_bytes((b'editor_scroll = "' + b'x' * 400 + b'"\n') * 160)
        process, window, editors, lists = open_app(executable, root, files)
        try:
            editor, = editors()
            expected_background = 0x1E1E1E if dark else 0xFFFFFF
            assert send(editor, GET_STYLE_BACKGROUND, DEFAULT_STYLE) == expected_background
            verify_frame(process, window)
            wait_for(process, 'large file loaded', lambda: send(editor, SCI_GETLENGTH) == files[-1].stat().st_size)
            verify_scrollbars(process, window, editor)
            print(f'PASS {appearance} custom caption, plug-in menu handle and editor scrollbars')
            verify_file_actions(process, window, editor, lists)
            verify_title_menus(process, window, lists)
            verify_sidebar_actions(process, window)
            print(f'PASS {appearance} sidebar actions and overflow')
            verify_external_resize(process, window)
            print(f'PASS {appearance} no old pixels after a resize by another process')
            verify_dialog_frames(process, window, dark)
            post(window, WM_COMMAND, QUICK_SWITCH)

            def picker_controls(class_name):
                dialogs = windows(process, class_name='#32770', title='Go to open file')
                if not dialogs:
                    dialogs = windows(process, parent=window, class_name='#32770', title='Go to open file')
                if dialogs:
                    assert user32.GetWindowLongW(dialogs[0], -20) & WS_EX_DLGMODALFRAME == 0
                return windows(process, parent=dialogs[0], class_name=class_name) if dialogs else []

            def controls():
                found = picker_controls('Edit')
                rows = picker_controls('ListBox')
                return (found[0], rows[0]) if len(found) == 1 and len(rows) == 1 else None
            field, listing = wait_for(process, 'open file picker controls', controls)
            assert send(listing, LB_GETCOUNT) == 4
            for char in 'ALPHA':
                post(field, WM_CHAR, ord(char))
            wait_for(process, 'two case-insensitive matches', lambda: send(listing, LB_GETCOUNT) == 2)
            post(field, WM_KEYDOWN, 0x28)
            wait_for(process, 'select second result', lambda: send(listing, LB_GETCURSEL) == 1)
            post(field, WM_KEYDOWN, 0x0D)
            wait_for(process, 'activate second result', lambda: editor_bytes(editor) == files[2].read_bytes())
            assert not controls()

            post(window, WM_COMMAND, QUICK_SWITCH)
            field, listing = wait_for(process, 'reopened file picker', controls)
            for char in '없는 파일':
                post(field, WM_CHAR, ord(char))
            wait_for(process, 'hide list with no matches', lambda: not picker_controls('ListBox'))
            post(field, WM_KEYDOWN, 0x1B)
            wait_for(process, 'dismiss picker', lambda: not picker_controls('Edit'))
            assert editor_bytes(editor) == files[2].read_bytes()
            print(f'PASS {"dark" if dark else "light"} workbench palette, filter, Down, Enter and Escape')

            action, = windows(process, parent=window, class_name='Button', title='Show document in both editors')
            post(action, BM_CLICK)
            first, second = wait_for(process, 'split view from sidebar', lambda: editors() if len(editors()) == 2 else None)
            assert bounds(action).right <= min(bounds(pane).left for pane in (first, second))
            assert send(first, SCI_GETDOCPOINTER) == send(second, SCI_GETDOCPOINTER)
            assert editor_bytes(first) == files[2].read_bytes()
            verify_split_drag(process, window, first, second)
            print(f'PASS {"dark" if dark else "light"} sidebar action creates a shared split view')
            post(button_for(process, window, 'New File'), BM_CLICK)
            wait_for(process, 'blank document from Explorer', lambda:
                     sorted(send(item, SCI_GETLENGTH) for item in editors()) == [0, files[2].stat().st_size])
            assert any(editor_bytes(item) == files[2].read_bytes() for item in editors())
            print(f'PASS {appearance} Explorer actions, file chooser and new document in a split view')
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    executable = parser.parse_args().executable.resolve(strict=True)
    for dark in (False, True):
        verify(executable, dark)
