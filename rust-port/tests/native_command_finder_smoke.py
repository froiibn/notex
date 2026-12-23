"""Find Command in a real window: searching, running, disabled commands and the recent list."""

import ctypes
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from time import sleep

from native_app_smoke import WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows
from native_markdown_preview_smoke import open_app

FIND_COMMAND = 44191
LB_GETCOUNT, LB_GETITEMDATA, LB_GETCURSEL = 0x018B, 0x0199, 0x0188
WM_SETTEXT, WM_CLOSE, WM_KEYDOWN, VK_RETURN = 0x000C, 0x0010, 0x0100, 0x0D
SORT_BY_LENGTH = 42104


def finder(process, window, title):
    post(window, WM_COMMAND, FIND_COMMAND)

    def controls():
        for dialog in windows(process, class_name='#32770', title=title):
            fields = windows(process, parent=dialog, class_name='Edit')
            lists = windows(process, parent=dialog, class_name='ListBox')
            if fields and lists:
                return dialog, fields[0], lists[0]
        return None
    return wait_for(process, 'command list', controls)


def search(process, field, listing, text, expected):
    value = ctypes.create_unicode_buffer(text)
    send(field, WM_SETTEXT, 0, ctypes.addressof(value))
    wait_for(process, f'the rows for {text!r}', lambda: expected(send(listing, LB_GETCOUNT)))


def refused(dialog, field):
    """Enter does nothing. The pause lets the posted key arrive before the next search."""
    post(field, WM_KEYDOWN, VK_RETURN)
    sleep(.3)
    assert user32.IsWindow(dialog)


def closed(process, title):
    wait_for(process, 'command list closes', lambda: not windows(process, class_name='#32770', title=title))


def verify(executable, language, title, queries):
    with TemporaryDirectory(ignore_cleanup_errors=True) as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        (profile / 'locale.json').write_text(json.dumps(language))
        path = root / 'lines.txt'
        path.write_bytes(b'ccc\nbb\na\n')
        process, window, editors, _ = open_app(executable, root, [path])
        try:
            editor, = editors()
            wait_for(process, 'document loaded', lambda: editor_bytes(editor) == path.read_bytes())
            dialog, field, listing = finder(process, window, title)
            total = send(listing, LB_GETCOUNT)
            assert total > 600, total
            for query in queries:
                search(process, field, listing, query, lambda count: 0 < count < total)
            search(process, field, listing, 'no such command', lambda count: count == 0)
            refused(dialog, field)
            # Nothing is recent yet, so clearing the recent files is not available.
            search(process, field, listing, 'Clear Recent Files', lambda count: count == 1)
            refused(dialog, field)
            search(process, field, listing, queries[0], lambda count: count > 0)
            post(field, WM_KEYDOWN, VK_RETURN)
            closed(process, title)
            wait_for(process, 'the command ran', lambda: editor_bytes(editor).split() == [b'a', b'bb', b'ccc'])
            recent = profile / 'recent-commands.json'
            assert json.loads(recent.read_text()) == [SORT_BY_LENGTH]

            dialog, field, listing = finder(process, window, title)
            assert send(listing, LB_GETITEMDATA, 0) == 0
            assert send(listing, LB_GETCURSEL) == 0
            post(dialog, WM_CLOSE)
            closed(process, title)
            assert json.loads(recent.read_text()) == [SORT_BY_LENGTH]
        finally:
            process.kill()
            process.wait()
    print(f'PASS {language} commands are found by both names, run and remembered')


if __name__ == '__main__':
    exe = Path(sys.argv[1]).resolve()
    verify(exe, 'korean', '명령 찾기', ['길이 오름차순', '길이오름차순', 'length ascending', '가상 공간'])
    verify(exe, 'english', 'Find Command', ['length ascending', 'sort lines', 'virtual space'])
