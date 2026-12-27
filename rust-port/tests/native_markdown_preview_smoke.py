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


NEW = 41001
PREVIEW = 44183
FUNCTION_LIST = 408
SCI_GOTOPOS = 2025
SCI_GETCURRENTPOS = 2008
WM_KEYDOWN = 0x0100
VK_ESCAPE = 0x1B
WM_MBUTTONUP = 0x0208
WM_GETTEXT = 0x000D
OPEN_PREVIEW = 'Open Markdown Preview'
CLOSE_PREVIEW = 'Close Markdown Preview'
FULL_PREVIEW = 44190
SHOW_PREVIEW = 'Show Only the Preview'
SHOW_BOTH = 'Show Source and Preview'
FIND_NEXT = 43002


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
gdi.GetPixel.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
gdi.GetPixel.restype = wintypes.DWORD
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

    def saved_widths():
        try:
            return json.loads(widths_path.read_text(encoding='utf-8'))
        except (FileNotFoundError, PermissionError):  # not there yet, or being replaced
            return {'right': None, 'markdown': None}

    markdown_width = wait_for(process, 'preview width is saved', lambda: saved_widths()['markdown'])
    drag_left_edge(outline, 'Function List resizes before the mouse is released')
    outline_left = bounds(outline).left
    wait_for(process, 'both panel widths are saved independently', lambda:
             (widths := saved_widths())['right'] is not None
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


def verify_full_preview(process, window, editor, lists, button, original):
    """The preview hides the source and gives it back by button, key, drag and edit."""
    visible = user32.IsWindowVisible
    named = lambda title: windows(process, parent=window, class_name='Button', title=title)
    # Windows reports the control as hidden while it takes a new text, so keep its handle.
    control, = windows(process, parent=window, class_name='RICHEDIT50W')
    preview = lambda: control
    beside = bounds(preview())
    source_left = bounds(editor).left
    beside_again = lambda: visible(editor) and named(SHOW_PREVIEW) and bounds(preview()).left == beside.left
    alone = lambda: (not visible(editor) and named(SHOW_BOTH)
                     and bounds(preview()).left <= source_left and bounds(preview()).right == beside.right)

    toggle, = named(SHOW_PREVIEW)
    area, place = bounds(preview()), bounds(toggle)
    middle = (place.left + place.right) / 2
    assert bounds(editor).right <= place.left and place.right <= area.left, 'the button covers the source or the preview'
    assert area.left - place.right <= 1, 'the button is not on the divider'
    assert abs((place.top + place.bottom) - (area.top + area.bottom)) < 60, 'the button is not halfway down'
    verify_divider_highlight(process, window, toggle)
    click_button(toggle)
    wait_for(process, 'the button gives the preview the whole document area', alone)
    assert visible(button) and named(CLOSE_PREVIEW) == [button]
    click_button(toggle)
    wait_for(process, 'the button brings the source back with the old width', beside_again)

    post(window, WM_COMMAND, FULL_PREVIEW)
    wait_for(process, 'the command hides the source', alone)
    post(preview(), WM_KEYDOWN, VK_ESCAPE)
    wait_for(process, 'Escape brings the source back', beside_again)
    assert editor_bytes(editor) == original

    post(window, WM_COMMAND, FULL_PREVIEW)
    wait_for(process, 'hide the source before Find Next', alone)
    post(window, WM_COMMAND, FIND_NEXT)
    wait_for(process, 'a search command shows the source', lambda: visible(editor))
    # Nothing was searched yet, so the command may have opened a dialog or a notice.
    for dialog in windows(process, class_name='#32770'):
        post(dialog, WM_COMMAND, 2)
    wait_for(process, 'close what Find Next opened', lambda: not windows(process, class_name='#32770'))

    post(window, WM_COMMAND, FULL_PREVIEW)
    wait_for(process, 'hide the source before a caret move', alone)
    send(editor, SCI_GOTOPOS, 0 if send(editor, SCI_GETCURRENTPOS) else 5)
    wait_for(process, 'moving the caret shows the source', beside_again)

    post(window, WM_COMMAND, FULL_PREVIEW)
    wait_for(process, 'hide the source before switching documents', alone)
    listing, = lists()
    click_row(listing, 0)
    wait_for(process, 'a plain-text file shows its source', lambda:
             visible(editor) and not windows(process, parent=window, class_name='RICHEDIT50W')
             and not named(SHOW_BOTH) and not named(SHOW_PREVIEW))
    click_row(listing, 1)
    wait_for(process, 'the Markdown file returns to the chosen view', alone)
    click_button(toggle)
    wait_for(process, 'leave the full preview', beside_again)

    def drag(target, description, done):
        start = bounds(preview())
        point = wintypes.POINT(start.left - 2, start.top + 50)
        end = wintypes.POINT(target, start.top + 50)
        for item in (point, end):
            assert user32.ScreenToClient(window, ctypes.byref(item))
        post(window, WM_LBUTTONDOWN, 1, (point.y << 16) | point.x)
        post(window, WM_MOUSEMOVE, 1, (end.y << 16) | end.x)
        post(window, WM_LBUTTONUP, 0, (end.y << 16) | end.x)
        wait_for(process, description, done)

    middle = (source_left + beside.right) // 2
    drag(source_left + 10, 'dragging to the left edge hides the source', alone)
    click_button(toggle)
    wait_for(process, 'the width from before the drag is kept', beside_again)
    drag(source_left + (beside.right - source_left) // 3, 'the preview passes the middle', lambda:
         visible(editor) and source_left < bounds(preview()).left < middle - 20)
    drag(beside.left - 2, 'back to a narrow preview', lambda: abs(bounds(preview()).left - beside.left) < 6)

    def pull(target, description, moved, done, release=True):
        """Drags the button itself. The main window takes the mouse once it is no click."""
        place = bounds(toggle)
        middle = (place.right - place.left) // 2
        post(toggle, WM_LBUTTONDOWN, 1, (middle << 16) | middle)
        post(toggle, WM_MOUSEMOVE, 1, (middle << 16) | ((middle + (1 if target > place.left else -1) * 12) & 0xFFFF))
        end = wintypes.POINT(target, place.top + middle)
        assert user32.ScreenToClient(window, ctypes.byref(end))
        post(window, WM_MOUSEMOVE, 1, (end.y << 16) | end.x)
        wait_for(process, description, moved)
        if release:
            post(window, WM_LBUTTONUP, 0, (end.y << 16) | end.x)
        else:
            post(window, WM_KEYDOWN, VK_ESCAPE)
        wait_for(process, description + ', then the drag ends', done)

    center = lambda: (bounds(toggle).left + bounds(toggle).right) // 2
    at = lambda x: lambda: visible(editor) and named(SHOW_PREVIEW) and abs(center() - x) < 6
    narrow, wide = center(), (middle + center()) // 2
    pull(wide, 'the button moves the divider', at(wide), at(wide))
    pull(narrow, 'Escape gives up the drag', at(narrow), at(wide), release=False)
    click_button(toggle)
    wait_for(process, 'a click still hides the source', alone)
    click_button(toggle)
    wait_for(process, 'another click restores the dragged width', at(wide))
    pull(source_left + 10, 'the button reaches the left edge', alone, alone)
    pull(middle, 'the source follows the button out of the full view', at(middle), at(middle))
    pull(source_left + 10, 'back to the full view', alone, alone)
    pull(wide, 'Escape keeps the full view', at(wide), alone, release=False)
    click_button(toggle)
    wait_for(process, 'the width from before the full view is kept', at(middle))
    pull(narrow, 'back beside a wide source', at(narrow), at(narrow))


def verify_divider_highlight(process, window, toggle):
    """The handle grows into a capsule while the pointer is anywhere on the divider."""
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    pointer = wintypes.POINT()
    assert user32.GetCursorPos(ctypes.byref(pointer))
    place_window = lambda order: user32.SetWindowPos(window, wintypes.HWND(order), 0, 0, 0, 0, 0x0013)
    place = bounds(toggle)
    middle = (place.left + place.right) // 2, (place.top + place.bottom) // 2

    def pixel(x, y):
        dc = user32.GetDC(None)
        try:
            return gdi.GetPixel(dc, x, y)
        finally:
            user32.ReleaseDC(None, dc)
    # Beside the icon inside the capsule, and on the line below it.
    colors = lambda: (pixel(place.left + 2, middle[1]), pixel(middle[0], place.bottom + 20))
    away = bounds(window).left + 200, place.bottom + 60

    def rest_on(x, y):
        assert user32.SetCursorPos(x, y) and user32.SetCursorPos(x + 1, y)

    try:
        assert place_window(-1)  # topmost: the pointer has to reach this window
        rest_on(*away)
        resting = lambda: colors()[0] != colors()[1]
        wait_for(process, 'only a line and a handle at rest', resting)
        rest = colors()
        highlighted = lambda: colors()[0] == colors()[1] and colors()[0] not in rest
        rest_on(middle[0], place.bottom + 40)
        wait_for(process, 'the divider shows the capsule', highlighted)
        rest_on(*middle)
        wait_for(process, 'the capsule stays under the pointer', highlighted)
        rest_on(*away)
        wait_for(process, 'the capsule goes with the pointer', lambda: colors() == rest)
    finally:
        place_window(-2)
        user32.SetCursorPos(pointer.x, pointer.y)
        user32.SetThreadDpiAwarenessContext(previous)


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
                     buttons(CLOSE_PREVIEW) == [button]
                     and any('Live Preview heading' in rendered_text(shown) for shown in previews()))
            for _ in 'Live ':
                post(editor, SCI_UNDO)
            wait_for(process, 'undo reaches the preview', lambda: loaded() and 'Live Preview heading' not in rendered_text(preview))
            assert editor_bytes(editor) == original
            verify_full_preview(process, window, editor, lists, button, original)
            click_button(button)
            wait_for(process, 'close the preview without closing the editor', lambda:
                     not previews() and buttons(OPEN_PREVIEW) == [button])
            assert editor_bytes(editor) == original
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'menu keeps the preview button in sync', lambda: buttons(CLOSE_PREVIEW) == [button])
            wait_for(process, 'reopened preview stays below the file action row', lambda:
                     any(preview_header_aligned(editor, shown, path, button) for shown in previews()))
            click_button(split)
            both = wait_for(process, 'split editors alongside the preview', lambda:
                            editors() if len(editors()) == 2 else None)
            rightmost = max(both, key=lambda pane: bounds(pane).right)
            # The header of the second editor appears a moment after the editor.
            paths = wait_for(process, 'both editors show their file header', lambda: next(
                (found for found in [windows(process, parent=window, class_name='Static',
                                             title=f'{root.name}  /  {source.name}')] if len(found) == 2), None))
            right_header = max(paths, key=lambda item: bounds(item).right)
            wait_for(process, 'split view keeps the preview below the action row', lambda:
                     any(preview_header_aligned(rightmost, shown, right_header, button) for shown in previews()))
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {appearance} Markdown, live editing, images, document switching, dock columns, full preview and stable preview header')


def verify_preview_per_document(exe):
    """Each document opens, closes and keeps its own preview, also after a restart."""
    with TemporaryDirectory(prefix='notex-markdown-documents-') as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        files = [root / name for name in ('plain.txt', 'first.md', 'second.md')]
        for file in files:
            file.write_text(f'# {file.stem} heading\n', encoding='utf-8')
        PLAIN, FIRST, SECOND, UNTITLED = range(4)
        process, window, editors, lists = open_app(exe, root, files)
        named = lambda title: windows(process, parent=window, class_name='Button', title=title)

        def shows(heading):
            """The preview shows `heading` and can be closed here; None: no preview at all."""
            shown = windows(process, parent=window, class_name='RICHEDIT50W')
            if heading is None:
                return not shown and not named(CLOSE_PREVIEW) and not named(SHOW_PREVIEW) and not named(SHOW_BOTH)
            return any(heading in rendered_text(item) for item in shown) and len(named(CLOSE_PREVIEW)) == 1

        def title():
            text = ctypes.create_unicode_buffer(200)
            user32.GetWindowTextW(window, text, len(text))
            return text.value

        def switch(row, heading, description):
            before = title()
            click_row(lists()[0], row)
            wait_for(process, description, lambda: title() != before and shows(heading))

        try:
            wait_for(process, 'open the last file', lambda: b'second' in editor_bytes(editors()[0]))
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'open the preview of the second file', lambda: shows('second heading'))

            post(window, WM_COMMAND, NEW)
            wait_for(process, 'a new document has no preview', lambda: shows(None) and not named(OPEN_PREVIEW))
            post(editors()[0], WM_CHAR, ord('n'))
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'a new document opens its own preview', lambda: shows('n'))
            click_button(named(CLOSE_PREVIEW)[0])
            wait_for(process, 'and closes it where it is shown', lambda: shows(None))

            switch(FIRST, None, 'another Markdown file has no preview')
            assert len(named(OPEN_PREVIEW)) == 1
            switch(SECOND, 'second heading', 'the second file kept its preview')
            switch(PLAIN, None, 'a plain-text file has no preview')
            switch(FIRST, None, 'the first file still has none')
            click_button(named(OPEN_PREVIEW)[0])
            wait_for(process, 'open the preview of the first file', lambda: shows('first heading'))
            post(window, WM_COMMAND, FULL_PREVIEW)
            wait_for(process, 'only the preview of the first file', lambda: named(SHOW_BOTH) and not editors())
            switch(SECOND, 'second heading', 'the second file is not affected')
            assert editors() and named(SHOW_PREVIEW)

            group, = windows(process, parent=window, class_name='SysTabControl32', title='Preview group')
            post(group, WM_MBUTTONUP, 0, (8 << 16) | 20)
            wait_for(process, 'the panel tab closes the preview of this file', lambda: shows(None))
            switch(FIRST, 'first heading', 'the preview of the first file stays open')
            wait_for(process, 'and in the chosen view', lambda: named(SHOW_BOTH) and not editors())
            close_app(process, window)

            process, window, editors, lists = open_app(exe, root)
            named = lambda title: windows(process, parent=window, class_name='Button', title=title)
            wait_for(process, 'the session opens the preview again', lambda: lists() and shows('first heading'))
            assert editors() and named(SHOW_PREVIEW)
            switch(SECOND, None, 'the closed preview stays closed')
            switch(UNTITLED, None, 'the untitled document has none')
            switch(FIRST, 'first heading', 'the restored preview belongs to its file')
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'close the last preview', lambda: shows(None))
            groups = profile / 'builtin-panel-groups.json'
            wait_for(process, 'the panel is saved as closed', lambda:
                     'markdown' not in json.loads(groups.read_text(encoding='utf-8'))['open'])
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print('PASS every document has its own preview, also after a restart')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    exe = parser.parse_args().executable.resolve(strict=True)
    for mode in ('light', 'dark'):
        verify(exe, mode)
    verify_preview_per_document(exe)
