"""The button that shows an HTML file in the browser: where it is, and the question before unsaved changes.

No browser is opened: every question is cancelled."""

import argparse
import ctypes
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import WM_CHAR, WM_COMMAND, post, user32, wait_for, windows
from native_document_sidebar_smoke import close_app, open_app
from native_markdown_preview_smoke import click_button

BUTTON = 'View in Browser'
BROWSER = 44210
UNDO = 42003
IDCANCEL = 2


def verify(exe):
    with TemporaryDirectory() as name:
        directory = Path(name)
        page, short, note, text = (directory / file for file in ('page.html', 'OLD.HTM', 'note.md', 'plain.txt'))
        for path in (page, short, note, text):
            path.write_text('<p>saved</p>\n', encoding='utf-8')
        for path, browser in ((short, True), (note, False), (text, False), (page, True)):
            process, window, editors, _ = open_app(exe, directory, [path])
            try:
                button = lambda: windows(process, parent=window, title=BUTTON)
                visible = lambda: [item for item in button() if user32.IsWindowVisible(item)]
                preview = lambda: [item for item in windows(process, parent=window, title='Open Markdown Preview')
                                   if user32.IsWindowVisible(item)]
                wait_for(process, 'the document', lambda: path.name in title(window))
                wait_for(process, f'the buttons of {path.name}',
                         lambda: bool(visible()) == browser and bool(preview()) == (path is note))
                print(f'PASS {path.name}: browser button {"shown" if browser else "hidden"}')
                if path is page:
                    editor = next(item for item in editors() if user32.IsWindowVisible(item))
                    post(editor, WM_CHAR, ord('x'))
                    for open_question in (lambda: click_button(visible()[0]), lambda: post(window, WM_COMMAND, BROWSER)):
                        open_question()
                        question = wait_for(process, 'the question', lambda: [
                            item for item in windows(process, title=BUTTON) if item != window])[0]
                        post(question, WM_COMMAND, IDCANCEL)
                        wait_for(process, 'the end of the question', lambda: not user32.IsWindow(question))
                    assert path.read_text(encoding='utf-8') == '<p>saved</p>\n'
                    post(window, WM_COMMAND, UNDO)
                    print('PASS unsaved changes are asked about, and cancelling neither saves nor opens')
                close_app(process, window)
            finally:
                if process.poll() is None:
                    process.kill()


def title(window):
    buffer = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(window, buffer, 512)
    return buffer.value


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    verify(parser.parse_args().exe.resolve())
