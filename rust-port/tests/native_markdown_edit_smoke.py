"""Edit Markdown in its preview: keys, tools, undo, the hidden source and saving."""

import argparse
import ctypes
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import WM_CHAR, WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows
from native_document_sidebar_smoke import WM_LBUTTONUP, close_app, open_app
from native_markdown_preview_smoke import CLOSE_PREVIEW, FULL_PREVIEW, PREVIEW, WM_KEYDOWN, click_button

EDIT = 44192
HEADING_2 = 44196
BOLD = 44201
BULLET = 44206
UNDO = 42003
REDO = 42004
SAVE = 102
START = 'Edit in the Preview'
STOP = 'Stop Editing in the Preview'
EM_SETSEL = 0xB1
WM_GETTEXT = 0x0D
EM_GETOPTIONS = 0x400 + 78
ECO_READONLY = 0x800
SOURCE = '''# Title

First   paragraph with
a wrapped line and __strong__ text.

* star item
* other item

| a | b |
|---|:-:|
| 1 | 2 |
'''
user32.SetWindowPos.argtypes = [ctypes.c_void_p, ctypes.c_void_p] + [ctypes.c_int] * 4 + [ctypes.c_uint]


def verify(exe):
    with TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        root = Path(folder)
        (root / 'profile').mkdir()
        path, other = root / 'edit.md', root / 'other.md'
        path.write_text(SOURCE, encoding='utf-8', newline='')
        other.write_text('# Other\n', encoding='utf-8', newline='')
        process, window, editors, _ = open_app(exe, root, [other, path])
        named = lambda title: windows(process, parent=window, class_name='Button', title=title)
        previews = lambda: windows(process, parent=window, class_name='RICHEDIT50W')
        # Rich edit counts as hidden for the moment in which its document is drawn again.
        preview = lambda: wait_for(process, 'the preview', previews)[0]
        source = lambda: editor_bytes(editors()[0]).decode()

        def rendered():
            text = ctypes.create_unicode_buffer(4096)
            send(preview(), WM_GETTEXT, len(text), ctypes.addressof(text))
            return text.value.replace('\r\n', '\r')

        def caret(at, end=None):
            # Rich edit takes the new selection, and a key release makes the preview look at it.
            send(preview(), EM_SETSEL, at, at if end is None else end)
            send(preview(), WM_LBUTTONUP, 0, 0)

        def keys(text):
            for unit in text:
                post(preview(), WM_CHAR, ord(unit))

        def expect(text, description):
            try:
                wait_for(process, description, lambda: source() == text)
            except AssertionError as error:
                raise AssertionError(f'{error}: {source()!r}') from None

        read_only = lambda: bool(send(preview(), EM_GETOPTIONS, 0, 0) & ECO_READONLY)
        try:
            wait_for(process, 'open the file', lambda: editors() and source() == SOURCE)
            assert not named(START), 'no pencil without a preview'
            user32.SetWindowPos(window, None, 40, 40, 1500, 800, 0x14)
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'the preview opens for reading', lambda: previews() and named(START) and read_only())
            assert not named('Bold (Ctrl+B)')
            keys('x')
            click_button(named(START)[0])
            wait_for(process, 'the pencil turns editing on', lambda: named(STOP) and named('Bold (Ctrl+B)') and not read_only())
            assert source() == SOURCE

            # Only the paragraph that is edited changes.
            caret(5)
            keys('!')
            expected = SOURCE.replace('# Title', '# Title!')
            expect(expected, 'typing reaches the source')
            post(window, WM_COMMAND, UNDO)
            wait_for(process, 'undo from the menu', lambda: source() == SOURCE)
            assert send(editors()[0], 2159, 0, 0) == 0, 'the document is as saved again'
            post(window, WM_COMMAND, REDO)
            expect(expected, 'redo from the menu')

            # The source changes a moment before the screen.
            shown = wait_for(process, 'the preview shows it', lambda: 'Title!' in rendered() and rendered())
            star = shown.index('other item')
            caret(star + len('other item'))
            post(preview(), WM_KEYDOWN, 13)
            keys('new')
            expected = expected.replace('* other item\n', '* other item\n* new\n')
            expect(expected, 'Enter makes the next item with the mark of the list')
            caret(star, star + 5)
            click_button(named('Bold (Ctrl+B)')[0])
            expected = expected.replace('* other item', '* **other** item')
            expect(expected, 'the tool makes the selection bold')
            post(window, WM_COMMAND, BULLET)
            wait_for(process, 'the list tool takes the item out', lambda: '* **other** item' not in source())
            post(window, WM_COMMAND, UNDO)
            expect(expected, 'one undo takes a command back')
            caret(2)
            post(window, WM_COMMAND, HEADING_2)
            expected = expected.replace('# Title!', '## Title!')
            expect(expected, 'a heading of another level')
            wait_for(process, 'the tools show it', lambda: named('Heading 2'))

            # Alone on screen, the preview stays in front while it is edited.
            post(window, WM_COMMAND, FULL_PREVIEW)
            wait_for(process, 'only the preview', lambda: not editors() and previews())
            caret(0)
            keys('My ')
            post(window, WM_COMMAND, SAVE)
            expected = expected.replace('## Title!', '## My Title!')
            try:
                wait_for(process, 'saved with the source out of sight', lambda: path.read_bytes().decode() == expected)
            except AssertionError as error:
                raise AssertionError(f'{error}: {path.read_bytes().decode()!r}') from None
            assert not editors(), 'an edit in the preview must not bring the source back'
            post(window, WM_COMMAND, FULL_PREVIEW)
            wait_for(process, 'both again', lambda: editors())

            # A narrow preview keeps the tools in a menu.
            assert not named('More Tools')
            user32.SetWindowPos(window, None, 40, 40, 700, 700, 0x14)
            wait_for(process, 'the other tools have a menu', lambda: named('More Tools') and not named('Task List'))

            # The switch belongs to the document.
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'closing the preview ends editing', lambda: not named(CLOSE_PREVIEW) and not named(STOP))
            post(window, WM_COMMAND, PREVIEW)
            wait_for(process, 'it opens for reading again', lambda: named(START) and read_only())
            post(window, WM_COMMAND, EDIT)
            wait_for(process, 'the command edits', lambda: named(STOP) and not read_only())
            post(window, WM_COMMAND, EDIT)
            wait_for(process, 'and stops', lambda: named(START) and read_only() and not named('Bold (Ctrl+B)'))
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print('PASS Markdown is edited in its preview, and the rest of the source is kept')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    verify(parser.parse_args().executable.resolve(strict=True))
