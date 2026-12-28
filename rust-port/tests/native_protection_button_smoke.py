"""The icons chosen for the left activity bar, and the locks in it and in the path line: sets a password, offers to change or remove it, and asks for it after a restart."""

import argparse
import ctypes
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import WM_CHAR, WM_COMMAND, editor_bytes, post, send, user32, wait_for, windows
from native_document_sidebar_smoke import bounds, close_app, open_app
from native_markdown_preview_smoke import WM_KEYDOWN, click_button

RAIL, PATH, COMPARE = 44211, 44212, 44185
PREFERENCES = 48011
COMPARE_ICON, PASSWORD_ICON = 1256, 1258
BM_CLICK, BM_GETCHECK = 0xF5, 0xF0
BROWSER = 44210
REMOVE_PASSWORD = 134
FIRST, SECOND = 1000, 1001
IDOK, IDCANCEL, IDYES = 1, 2, 6
PASSWORD = 'smoke-test-only'
SET, OPEN, LOCKED = 'Set Password', 'Password Protection', 'Enter Password'
TEXT = b'<p>plain</p>\n'
user32.GetDlgItem.argtypes = [ctypes.c_void_p, ctypes.c_int]
user32.GetDlgItem.restype = ctypes.c_void_p
user32.GetDlgCtrlID.argtypes = [ctypes.c_void_p]


def verify(exe):
    with TemporaryDirectory() as name:
        directory = Path(name)
        page = directory / 'page.html'
        page.write_bytes(TEXT)
        process, window, editors, _ = open_app(exe, directory, [page])
        buttons = lambda command: [item for item in windows(process, parent=window)
                                   if user32.GetDlgCtrlID(item) == command]

        def locks(label):
            """Both locks, which always show the same state."""
            return wait_for(process, f'both locks are "{label}"', lambda: [
                item for command in (RAIL, PATH) for item in windows(process, parent=window, title=label)
                if user32.GetDlgCtrlID(item) == command][1:] and [buttons(RAIL)[0], buttons(PATH)[0]])

        def menu_opens(button):
            click_button(button)
            menu, = wait_for(process, 'the menu', lambda: windows(process, class_name='#32768'))
            post(menu, WM_KEYDOWN, 0x1B)
            wait_for(process, 'the end of the menu', lambda: not windows(process, class_name='#32768'))

        def dialog():
            return wait_for(process, 'a dialog', lambda: windows(process, class_name='#32770'))[0]

        def answer(password, *fields):
            opened = dialog()
            for field in fields:
                for character in password:
                    send(user32.GetDlgItem(opened, field), WM_CHAR, ord(character))
            post(opened, WM_COMMAND, IDOK)
            wait_for(process, 'the password is taken', lambda: not user32.IsWindow(opened))

        def toggle_icons(before):
            post(window, WM_COMMAND, PREFERENCES)
            opened = dialog()
            for icon, checked in before.items():
                box = user32.GetDlgItem(opened, icon)
                assert send(box, BM_GETCHECK) == checked, f'icon {icon}'
                send(box, BM_CLICK)
            post(opened, WM_COMMAND, IDOK)
            wait_for(process, 'Preferences closes', lambda: not user32.IsWindow(opened))

        try:
            wait_for(process, 'the lock in the path line', lambda: buttons(PATH))
            assert buttons(COMPARE) and not buttons(RAIL), 'the left bar has no lock at first'
            toggle_icons({COMPARE_ICON: 1, PASSWORD_ICON: 0})
            wait_for(process, 'the chosen icons', lambda: buttons(RAIL) and not buttons(COMPARE))
            print('PASS Preferences chooses the icons of the left bar')

            rail, path = locks(SET)
            browser, = wait_for(process, 'the browser button', lambda: buttons(BROWSER))
            split, = windows(process, parent=window, title='Show document in both editors')
            assert (bounds(rail).left, bounds(rail).top) == (bounds(split).left, bounds(split).bottom)
            assert bounds(rail).right < bounds(browser).left < bounds(browser).right <= bounds(path).left
            click_button(rail)
            answer(PASSWORD, FIRST, SECOND)
            rail, path = locks(OPEN)
            assert page.read_bytes().startswith(b'NOTEXENC')
            wait_for(process, 'a protected file has no browser button', lambda: not buttons(BROWSER))
            print('PASS the open lock sets a password and closes')

            menu_opens(rail)
            menu_opens(path)
            post(window, WM_COMMAND, REMOVE_PASSWORD)
            post(dialog(), WM_COMMAND, IDYES)
            click_button(locks(SET)[1])
            assert page.read_bytes() == TEXT
            answer(PASSWORD, FIRST, SECOND)
            locks(OPEN)
            print('PASS the closed lock opens a menu, and removing the password opens the lock')

            close_app(process, window)
            process, window, editors, _ = open_app(exe, directory)
            opened = dialog()
            post(opened, WM_COMMAND, IDCANCEL)
            wait_for(process, 'the question is closed', lambda: not user32.IsWindow(opened))
            assert not buttons(COMPARE), 'the choice of icons is kept'
            click_button(locks(LOCKED)[0])
            answer(PASSWORD, FIRST)
            locks(OPEN)
            assert editor_bytes(editors()[0]) == TEXT
            print('PASS after a restart the lock asks for the password')
            toggle_icons({COMPARE_ICON: 0, PASSWORD_ICON: 1})
            wait_for(process, 'the icons as at first', lambda: buttons(COMPARE) and not buttons(RAIL))
            close_app(process, window)
        finally:
            if process.poll() is None:
                process.kill()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    verify(parser.parse_args().exe.resolve())
