"""Exercise the live Markdown preview and relative image loading on Windows x64."""

import argparse
import ctypes
from ctypes import wintypes
import json
import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import SCI_SETSEL, SCI_UNDO, WM_CHAR, WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows
from native_document_sidebar_smoke import WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, bounds, click_row, close_app, open_app


PREVIEW = 44183
FUNCTION_LIST = 408
SCI_GOTOPOS = 2025
WM_GETTEXT = 0x000D
OPEN_PREVIEW = 'Open Markdown Preview'
CLOSE_PREVIEW = 'Close Markdown Preview'


class BitmapHeader(ctypes.Structure):
    _fields_ = [
        ('size', wintypes.DWORD), ('width', wintypes.LONG), ('height', wintypes.LONG),
        ('planes', wintypes.WORD), ('depth', wintypes.WORD), ('compression', wintypes.DWORD),
        ('size_image', wintypes.DWORD), ('x_density', wintypes.LONG), ('y_density', wintypes.LONG),
        ('colors', wintypes.DWORD), ('important_colors', wintypes.DWORD),
    ]


gdi = ctypes.WinDLL('gdi32')
user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetDC.argtypes = [wintypes.HWND]
user32.GetDC.restype = wintypes.HDC
user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]
user32.SetThreadDpiAwarenessContext.argtypes = [ctypes.c_void_p]
user32.SetThreadDpiAwarenessContext.restype = ctypes.c_void_p
user32.ScreenToClient.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.ScreenToClient.restype = wintypes.BOOL
gdi.CreateCompatibleDC.argtypes = [wintypes.HDC]
gdi.CreateCompatibleDC.restype = wintypes.HDC
gdi.CreateDIBSection.argtypes = [wintypes.HDC, ctypes.POINTER(BitmapHeader), wintypes.UINT,
                                ctypes.POINTER(ctypes.c_void_p), wintypes.HANDLE, wintypes.DWORD]
gdi.CreateDIBSection.restype = wintypes.HBITMAP
gdi.SelectObject.argtypes = [wintypes.HDC, wintypes.HANDLE]
gdi.SelectObject.restype = wintypes.HANDLE
gdi.BitBlt.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                      wintypes.HDC, ctypes.c_int, ctypes.c_int, wintypes.DWORD]
gdi.DeleteObject.argtypes = [wintypes.HANDLE]
gdi.DeleteDC.argtypes = [wintypes.HDC]


def fixture_png():
    def chunk(name, contents):
        return struct.pack('>I', len(contents)) + name + contents + struct.pack('>I', zlib.crc32(name + contents))

    pixels = (b'\0' + b'\xff\x00\x80' * 64) * 32
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 64, 32, 8, 2, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b''))


def rendered_text(window):
    text = ctypes.create_unicode_buffer(2048)
    send(window, WM_GETTEXT, len(text), ctypes.addressof(text))
    return text.value


def click_button(window):
    rect = bounds(window)
    x = (rect.right - rect.left) // 2
    y = (rect.bottom - rect.top) // 2
    position = (y << 16) | x
    post(window, WM_LBUTTONDOWN, 1, position)
    post(window, WM_LBUTTONUP, 0, position)


def preview_header_aligned(editor, preview, path, button):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        source, markdown, header, action = map(bounds, (editor, preview, path, button))
        # The title of the panel is between the file action row and the text.
        title = 48 * user32.GetDpiForWindow(preview) // 96
        return (header.top < action.top < action.bottom <= header.bottom <= markdown.top <= header.bottom + title
                and source.top >= header.bottom
                and source.right < markdown.left <= action.left < action.right <= markdown.right
                and markdown.right == header.right)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def verify_docked_preview(process, window, editor, preview, path, button, profile):
    def outlines():
        return windows(process, parent=window, class_name='SysTreeView32', title='Function List')

    def separate_columns():
        shown = outlines()
        if not shown:
            return False
        previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
        assert previous
        try:
            document, markdown, functions = map(bounds, (editor, preview, shown[0]))
        finally:
            user32.SetThreadDpiAwarenessContext(previous)
        return (document.right < markdown.left < markdown.right < functions.left
                and markdown.top <= functions.top < functions.bottom == markdown.bottom
                and preview_header_aligned(editor, preview, path, button))

    def drag_left_edge(control, description):
        start = bounds(control)
        point = wintypes.POINT(start.left - 2, start.top + 50)
        assert user32.ScreenToClient(window, ctypes.byref(point))
        post(window, WM_LBUTTONDOWN, 1, (point.y << 16) | point.x)
        destination = (point.y << 16) | (point.x + 24)
        post(window, WM_MOUSEMOVE, 1, destination)
        wait_for(process, description, lambda: bounds(control).left > start.left + 12)
        post(window, WM_LBUTTONUP, 0, destination)

    preview_area = bounds(preview)
    post(window, WM_COMMAND, FUNCTION_LIST)
    wait_for(process, 'preview and Function List occupy separate columns', separate_columns)
    assert bounds(preview).top == preview_area.top and bounds(preview).bottom == preview_area.bottom

    outline, = outlines()
    outline_left = bounds(outline).left
    drag_left_edge(preview, 'preview resizes before the mouse is released')
    assert bounds(outline).left == outline_left
    widths_path = profile / 'panel-widths.json'
    wait_for(process, 'preview width is saved', widths_path.is_file)
    markdown_width = json.loads(widths_path.read_text(encoding='utf-8'))['markdown']
    drag_left_edge(outline, 'Function List resizes before the mouse is released')
    outline_left = bounds(outline).left
    wait_for(process, 'both panel widths are saved independently', lambda:
             (widths := json.loads(widths_path.read_text(encoding='utf-8')))['right'] is not None
             and widths['markdown'] == markdown_width)
    assert separate_columns()

    click_button(button)
    wait_for(process, 'closing preview leaves Function List open', lambda:
             not user32.IsWindowVisible(preview) and outlines() == [outline])
    assert bounds(outline).left == outline_left
    click_button(button)
    preview, = wait_for(process, 'reopen Markdown preview with Function List open', lambda:
                         windows(process, parent=window, class_name='RICHEDIT50W'))
    wait_for(process, 'opening Function List first gives the same column layout', separate_columns)
    wait_for(process, 'live Markdown survives reopening', lambda: 'Live Preview heading' in rendered_text(preview))
    post(window, WM_COMMAND, FUNCTION_LIST)
    wait_for(process, 'closing Function List leaves preview open', lambda:
             not outlines() and user32.IsWindowVisible(preview) and bounds(preview).right > outline_left)
    return preview


def image_pixels(window):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    dc = user32.GetDC(window)
    buffer = gdi.CreateCompatibleDC(dc)
    bitmap = None
    try:
        area = wintypes.RECT()
        assert user32.GetClientRect(window, ctypes.byref(area))
        width, height = area.right, area.bottom
        header = BitmapHeader(size=ctypes.sizeof(BitmapHeader), width=width, height=-height, planes=1, depth=32)
        pixels = ctypes.c_void_p()
        bitmap = gdi.CreateDIBSection(buffer, ctypes.byref(header), 0, ctypes.byref(pixels), None, 0)
        assert bitmap
        previous_bitmap = gdi.SelectObject(buffer, bitmap)
        try:
            assert gdi.BitBlt(buffer, 0, 0, width, height, dc, 0, 0, 0xCC0020)
            gdi.GdiFlush()
            content = ctypes.string_at(pixels, width * height * 4)
            # Match the PNG fixture's color in the native control's actual pixels.
            return sum(content[offset:offset + 3] == b'\x80\x00\xff' for offset in range(0, len(content), 4))
        finally:
            gdi.SelectObject(buffer, previous_bitmap)
    finally:
        if bitmap:
            gdi.DeleteObject(bitmap)
        gdi.DeleteDC(buffer)
        user32.ReleaseDC(window, dc)
        user32.SetThreadDpiAwarenessContext(previous)


def verify(exe, appearance):
    with TemporaryDirectory(prefix='notex-markdown-') as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        (profile / 'editor-settings.json').write_text(f'{{"appearance":"{appearance}"}}', encoding='utf-8')
        source = root / ('preview.md' if appearance == 'light' else 'preview.MD')
        plain = root / 'plain.txt'
        plain.write_text('Other file\n', encoding='utf-8')
        (root / 'sample image.png').write_bytes(fixture_png())
        original = b'# Preview heading\n\n| Column | Value |\n| --- | --- |\n| Row | 42 |\n\n![Pink image](sample%20image.png)\n'
        source.write_bytes(original)
        process, window, editors, lists = open_app(exe, root, [plain, source])
        try:
            editor, = editors()
            wait_for(process, 'open the Markdown file', lambda: editor_bytes(editor) == original)
            previews = lambda: windows(process, parent=window, class_name='RICHEDIT50W')
            buttons = lambda title: windows(process, parent=window, class_name='Button', title=title)
            assert not previews()
            button, = wait_for(process, 'Markdown button on the file path bar', lambda: buttons(OPEN_PREVIEW))
            rail_button, = wait_for(process, 'Markdown action on the left sidebar', lambda: buttons('Markdown Preview'))
            path, = wait_for(process, 'Markdown path text', lambda:
                             windows(process, parent=window, class_name='Static', title=f'{root.name}  /  {source.name}'))
            split, = buttons('Show document in both editors')
            # Compare physical pixels so DPI virtualization cannot round away the one-pixel inset.
            previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
            assert previous
            try:
                path_area, button_area = bounds(path), bounds(button)
                original_button_area = (button_area.left, button_area.top, button_area.right, button_area.bottom)
                assert bounds(rail_button).right <= path_area.left
                assert bounds(split).right <= path_area.left < button_area.left < button_area.right <= path_area.right
                assert path_area.top < button_area.top < button_area.bottom <= path_area.bottom <= bounds(editor).top
            finally:
                user32.SetThreadDpiAwarenessContext(previous)
            click_button(rail_button)
            preview, = wait_for(process, 'preview visible next to source', previews)
            assert buttons(CLOSE_PREVIEW) == [button]
            assert bounds(preview).left >= bounds(editor).right
            wait_for(process, 'preview stays below the unchanged file action row', lambda:
                     preview_header_aligned(editor, preview, path, button))
            previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
            assert previous
            try:
                button_area = bounds(button)
                assert (button_area.left, button_area.top, button_area.right, button_area.bottom) == original_button_area
            finally:
                user32.SetThreadDpiAwarenessContext(previous)

            def loaded():
                text = rendered_text(preview)
                return ('Preview heading' in text and 'Column\tValue' in text and 'Row\t42' in text
                        and 'Pink image' not in text and 'notex-image' not in text)

            wait_for(process, 'heading, table and embedded relative image', loaded)
            wait_for(process, 'PNG is visible in the preview', lambda: image_pixels(preview) > 100)
            post(editor, SCI_GOTOPOS, 2)
            for character in 'Live ':
                post(editor, WM_CHAR, ord(character))
            wait_for(process, 'edit is visible before saving', lambda: 'Live Preview heading' in rendered_text(preview))
            assert source.read_bytes() == original
            send(editor, SCI_SETSEL, 2, 6)
            post(window, WM_COMMAND, 42016)  # Edit → Convert Case → UPPERCASE
            wait_for(process, 'a menu-driven edit reaches the preview', lambda:
                     'LIVE Preview heading' in rendered_text(preview))
            post(editor, SCI_UNDO)
            wait_for(process, 'undo the case change', lambda: 'Live Preview heading' in rendered_text(preview))
            preview = verify_docked_preview(process, window, editor, preview, path, button, profile)

            listing, = lists()
            click_row(listing, 0)
            wait_for(process, 'hide the preview and button on the plain-text file', lambda:
                     not previews() and not buttons(OPEN_PREVIEW) and not buttons(CLOSE_PREVIEW)
                     and not buttons('Markdown Preview'))
            click_row(listing, 1)
            wait_for(process, 'preview follows the active Markdown file', lambda:
                     buttons(CLOSE_PREVIEW) == [button] and previews()
                     and 'Live Preview heading' in rendered_text(previews()[0]))
            for _ in 'Live ':
                post(editor, SCI_UNDO)
            wait_for(process, 'undo reaches the preview', lambda: loaded() and 'Live Preview heading' not in rendered_text(preview))
            assert editor_bytes(editor) == original
            click_button(button)
            wait_for(process, 'close the preview without closing the editor', lambda:
                     not previews() and buttons(OPEN_PREVIEW) == [button])
            assert editor_bytes(editor) == original
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'menu keeps the preview button in sync', lambda: buttons(CLOSE_PREVIEW) == [button])
            wait_for(process, 'reopened preview stays below the file action row', lambda:
                     previews() and preview_header_aligned(editor, previews()[0], path, button))
            click_button(split)
            both = wait_for(process, 'split editors alongside the preview', lambda:
                            editors() if len(editors()) == 2 else None)
            rightmost = max(both, key=lambda pane: bounds(pane).right)
            paths = windows(process, parent=window, class_name='Static', title=f'{root.name}  /  {source.name}')
            right_header = max(paths, key=lambda item: bounds(item).right)
            wait_for(process, 'split view keeps the preview below the action row', lambda:
                     preview_header_aligned(rightmost, previews()[0], right_header, button))
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {appearance} Markdown, live editing, images, document switching, dock columns and stable preview header')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    exe = parser.parse_args().executable.resolve(strict=True)
    for mode in ('light', 'dark'):
        verify(exe, mode)
