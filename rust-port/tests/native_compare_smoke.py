"""Exercise the three built-in file comparison algorithms on Windows x64."""

import argparse
import ctypes
from ctypes import wintypes
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import (
    NPPMSG, SCI_GETCURRENTPOS, SCI_UNDO, WM_CHAR, WM_COMMAND, editor_bytes, post, send,
    user32, wait_for, windows,
)
from native_document_sidebar_smoke import SCI_GOTOPOS, WM_MBUTTONUP, bounds, click_row, close_app, kernel32, open_app, row_point


FIRST, MYERS, PATIENCE, HISTOGRAM, PREVIOUS, NEXT, CLEAR = range(44400, 44407)
DELETED, ADDED, MODIFIED, MOVED = (1 << marker for marker in (16, 17, 18, 19))
COMPARE_MARKS = DELETED | ADDED | MODIFIED | MOVED
SCI_MARKERGET = 2046
SCI_LINEFROMPOSITION = 2166
SCI_GETFIRSTVISIBLELINE = 2152
SCI_SETFIRSTVISIBLELINE = 2613
SCI_VISIBLEFROMDOCLINE = 2220
SCI_DOCLINEFROMVISIBLE = 2221
SCI_ANNOTATIONGETLINES = 2546
SCI_ANNOTATIONSETTEXT = 2540
SCI_ANNOTATIONGETTEXT = 2541
SCI_ANNOTATIONSETVISIBLE = 2548
SCI_ANNOTATIONGETVISIBLE = 2549
SCI_INDICATORVALUEAT = 2507
SCI_POSITIONFROMLINE = 2167
SCI_POINTYFROMPOSITION = 2165
SCI_TEXTHEIGHT = 2279
WM_MOUSEWHEEL = 0x020A
INLINE = 25
MF_CHECKED = 8
BM_CLICK = 0x00F5

user32.GetMenuState.argtypes = [wintypes.HMENU, wintypes.UINT, wintypes.UINT]
user32.GetMenuState.restype = wintypes.UINT


def mark(editor, row):
    return send(editor, SCI_MARKERGET, row) & COMPARE_MARKS


def caret_row(editor):
    return send(editor, SCI_LINEFROMPOSITION, send(editor, SCI_GETCURRENTPOS))


def set_annotation(process, editor, line, text):
    handle = kernel32.OpenProcess(0x0038, False, process.pid)
    assert handle
    memory = None
    try:
        value = ctypes.create_string_buffer(text)
        size = ctypes.sizeof(value)
        memory = kernel32.VirtualAllocEx(handle, None, size, 0x3000, 4)
        assert memory and kernel32.WriteProcessMemory(handle, memory, ctypes.byref(value), size, None)
        send(editor, SCI_ANNOTATIONSETTEXT, line, memory)
    finally:
        if memory:
            kernel32.VirtualFreeEx(handle, memory, 0, 0x8000)
        kernel32.CloseHandle(handle)


def test_comparison_tab(exe, theme):
    with TemporaryDirectory(prefix=f'notex-compare-tab-{theme}-') as directory:
        root = Path(directory)
        (root / 'profile').mkdir()
        (root / 'profile' / 'editor-settings.json').write_text(
            f'{{"appearance":"{theme}"}}', encoding='utf-8')
        paths = [root / 'one.txt', root / 'two.txt']
        texts = [b'header\nold value\nfooter\n', b'header\nnew value\nfooter\n']
        for path, text in zip(paths, texts):
            path.write_bytes(text)
        process, main, editors, listings = open_app(exe, root, paths)
        try:
            wait_for(process, 'two regular documents', lambda:
                     len(editors()) == 1 and len(listings()) == 1
                     and editor_bytes(editors()[0]) == texts[1])
            post(main, WM_COMMAND, MYERS)
            close, = wait_for(process, 'DIFF tab close button', lambda:
                              windows(process, parent=main, class_name='Button', title='Close comparison'))
            views = wait_for(process, 'comparison ready in its tab', lambda:
                             sorted(editors(), key=lambda view: bounds(view).left)
                             if len(editors()) == 2 and all(mark(view, 1) for view in editors()) else None)
            assert len(listings()) == 1 and send(listings()[0], 0x1004) == 2
            assert bounds(close).bottom <= min(bounds(view).top for view in views)
            post(close, BM_CLICK)
            wait_for(process, 'closing DIFF restores both files in one editor group', lambda:
                     len(editors()) == 1 and len(listings()) == 1
                     and send(listings()[0], 0x1004) == 2
                     and editor_bytes(editors()[0]) == texts[1]
                     and not user32.IsWindowVisible(close))

            post(main, WM_COMMAND, 405)  # Move the second file to the other editor group.
            wait_for(process, 'original files in separate editor groups', lambda:
                     len(editors()) == 2 and len(listings()) == 2
                     and all(send(listing, 0x1004) == 1 for listing in listings()))
            post(main, WM_COMMAND, MYERS)
            wait_for(process, 'DIFF unifies the file list for existing split editors', lambda:
                     user32.IsWindowVisible(close) and len(listings()) == 1
                     and send(listings()[0], 0x1004) == 2)
            post(close, BM_CLICK)
            wait_for(process, 'DIFF close restores the original separate editor groups', lambda:
                     len(editors()) == 2 and len(listings()) == 2
                     and all(send(listing, 0x1004) == 1 for listing in listings())
                     and not user32.IsWindowVisible(close))
            assert [editor_bytes(view) for view in sorted(editors(), key=lambda view: bounds(view).left)] == texts
            post(main, WM_COMMAND, 405)
            wait_for(process, 'return the original files to the primary group', lambda:
                     len(editors()) == 1 and len(listings()) == 1
                     and send(listings()[0], 0x1004) == 2)

            post(main, WM_COMMAND, MYERS)
            views = wait_for(process, 'reopened comparison', lambda:
                             sorted(editors(), key=lambda view: bounds(view).left)
                             if len(editors()) == 2 and all(mark(view, 1) for view in editors()) else None)
            post(views[1], SCI_GOTOPOS, 0)
            post(views[1], WM_CHAR, ord('!'))
            wait_for(process, 'unsaved comparison edit', lambda: editor_bytes(views[1]) == b'!' + texts[1])
            post(listings()[0], WM_MBUTTONUP, 0, row_point(listings()[0], 1))
            dialog, = wait_for(process, 'closing a modified comparison file asks to save', lambda:
                               windows(process, class_name='#32770', title='NoteX'))
            post(dialog, WM_COMMAND, 2)  # IDCANCEL
            wait_for(process, 'cancel keeps the DIFF tab and both files', lambda:
                     not user32.IsWindowVisible(dialog) and user32.IsWindowVisible(close)
                     and len(editors()) == 2 and send(listings()[0], 0x1004) == 2)
            post(close, BM_CLICK)
            remaining, = wait_for(process, 'DIFF close retains unsaved document content', lambda:
                                  editors() if len(editors()) == 1
                                  and editor_bytes(editors()[0]) == b'!' + texts[1] else None)
            post(remaining, SCI_UNDO)
            wait_for(process, 'undo the verification edit', lambda: editor_bytes(remaining) == texts[1])

            post(main, WM_COMMAND, MYERS)
            wait_for(process, 'comparison before session save', lambda: len(editors()) == 2)
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
        process, main, editors, listings = open_app(exe, root)
        try:
            wait_for(process, 'session restores original tabs without comparison copies', lambda:
                     len(editors()) == 1 and len(listings()) == 1
                     and send(listings()[0], 0x1004) == 2
                     and editor_bytes(editors()[0]) == texts[1])
            assert not windows(process, parent=main, class_name='Button', title='Close comparison')
            assert all(path.read_bytes() == text for path, text in zip(paths, texts))
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {theme}: separate DIFF tab, X close, save cancellation, unsaved edits and original session tabs')


def test_close_comparison_file(exe, theme):
    for closed in (0, 1):
        with TemporaryDirectory(prefix=f'notex-compare-close-file-{theme}-') as directory:
            root = Path(directory)
            (root / 'profile').mkdir()
            (root / 'profile' / 'editor-settings.json').write_text(
                f'{{"appearance":"{theme}"}}', encoding='utf-8')
            paths = [root / 'one.txt', root / 'two.txt']
            texts = [b'File one\n', b'File two\n']
            for path, text in zip(paths, texts):
                path.write_bytes(text)
            process, main, editors, listings = open_app(exe, root, paths)
            try:
                wait_for(process, 'both close-test files opened', lambda:
                         editors() and editor_bytes(editors()[0]) == texts[1])
                post(main, WM_COMMAND, MYERS)
                wait_for(process, 'comparison files displayed', lambda:
                         len(editors()) == 2
                         and windows(process, parent=main, class_name='Button', title='Close comparison'))
                listing, = listings()
                post(listing, WM_MBUTTONUP, 0, row_point(listing, closed))
                wait_for(process, f'closing file {closed + 1} shows the other file', lambda:
                         len(editors()) == 1 and len(listings()) == 1
                         and send(listings()[0], 0x1004) == 1
                         and editor_bytes(editors()[0]) == texts[1 - closed]
                         and not windows(process, parent=main, class_name='Button', title='Close comparison'))
                assert all(path.read_bytes() == text for path, text in zip(paths, texts))
                close_app(process, main)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
    print(f'PASS {theme}: closing either comparison file shows the other original file')


def test_algorithms(exe, theme):
    with TemporaryDirectory(prefix=f'notex-compare-{theme}-') as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        (profile / 'editor-settings.json').write_text(f'{{"appearance":"{theme}"}}', encoding='utf-8')
        old, new = root / 'old.txt', root / 'new.txt'
        old_text = b'B\nB\nA\nD\nE\nA\nC\nB\nA\nE\n'
        new_text = b'D\nD\nB\nD\nD\nA\nD\nC\nE\nF\n'
        old.write_bytes(old_text)
        new.write_bytes(new_text)
        process, main, editors, _ = open_app(exe, root, [old, new])
        try:
            wait_for(process, 'both startup files loaded', lambda:
                     editors() and editor_bytes(editors()[0]) == new_text)
            menu = send(main, NPPMSG + 25, 1)  # NPPM_GETMENUHANDLE, NPPMAINMENU
            assert all(user32.GetMenuState(menu, command, 0) != 0xFFFFFFFF
                       for command in (FIRST, MYERS, PATIENCE, HISTOGRAM, PREVIOUS, NEXT, CLEAR))

            expected = {
                MYERS: ({0: DELETED, 4: DELETED, 5: DELETED, 7: DELETED, 8: DELETED},
                        {0: ADDED, 1: ADDED, 3: ADDED, 4: ADDED, 9: ADDED}),
                PATIENCE: ({1: DELETED, 2: DELETED, 4: DELETED, 7: DELETED, 8: DELETED},
                           {0: ADDED, 1: ADDED, 4: ADDED, 6: ADDED, 9: ADDED}),
                HISTOGRAM: ({1: DELETED, 4: DELETED, 5: DELETED, 7: DELETED, 8: DELETED},
                            {0: ADDED, 1: ADDED, 3: ADDED, 4: ADDED, 9: ADDED}),
            }

            def visible_marks():
                current = sorted(editors(), key=lambda editor: bounds(editor).left)
                if len(current) == 2:
                    return tuple({row: value for row in range(10) if (value := mark(editor, row))}
                                 for editor in current)

            for command, expected_marks in expected.items():
                if command == MYERS:
                    button, = windows(process, parent=main, class_name='Button', title='Compare Files')
                    post(button, 0x00F5)  # BM_CLICK
                    popup, = wait_for(process, 'open Compare Files from the sidebar', lambda:
                                       windows(process, class_name='#32768'))
                    post(popup, 0x0102, ord('m'))  # WM_CHAR, the Myers menu mnemonic
                else:
                    post(main, WM_COMMAND, command)
                wait_for(process, f'expected native highlights for command {command}', lambda:
                         visible_marks() == expected_marks)
                assert bool(user32.GetMenuState(menu, command, 0) & MF_CHECKED)

            left, right = sorted(editors(), key=lambda editor: bounds(editor).left)
            assert editor_bytes(left) == old_text and editor_bytes(right) == new_text
            post(main, WM_COMMAND, NEXT)
            wait_for(process, 'jump both panes to the second Histogram difference', lambda:
                     caret_row(left) == 1 and caret_row(right) == 3)
            post(main, WM_COMMAND, PREVIOUS)
            wait_for(process, 'jump both panes back to the first difference', lambda:
                     caret_row(left) == 0 and caret_row(right) == 0)

            post(right, SCI_GOTOPOS, 0)
            post(right, WM_CHAR, ord('!'))
            wait_for(process, 'editing clears stale comparison marks', lambda: visible_marks() == ({}, {}))
            assert editor_bytes(right) == b'!' + new_text and new.read_bytes() == new_text
            post(main, WM_COMMAND, MYERS)
            wait_for(process, 'recompare unsaved text', lambda: mark(right, 0) == ADDED)
            post(right, SCI_UNDO)
            wait_for(process, 'undo restores buffer and clears stale marks', lambda:
                     editor_bytes(right) == new_text and visible_marks() == ({}, {}))
            post(main, WM_COMMAND, MYERS)
            wait_for(process, 'recompare identical snapshots of the original test', lambda:
                     visible_marks() == expected[MYERS])
            post(main, WM_COMMAND, CLEAR)
            wait_for(process, 'clear only the comparison marks', lambda: visible_marks() == ({}, {}))
            assert old.read_bytes() == old_text and new.read_bytes() == new_text
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {theme}: distinct Myers, Patience and Histogram results, navigation, edit invalidation and clear')


def test_selected_pair(exe):
    with TemporaryDirectory(prefix='notex-compare-pair-') as directory:
        root = Path(directory)
        paths = [root / name for name in ('old.txt', 'unrelated.txt', 'new.txt')]
        texts = [b'unchanged\r\nmodified\r\n', b'ignore me\n', b'unchanged\r\nmodified']
        for path, contents in zip(paths, texts):
            path.write_bytes(contents)
        process, main, editors, listings = open_app(exe, root, paths)
        try:
            editor, = editors()
            wait_for(process, 'open all three files', lambda: editor_bytes(editor) == texts[-1])
            listing, = listings()
            click_row(listing, 0)
            wait_for(process, 'select the explicit first file', lambda: editor_bytes(editor) == texts[0])
            post(main, WM_COMMAND, FIRST)
            click_row(listing, 2)
            wait_for(process, 'select the explicit second file', lambda: editor_bytes(editor) == texts[-1])
            post(main, WM_COMMAND, HISTOGRAM)
            wait_for(process, 'a missing final newline counts as a change', lambda:
                     len(editors()) == 2 and all(mark(view, 1) == MODIFIED for view in editors()))
            assert {editor_bytes(view) for view in editors()} == {texts[0], texts[-1]}
            assert all(mark(view, 0) == 0 for view in editors())
            click_row(listing, 1)
            wait_for(process, 'changing a compared tab clears old marks', lambda:
                     editor_bytes(editor) == texts[1] and all(mark(view, 1) == 0 for view in editors()))
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print('PASS explicit file pair, CRLF and final newline handling, switch cleanup')


def test_line_similarity(exe, theme):
    pairs = [
        (b'abcdef', b'uvwxyzf', False),
        (b'    abcde', b'    uvwxyz', False),
        (b'status=ready', b'status=failed', True),
        (b'abc-def-ghi', b'abc+def+ghi', True),
        (b'abcXX', b'abcYY', True),
        (b'abXXX', b'abYYY', False),
        ('설정: 제목=안녕 | 끝'.encode(), '설정: 제목=안녕하세요 | 끝'.encode(), True),
        (b'a', b'ab', True),
        (b'    ', b'\t', True),
        (b'', b'nonempty', False),
        (b'x' * 5000 + b'old', b'x' * 5000 + b'new', True),
        (b' ' * 5000 + b'abcde', b' ' * 5000 + b'uvwxyz', False),
    ]
    texts = [b''.join(f'anchor-{index}\n'.encode() + pair[side] + b'\n'
                      for index, pair in enumerate(pairs)) + b'footer\n'
             for side in range(2)]
    with TemporaryDirectory(prefix=f'notex-compare-similarity-{theme}-') as directory:
        root = Path(directory)
        (root / 'profile').mkdir()
        (root / 'profile' / 'editor-settings.json').write_text(
            f'{{"appearance":"{theme}"}}', encoding='utf-8')
        paths = [root / 'old.txt', root / 'new.txt']
        for path, text in zip(paths, texts):
            path.write_bytes(text)
        process, main, editors, _ = open_app(exe, root, paths)
        try:
            wait_for(process, 'similarity test files loaded', lambda:
                     editors() and editor_bytes(editors()[0]) == texts[1])
            expected = tuple({2 * index + 1: MODIFIED if related else marker
                              for index, (_, _, related) in enumerate(pairs)}
                             for marker in (DELETED, ADDED))

            def marked_views():
                views = sorted(editors(), key=lambda editor: bounds(editor).left)
                if len(views) != 2:
                    return None
                actual = tuple({row: value for row in range(2 * len(pairs) + 1)
                                if (value := mark(view, row))} for view in views)
                return views if actual == expected else None

            for command in (MYERS, PATIENCE, HISTOGRAM):
                post(main, WM_COMMAND, CLEAR)
                wait_for(process, 'previous similarity comparison cleared', lambda:
                         all(not mark(view, row) for view in editors()
                             for row in range(2 * len(pairs) + 1)))
                post(main, WM_COMMAND, command)
                views = wait_for(process, f'line similarity markers for {command}', marked_views)
                for side, view in enumerate(views):
                    assert editor_bytes(view) == texts[side]
                    offset = 0
                    for index, pair in enumerate(pairs):
                        offset += len(f'anchor-{index}\n'.encode())
                        if not pair[2]:
                            positions = (range(len(pair[side])) if len(pair[side]) < 100
                                         else (0, len(pair[side]) // 2, len(pair[side]) - 1))
                            assert all(not send(view, SCI_INDICATORVALUEAT, INLINE, offset + position)
                                       for position in positions)
                        offset += len(pair[side]) + 1
            assert all(path.read_bytes() == text for path, text in zip(paths, texts))
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {theme}: all algorithms reject incidental letters and indentation, preserve similar edits, Unicode and long lines')


def test_aligned_scroll(exe, count=5):
    with TemporaryDirectory(prefix='notex-compare-scroll-') as directory:
        root = Path(directory)
        old, new = root / 'old.txt', root / 'new.txt'
        rows = [f'row {index}\n' for index in range(150)]
        old.write_bytes(''.join(rows).encode())
        new.write_bytes(''.join(rows[:10] + ['inserted\n'] * count + rows[10:]).encode())
        process, main, editors, _ = open_app(exe, root, [old, new])
        try:
            wait_for(process, 'open comparison inputs', lambda:
                     editors() and editor_bytes(editors()[0]) == new.read_bytes())
            post(main, WM_COMMAND, HISTOGRAM)

            def aligned_editors():
                current = sorted(editors(), key=lambda editor: bounds(editor).left)
                return current if len(current) == 2 and mark(current[1], 10) == ADDED else None

            left, right = wait_for(process, 'comparison opens both inputs', aligned_editors)
            assert send(left, SCI_ANNOTATIONGETLINES, 9) == count
            assert send(left, SCI_VISIBLEFROMDOCLINE, 10) == send(right, SCI_VISIBLEFROMDOCLINE, 10 + count)
            display = count + 85
            post(right, SCI_SETFIRSTVISIBLELINE, display)
            wait_for(process, 'scroll to matching text across an inserted block', lambda:
                     send(right, SCI_GETFIRSTVISIBLELINE) == display and send(left, SCI_GETFIRSTVISIBLELINE) == display)
            assert send(left, SCI_DOCLINEFROMVISIBLE, display) == 85
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS synchronized vertical scrolling across {count} added lines')


def test_unmatched_alignment(exe, theme):
    texts = [
        b'header\nabcdef\nvalue=old\nremove-one\nremove-two\nfooter\n',
        b'header\nuvwxyzf\nvalue=new\nzzzzzzz\nfooter\n',
    ]
    with TemporaryDirectory(prefix=f'notex-compare-gaps-{theme}-') as directory:
        root = Path(directory)
        (root / 'profile').mkdir()
        (root / 'profile' / 'editor-settings.json').write_text(
            f'{{"appearance":"{theme}"}}', encoding='utf-8')
        paths = [root / 'old.txt', root / 'new.txt']
        for path, text in zip(paths, texts):
            path.write_bytes(text)
        process, main, editors, _ = open_app(exe, root, paths)
        try:
            wait_for(process, 'unmatched alignment inputs loaded', lambda:
                     editors() and editor_bytes(editors()[0]) == texts[1])
            for command in (MYERS, PATIENCE, HISTOGRAM):
                post(main, WM_COMMAND, CLEAR)
                wait_for(process, 'clear prior alignment', lambda:
                         all(not mark(view, 1) for view in editors()))
                post(main, WM_COMMAND, command)
                views = wait_for(process, 'unmatched rows marked', lambda:
                                 sorted(editors(), key=lambda view: bounds(view).left)
                                 if len(editors()) == 2 and all(mark(view, 1) for view in editors()) else None)
                left, right = views
                for view, other, rows in ((left, right, (1, 3, 4)), (right, left, (1, 3))):
                    for row in rows:
                        display = send(view, SCI_VISIBLEFROMDOCLINE, row)
                        opposite = send(other, SCI_DOCLINEFROMVISIBLE, display)
                        assert send(other, SCI_VISIBLEFROMDOCLINE, opposite) != display, (command, row)
                assert mark(left, 2) == mark(right, 2) == MODIFIED
                assert send(left, SCI_VISIBLEFROMDOCLINE, 2) == send(right, SCI_VISIBLEFROMDOCLINE, 2)
                assert send(left, SCI_VISIBLEFROMDOCLINE, 5) == send(right, SCI_VISIBLEFROMDOCLINE, 4)
                assert all(editor_bytes(view) == text for view, text in zip(views, texts))
            post(main, WM_COMMAND, CLEAR)
            wait_for(process, 'clear all display-only gaps', lambda:
                     all(not mark(view, 1) and all(send(view, SCI_ANNOTATIONGETLINES, row) == 0
                                                 for row in range(7)) for view in views))
            assert all(path.read_bytes() == text for path, text in zip(paths, texts))
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {theme}: every unmatched line faces a blank row, modified lines and following anchors align')


def line_screen_y(view, row):
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous
    try:
        position = send(view, SCI_POSITIONFROMLINE, row)
        return bounds(view).top + send(view, SCI_POINTYFROMPOSITION, 0, position)
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def test_leading_alignment(exe, theme, count=3):
    common = b''.join(f'common row {index}\n'.encode() for index in range(100))
    extra = b''.join(f'prefix {index}\n'.encode() for index in range(count))
    for longer in (0, 1):
        with TemporaryDirectory(prefix=f'notex-compare-prefix-{theme}-') as directory:
            root = Path(directory)
            (root / 'profile').mkdir()
            (root / 'profile' / 'editor-settings.json').write_text(
                f'{{"appearance":"{theme}"}}', encoding='utf-8')
            texts = [common, common]
            texts[longer] = extra + common
            paths = [root / 'old.txt', root / 'new.txt']
            for path, text in zip(paths, texts):
                path.write_bytes(text)
            process, main, editors, _ = open_app(exe, root, paths)
            try:
                wait_for(process, 'prefix alignment inputs loaded', lambda:
                         editors() and editor_bytes(editors()[0]) == texts[1])
                for command in (MYERS, PATIENCE, HISTOGRAM):
                    post(main, WM_COMMAND, CLEAR)
                    wait_for(process, 'clear previous prefix comparison', lambda:
                             all(not mark(view, 0) for view in editors()))
                    post(main, WM_COMMAND, command)
                    views = wait_for(process, 'leading changes highlighted', lambda:
                                     sorted(editors(), key=lambda view: bounds(view).left)
                                     if len(editors()) == 2 and any(mark(view, 0) for view in editors()) else None)
                    short, long = views[1 - longer], views[longer]
                    if count == 3:
                        wait_for(process, 'first common lines align below leading blank rows', lambda:
                                 line_screen_y(short, 0) == line_screen_y(long, count))
                        assert line_screen_y(short, 0) - line_screen_y(long, 0) == count * send(short, SCI_TEXTHEIGHT)
                        if command == MYERS:
                            for zoom in (2, 0):
                                send(short, 2373, zoom)
                                send(long, 2373, zoom)
                                wait_for(process, 'leading blanks follow the editor zoom', lambda:
                                         line_screen_y(short, 0) == line_screen_y(long, count))
                    delta = 120 * (count // 3)
                    post(short, WM_MOUSEWHEEL, ((-delta & 0xFFFF) << 16))
                    wait_for(process, 'scroll into leading blank rows from the shorter pane', lambda:
                             send(long, SCI_GETFIRSTVISIBLELINE) == count)
                    assert line_screen_y(short, 0) == line_screen_y(long, count)
                    post(short, WM_MOUSEWHEEL, delta << 16)
                    wait_for(process, 'scroll back restores the leading blank rows', lambda:
                             send(long, SCI_GETFIRSTVISIBLELINE) == 0)
                    if count == 3:
                        assert line_screen_y(short, 0) == line_screen_y(long, count)
                    assert all(editor_bytes(view) == text for view, text in zip(views, texts))
                post(main, WM_COMMAND, CLEAR)
                wait_for(process, 'closing compare removes leading view padding', lambda:
                         not mark(long, 0) and line_screen_y(short, 0) == line_screen_y(long, 0))
                assert all(path.read_bytes() == text for path, text in zip(paths, texts))
                close_app(process, main)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
    print(f'PASS {theme}: {count} leading additions and deletions have blank rows, wheel scrolling and cleanup preserve documents')


def test_visual_changes(exe, theme):
    with TemporaryDirectory(prefix=f'notex-compare-detail-{theme}-') as directory:
        root = Path(directory)
        profile = root / 'profile'
        profile.mkdir()
        (profile / 'editor-settings.json').write_text(f'{{"appearance":"{theme}"}}', encoding='utf-8')
        old, new = root / 'old.txt', root / 'new.txt'
        old_text = 'header\nremove block\nkeep-a\nvalue=old | label=안녕 | end\nkeep-b\nmoved payload\nkeep-c\nkeep-d\nfooter\n'.encode()
        new_text = 'header\nkeep-a\nvalue=new | label=안녕! | end\nkeep-b\nkeep-c\nkeep-d\nmoved payload\ninsert block\nfooter\n'.encode()
        old.write_bytes(old_text)
        new.write_bytes(new_text)
        process, main, editors, _ = open_app(exe, root, [old, new])
        try:
            wait_for(process, 'open test documents', lambda:
                     editors() and editor_bytes(editors()[0]) == new_text)
            post(main, WM_COMMAND, MYERS)

            def moved_lines():
                views = sorted(editors(), key=lambda editor: bounds(editor).left)
                return views if len(views) == 2 and mark(views[0], 5) == MOVED and mark(views[1], 6) == MOVED else None

            left, right = wait_for(process, 'both ends of the moved line are highlighted', moved_lines)
            assert mark(left, 1) == DELETED and mark(right, 7) == ADDED
            assert mark(left, 3) == mark(right, 2) == MODIFIED
            assert send(right, SCI_ANNOTATIONGETLINES, 0) == 1
            assert send(left, SCI_VISIBLEFROMDOCLINE, 2) == send(right, SCI_VISIBLEFROMDOCLINE, 1)
            assert send(left, SCI_VISIBLEFROMDOCLINE, 8) == send(right, SCI_VISIBLEFROMDOCLINE, 8)

            def inline(view, position):
                return send(view, SCI_INDICATORVALUEAT, INLINE, position)

            for view, contents, token in ((left, old_text, b'old'), (right, new_text, b'new')):
                start = contents.index(token)
                assert not inline(view, start - 1) and not inline(view, start + len(token))
                assert all(inline(view, index) for index in range(start, start + len(token)))
                assert not inline(view, contents.index('안녕'.encode()))
            assert inline(right, new_text.index(b'!'))
            assert editor_bytes(left) == old_text and editor_bytes(right) == new_text

            # Insert a newline before an annotation anchor and verify cleanup
            # follows the annotation's shifted position.
            post(right, SCI_GOTOPOS, 0)
            post(right, WM_CHAR, 13)
            wait_for(process, 'editing removes alignment and highlights', lambda:
                     send(right, SCI_ANNOTATIONGETVISIBLE) == 0 and mark(left, 5) == 0
                     and not inline(left, old_text.index(b'old')))
            assert all(send(right, SCI_ANNOTATIONGETLINES, row) == 0 for row in range(10))
            post(right, SCI_UNDO)
            wait_for(process, 'undo the test edit', lambda: editor_bytes(right) == new_text)
            annotation = b'Annotation supplied by another tool'
            set_annotation(process, right, 0, annotation)
            send(right, SCI_ANNOTATIONSETVISIBLE, 1)
            post(main, WM_COMMAND, MYERS)
            wait_for(process, 'compare with existing annotations', moved_lines)
            assert send(right, SCI_ANNOTATIONGETTEXT, 0) == len(annotation)
            post(main, WM_COMMAND, CLEAR)
            wait_for(process, 'clear compare without removing existing annotations', lambda: mark(left, 5) == 0)
            assert send(right, SCI_ANNOTATIONGETVISIBLE) == 1
            assert send(right, SCI_ANNOTATIONGETTEXT, 0) == len(annotation)
            assert old.read_bytes() == old_text and new.read_bytes() == new_text
            close_app(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    print(f'PASS {theme}: virtual gaps, moved lines, Unicode inline changes and edit cleanup')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    executable = parser.parse_args().executable.resolve(strict=True)
    for appearance in ('light', 'dark'):
        test_comparison_tab(executable, appearance)
        test_close_comparison_file(executable, appearance)
        test_unmatched_alignment(executable, appearance)
        test_leading_alignment(executable, appearance)
        test_leading_alignment(executable, appearance, 300)
        test_line_similarity(executable, appearance)
        test_algorithms(executable, appearance)
        test_visual_changes(executable, appearance)
    test_selected_pair(executable)
    test_aligned_scroll(executable)
    test_aligned_scroll(executable, 5000)
