"""Verify built-in tab groups and logical workspace edits in a private x64 profile.

All filesystem targets are temporary. Logical rename/remove/drag must not change
their bytes, names, or existence. No plugin docking or project models are replaced.
"""
import argparse
import ctypes
from ctypes import wintypes
from contextlib import contextmanager
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from native_app_smoke import WM_CLOSE, WM_COMMAND, WM_SETTEXT, editor_bytes, post, send, user32, wait_for as original_wait_for, windows
from native_document_sidebar_smoke import bounds, kernel32

WM_KEYDOWN = 0x100
WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MBUTTONUP = 0x201, 0x202, 0x200, 0x208
TCM_GETITEMCOUNT, TCM_GETITEMRECT, TCM_GETCURSEL, TCM_GETITEMW = 0x1304, 0x130A, 0x130B, 0x133C
TVM_GETNEXTITEM, TVM_SELECTITEM, TVM_GETITEMRECT, TVM_GETITEMW = 0x110A, 0x110B, 0x1104, 0x113E
TVGN_ROOT, TVGN_NEXT, TVGN_CHILD, TVGN_CARET, TVGN_DROPHILITE = 0, 1, 4, 9, 8
ALL = ['workspace', 'documents', 'functions', 'markdown', 'document_map', 'clipboard', 'characters', 'project_1', 'project_2', 'project_3']


class Item(ctypes.Structure):
    _fields_ = [('mask', wintypes.UINT), ('item', ctypes.c_ssize_t), ('state', wintypes.UINT),
                ('state_mask', wintypes.UINT), ('text', ctypes.c_void_p), ('text_size', ctypes.c_int),
                ('image', ctypes.c_int), ('selected_image', ctypes.c_int), ('children', ctypes.c_int),
                ('data', ctypes.c_ssize_t)]


class TabItem(ctypes.Structure):
    _fields_ = [('mask', wintypes.UINT), ('state', wintypes.UINT), ('state_mask', wintypes.UINT),
                ('text', ctypes.c_void_p), ('text_size', ctypes.c_int), ('image', ctypes.c_int),
                ('data', ctypes.c_ssize_t)]


class GuiThread(ctypes.Structure):
    _fields_ = [('size', wintypes.DWORD), ('flags', wintypes.DWORD),
                ('active', wintypes.HWND), ('focus', wintypes.HWND), ('capture', wintypes.HWND),
                ('menu', wintypes.HWND), ('move_size', wintypes.HWND), ('caret', wintypes.HWND),
                ('caret_rect', wintypes.RECT)]


class TreeHit(ctypes.Structure):
    _fields_ = [('point', wintypes.POINT), ('flags', wintypes.UINT), ('item', ctypes.c_ssize_t)]


class ControlSnapshotChanged(AssertionError):
    pass


user32.ScreenToClient.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.ClientToScreen.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.GetGUIThreadInfo.argtypes = [wintypes.DWORD, ctypes.POINTER(GuiThread)]
user32.GetGUIThreadInfo.restype = wintypes.BOOL
user32.mouse_event.argtypes = [wintypes.DWORD, wintypes.DWORD, wintypes.DWORD, wintypes.DWORD, ctypes.c_size_t]
user32.WindowFromPoint.argtypes = [wintypes.POINT]
user32.WindowFromPoint.restype = wintypes.HWND
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.SetForegroundWindow.restype = wintypes.BOOL
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetDoubleClickTime.restype = wintypes.UINT
last_tree_press = 0.0


@contextmanager
def physical_coordinates():
    # Common-control item rectangles are in the target's physical pixels.
    # Keep screen bounds, cursor coordinates and posted positions in that same
    # space rather than mixing them with DPI-virtualized Python coordinates.
    previous = user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    assert previous, 'Could not enable per-monitor physical test coordinates'
    try:
        yield
    finally:
        user32.SetThreadDpiAwarenessContext(previous)


def window_description(window):
    title, kind = ctypes.create_unicode_buffer(2048), ctypes.create_unicode_buffer(128)
    user32.GetWindowTextW(window, title, len(title))
    user32.GetClassNameW(window, kind, len(kind))
    return dict(window=window, title=title.value, kind=kind.value,
                control_id=user32.GetDlgCtrlID(window), enabled=bool(user32.IsWindowEnabled(window)))


def wait_for(process, description, predicate):
    try:
        return original_wait_for(process, description, predicate)
    except AssertionError:
        observed = []
        for window in windows(process):
            entry = window_description(window)
            if entry['kind'] == '#32770':
                entry['contents'] = [window_description(child) for child in windows(process, parent=window)
                                     if window_description(child)['kind'].lower() in ('button', 'static')]
            observed.append(entry)
        print(json.dumps(dict(wait=description, windows=observed), ensure_ascii=False), file=sys.stderr, flush=True)
        raise


def dialog_command(process, dialog, command):
    # MessageBox can become visible before its button has been created. Wait
    # for the actual enabled control, then deliver its normal command source.
    button = wait_for(process, 'dialog command button ready', lambda:
                      (button := user32.GetDlgItem(dialog, command)) and
                      user32.IsWindowVisible(button) and user32.IsWindowEnabled(button) and button)
    post(dialog, WM_COMMAND, command, button)


def acknowledge(process, main, dialog):
    def ready():
        buttons = [button for button in windows(process, parent=dialog, class_name='Button')
                   if user32.IsWindowEnabled(button)]
        standard = user32.GetDlgItem(dialog, 1)
        if standard in buttons:
            return standard
        return buttons[0] if len(buttons) == 1 else None
    button = wait_for(process, 'sole enabled error acknowledgement button', ready)
    post(dialog, WM_COMMAND, user32.GetDlgCtrlID(button), button)
    wait_for(process, 'dialog acknowledged and main enabled', lambda:
             not user32.IsWindowVisible(dialog) and user32.IsWindowEnabled(main))


class Remote:
    def __init__(self, process):
        self.process = kernel32.OpenProcess(0x38, False, process.pid)
        assert self.process
        self.memory = kernel32.VirtualAllocEx(self.process, None, 8192, 0x3000, 4)
        assert self.memory

    def close(self):
        kernel32.VirtualFreeEx(self.process, self.memory, 0, 0x8000)
        kernel32.CloseHandle(self.process)

    def put(self, offset, value):
        assert kernel32.WriteProcessMemory(self.process, self.memory + offset, ctypes.byref(value), ctypes.sizeof(value), None)

    def get(self, offset, value):
        assert kernel32.ReadProcessMemory(self.process, self.memory + offset, ctypes.byref(value), ctypes.sizeof(value), None)
        return value

    def label(self, window, item, tab=False):
        text = ctypes.create_unicode_buffer(1024)
        self.put(256, text)
        value = TabItem(mask=1, text=self.memory + 256, text_size=1024) if tab else Item(mask=1, item=item, text=self.memory + 256, text_size=1024)
        self.put(0, value)
        if not send(window, TCM_GETITEMW if tab else TVM_GETITEMW, item if tab else 0, self.memory):
            raise ControlSnapshotChanged('Native item changed while reading a control snapshot')
        return self.get(256, text).value

    def rectangle(self, window, item, tab=False):
        if tab:
            self.put(0, wintypes.RECT())
        else:
            raw = ctypes.create_string_buffer(16)
            struct.pack_into('<q', raw, 0, item)
            self.put(0, raw)
        assert send(window, TCM_GETITEMRECT if tab else TVM_GETITEMRECT, item if tab else 1, self.memory)
        return self.get(0, wintypes.RECT())


def packed(x, y):
    return (x & 0xffff) | ((y & 0xffff) << 16)


def tabs(remote, control):
    deadline = monotonic() + 2
    while True:
        count = send(control, TCM_GETITEMCOUNT)
        try:
            labels = [remote.label(control, index, True) for index in range(count)]
            if send(control, TCM_GETITEMCOUNT) == count:
                return labels
        except ControlSnapshotChanged:
            if monotonic() >= deadline:
                raise
        if monotonic() >= deadline:
            raise ControlSnapshotChanged('Tab control did not provide a stable snapshot')
        sleep(0.02)


def row_point(rectangle):
    return wintypes.POINT(rectangle.left + min(30, max(3, (rectangle.right - rectangle.left) // 2)), (rectangle.top + rectangle.bottom) // 2)


def click_tab(process, remote, control, title):
    index = tabs(remote, control).index(title)
    point = row_point(remote.rectangle(control, index, True))
    post(control, WM_LBUTTONDOWN, 1, packed(point.x, point.y))
    post(control, WM_LBUTTONUP, 0, packed(point.x, point.y))
    wait_for(process, f'{title} selected', lambda: send(control, TCM_GETCURSEL) == index)


def gui_thread(window):
    pid = wintypes.DWORD()
    thread = user32.GetWindowThreadProcessId(window, ctypes.byref(pid))
    info = GuiThread(size=ctypes.sizeof(GuiThread))
    assert user32.GetGUIThreadInfo(thread, ctypes.byref(info))
    return info


def cursor(window, point):
    screen = wintypes.POINT(point.x, point.y)
    assert user32.ClientToScreen(window, ctypes.byref(screen))
    assert user32.SetCursorPos(screen.x, screen.y)
    return screen


def drag_tab(process, remote, source, title, destination, before=None, cancel=False, cancel_mode=False):
    origin = row_point(remote.rectangle(source, tabs(remote, source).index(title), True))
    target = row_point(remote.rectangle(destination, tabs(remote, destination).index(before), True)) if before else wintypes.POINT(bounds(destination).right - bounds(destination).left - 12, 12)
    assert 0 <= origin.x < bounds(source).right - bounds(source).left, 'Drag source tab is scrolled outside its control'
    assert 0 <= target.x < bounds(destination).right - bounds(destination).left, 'Drop tab is scrolled outside its control'
    cursor(source, origin)
    send(source, WM_LBUTTONDOWN, 1, packed(origin.x, origin.y))
    screen = cursor(destination, target)
    relative = wintypes.POINT(screen.x, screen.y)
    assert user32.ScreenToClient(source, ctypes.byref(relative))
    if before:
        hit = (ctypes.c_int * 3)(target.x, target.y, 0)
        remote.put(128, hit)
        print(json.dumps(dict(drag_title=title, before=before, tabs=tabs(remote, destination),
                              origin=[origin.x, origin.y], target=[target.x, target.y],
                              target_screen=[screen.x, screen.y],
                              hit=send(destination, 0x130D, 0, remote.memory + 128))), flush=True)
    post(source, WM_MOUSEMOVE, 1, packed(relative.x, relative.y))
    wait_for(process, 'tab drag owns capture and keyboard focus', lambda:
             gui_thread(source).focus == source and gui_thread(source).capture == source)
    if cancel_mode:
        post(source, 0x001F)  # WM_CANCELMODE, including capture cleanup
    elif cancel:
        post(source, WM_KEYDOWN, 0x1B)
    else:
        post(source, WM_LBUTTONUP, 0, packed(relative.x, relative.y))
    wait_for(process, 'tab drag capture released', lambda: gui_thread(source).capture != source)


def widen_right_group(process, main, remote, control):
    rectangle = bounds(control)
    point = wintypes.POINT(rectangle.left - 2, rectangle.top + 10)
    assert user32.ScreenToClient(main, ctypes.byref(point))
    cursor(main, point)
    send(main, WM_LBUTTONDOWN, 1, packed(point.x, point.y))
    wait_for(process, 'right panel splitter captured', lambda: gui_thread(main).capture == main)
    point.x -= 240
    cursor(main, point)
    post(main, WM_MOUSEMOVE, 1, packed(point.x, point.y))
    post(main, WM_LBUTTONUP, 0, packed(point.x, point.y))
    wait_for(process, 'right panel splitter released and widened', lambda:
             gui_thread(main).capture != main and bounds(control).right - bounds(control).left > rectangle.right - rectangle.left)
    wait_for(process, 'both reorder tabs visible', lambda:
             all(0 <= row_point(remote.rectangle(control, index, True)).x < bounds(control).right - bounds(control).left
                 for index in range(send(control, TCM_GETITEMCOUNT))))


def tree_items(remote, tree):
    output = {}

    def visit(item):
        while item:
            output[remote.label(tree, item)] = item
            visit(send(tree, TVM_GETNEXTITEM, TVGN_CHILD, item))
            item = send(tree, TVM_GETNEXTITEM, TVGN_NEXT, item)

    visit(send(tree, TVM_GETNEXTITEM, TVGN_ROOT))
    return output


def select_tree(process, remote, tree, item):
    send(tree, 0x1114, 0, item)  # TVM_ENSUREVISIBLE
    rectangle = remote.rectangle(tree, item)
    point = row_point(rectangle)
    print(json.dumps(dict(select_item=item, label=remote.label(tree, item),
                          row=[rectangle.left, rectangle.top, rectangle.right, rectangle.bottom],
                          tree=[bounds(tree).left, bounds(tree).top, bounds(tree).right, bounds(tree).bottom],
                          focus=gui_thread(tree).focus, capture=gui_thread(tree).capture)), flush=True)
    cursor(tree, point)
    post(tree, WM_LBUTTONDOWN, 1, packed(point.x, point.y))
    post(tree, WM_LBUTTONUP, 0, packed(point.x, point.y))
    try:
        wait_for(process, 'workspace row selected and focused', lambda:
                 send(tree, TVM_GETNEXTITEM, TVGN_CARET) == item and gui_thread(tree).focus == tree)
    except AssertionError:
        actual = send(tree, TVM_GETNEXTITEM, TVGN_CARET)
        hit = TreeHit(point=point)
        remote.put(128, hit)
        send(tree, 0x1111, 0, remote.memory + 128)
        hit = remote.get(128, hit)
        print(json.dumps(dict(expected=item, actual=actual, actual_label=remote.label(tree, actual) if actual else None,
                              tree_hwnd=tree, focus=gui_thread(tree).focus, active=gui_thread(tree).active,
                              foreground=user32.GetForegroundWindow(), hit=hit.item, flags=hit.flags)), flush=True)
        raise


def drag_tree(process, remote, tree, source, destination, cancel=False, invalid=None, cancel_mode=False):
    global last_tree_press
    entries = tree_items(remote, tree)
    origin = row_point(remote.rectangle(tree, entries[source]))
    target = row_point(remote.rectangle(tree, entries[destination]))
    owner = user32.GetParent(tree)
    user32.SetForegroundWindow(owner)
    send(tree, 0x1114, 0, entries[source])
    screen = cursor(tree, origin)
    wait_for(process, 'unoccluded virtual drag source', lambda: user32.WindowFromPoint(screen) == tree)
    if user32.GetForegroundWindow() != owner:
        # The activation click may be consumed by the native parent. Complete
        # it before the separate gesture that must enter TreeView DragDetect.
        user32.mouse_event(0x0002, 0, 0, 0, 0)
        user32.mouse_event(0x0004, 0, 0, 0, 0)
        last_tree_press = monotonic()
    wait_for(process, 'virtual drag host foreground', lambda: user32.GetForegroundWindow() == owner)
    # Consecutive canceled gestures can start on the same tree row. Separate
    # them by the system double-click interval so a drag starts with DOWN.
    delay = last_tree_press + user32.GetDoubleClickTime() / 1000 + 0.05 - monotonic()
    if delay > 0:
        sleep(delay)
    # Native TreeView enters its own DragDetect loop, which checks real button
    # state. Posted WM_* flags alone cannot begin that tracking gesture.
    user32.mouse_event(0x0002, 0, 0, 0, 0)
    last_tree_press = monotonic()
    try:
        wait_for(process, 'native tree pressed capture', lambda: gui_thread(tree).capture == tree)
        cursor(tree, target)
        post(tree, WM_MOUSEMOVE, 1, packed(target.x, target.y))
        wait_for(process, 'virtual drag captured by owner', lambda: gui_thread(tree).capture == user32.GetParent(tree))
        post(tree, WM_MOUSEMOVE, 1, packed(target.x, target.y))
        wait_for(process, 'valid virtual drop highlight', lambda: send(tree, TVM_GETNEXTITEM, TVGN_DROPHILITE) == entries[destination])
        if invalid:
            target = row_point(remote.rectangle(tree, entries[invalid]))
            cursor(tree, target)
            post(tree, WM_MOUSEMOVE, 1, packed(target.x, target.y))
            wait_for(process, 'cycle target rejected', lambda: send(tree, TVM_GETNEXTITEM, TVGN_DROPHILITE) == 0)
        if cancel_mode:
            post(user32.GetParent(tree), 0x001F)
        elif cancel:
            post(tree, WM_KEYDOWN, 0x1B)
    finally:
        user32.mouse_event(0x0004, 0, 0, 0, 0)
    wait_for(process, 'virtual drag capture released', lambda: not gui_thread(tree).capture)


def read_bytes(path):
    deadline = monotonic() + 2
    while True:
        try:
            return path.read_bytes()
        except (PermissionError, FileNotFoundError):
            # ReplaceFile briefly holds the destination without sharing. Never
            # substitute data or retry malformed content after a successful read.
            if monotonic() >= deadline:
                raise
            sleep(0.02)


def read_json(path):
    return json.loads(read_bytes(path).decode('utf-8'))


def node(model, identity):
    pending = list(model['nodes'])
    while pending:
        value = pending.pop()
        if value['id'] == identity:
            return value
        pending.extend(value.get('children', []))
    return None


def rename(process, remote, tree, value, accept=True, expect_focus=True):
    assert gui_thread(tree).focus == tree, 'F2 must start in the workspace tree'
    post(tree, WM_KEYDOWN, 0x71)
    dialog = wait_for(process, 'virtual rename dialog', lambda: windows(process, class_name='#32770', title='Rename Virtual Entry'))[0]
    text = ctypes.create_unicode_buffer(value)
    assert send(user32.GetDlgItem(dialog, 1000), WM_SETTEXT, 0, ctypes.addressof(text))
    dialog_command(process, dialog, 1 if accept else 2)
    wait_for(process, 'virtual rename closed', lambda: not user32.IsWindowVisible(dialog))
    if expect_focus:
        wait_for(process, 'workspace keyboard focus restored after rename', lambda:
                 gui_thread(tree).focus == tree and user32.IsWindowEnabled(user32.GetParent(tree)))


def launch(executable, directory, profile, document):
    process = subprocess.Popen([str(executable), '--multi-instance', '--profile', str(profile), '--', str(document)], cwd=directory)
    main = wait_for(process, 'main window', lambda: windows(process, class_name='notex'))[0]
    remote = Remote(process)
    groups = [user32.GetDlgItem(main, 32305 + index) for index in range(3)]
    # The profile's open Markdown panel shows nothing by itself: a preview belongs to a document.
    wait_for(process, 'built-in group tab controls', lambda:
             all(groups) and all(send(group, TCM_GETITEMCOUNT) for group in groups[:2]))
    assert send(groups[2], TCM_GETITEMCOUNT) == 0, 'A document shows a preview it did not open'
    return process, main, remote, groups


def finish(process, main, remote):
    remote.close()
    post(main, WM_CLOSE)
    try:
        assert process.wait(timeout=15) == 0
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=5)


@physical_coordinates()
def verify(executable, workspace=None):
    with TemporaryDirectory(prefix='notex-builtin-workspace-', dir=workspace) as temporary:
        root = Path(temporary)
        profile = root / 'profile'
        profile.mkdir()
        host = root / 'host.md'
        host.write_bytes(b'# Host\r\n')
        linked = root / 'linked.md'
        linked_bytes = b'# Referenced document\r\nunchanged bytes\r\n'
        linked.write_bytes(linked_bytes)
        grouping = profile / 'builtin-panel-groups.json'
        grouping.write_text(json.dumps(dict(version=1, groups=[['workspace', 'documents', 'project_1', 'project_2', 'project_3'], ['functions', 'document_map', 'clipboard', 'characters'], ['markdown']], selected=['workspace', 'functions', 'markdown'], open=['workspace', 'documents', 'functions', 'markdown'])), encoding='utf-8')
        logical = profile / 'workspace-virtual-items.json'
        units = list(struct.unpack('<' + 'H' * (len(str(linked).encode('utf-16-le')) // 2), str(linked).encode('utf-16-le')))
        logical.write_text(json.dumps(dict(version=1, next_id=5, nodes=[dict(id=1, kind='group', name='Group A', children=[dict(id=3, kind='group', name='Subtree', children=[dict(id=4, kind='file', name='Reference alias', path_utf16=units)])]), dict(id=2, kind='group', name='Group B', children=[])], expanded=[1, 2, 3], selected=4, root_expanded=True)), encoding='utf-8')
        original_cursor = wintypes.POINT()
        assert user32.GetCursorPos(ctypes.byref(original_cursor))
        try:
            process, main, remote, groups = launch(executable, root, profile, host)
            try:
                tree = wait_for(process, 'workspace visible', lambda: windows(process, parent=main, class_name='SysTreeView32', title='Folder as Workspace'))[0]
                functions = windows(process, parent=main, class_name='SysTreeView32', title='Function List')[0]
                assert user32.GetParent(tree) == main and user32.GetParent(functions) == main
                assert tabs(remote, groups[0]) == ['Workspace', 'Document List']
                saved_grouping = read_bytes(grouping)
                external_grouping = saved_grouping + b'\n '
                grouping.write_bytes(external_grouping)
                point = row_point(remote.rectangle(groups[0], 0, True))
                post(groups[0], WM_MBUTTONUP, 0, packed(point.x, point.y))
                dialog = wait_for(process, 'panel sidecar conflict error', lambda: windows(process, class_name='#32770', title='Built-in Panels'))[0]
                acknowledge(process, main, dialog)
                assert read_bytes(grouping) == external_grouping
                assert user32.IsWindowVisible(tree), 'Failed save closed the panel'
                assert 'Workspace' in tabs(remote, groups[0])
                # Resolve this injected conflict to continue testing real edits.
                grouping.write_bytes(saved_grouping)
                click_tab(process, remote, groups[0], 'Document List')
                wait_for(process, 'inactive workspace hidden', lambda: not user32.IsWindowVisible(tree))
                click_tab(process, remote, groups[0], 'Workspace')
                before = read_bytes(grouping)
                drag_tab(process, remote, groups[0], 'Workspace', groups[1], cancel=True)
                assert read_bytes(grouping) == before, 'Canceled tab move changed layout'
                drag_tab(process, remote, groups[0], 'Workspace', groups[1], cancel_mode=True)
                assert read_bytes(grouping) == before, 'Canceled capture committed tab move'
                drag_tab(process, remote, groups[0], 'Workspace', groups[1])
                wait_for(process, 'workspace moved right', lambda: 'workspace' in read_json(grouping)['groups'][1])
                assert user32.GetParent(tree) == main and user32.GetParent(functions) == main
                wait_for(process, 'function list hidden behind workspace tab', lambda: not user32.IsWindowVisible(functions) and user32.IsWindowVisible(tree))
                assert bounds(tree).top >= bounds(groups[1]).bottom, 'Built-in tab overlaps its content'
                # Native tabs auto-scroll the selected tab in a narrow group.
                # Widen its actual saved splitter before targeting both titles.
                widen_right_group(process, main, remote, groups[1])
                drag_tab(process, remote, groups[1], 'Workspace', groups[1], before='Function List')
                print(json.dumps(dict(after_reorder=read_json(grouping), tabs=tabs(remote, groups[1]))), flush=True)
                wait_for(process, 'tab reorder persisted', lambda: read_json(grouping)['groups'][1][0] == 'workspace')
                point = row_point(remote.rectangle(groups[1], 0, True))
                post(groups[1], WM_MBUTTONUP, 0, packed(point.x, point.y))
                wait_for(process, 'workspace tab closed', lambda: 'workspace' not in read_json(grouping)['open'])
                post(main, WM_COMMAND, 411)
                wait_for(process, 'workspace reopened in moved group', lambda: 'workspace' in read_json(grouping)['open'] and user32.IsWindowVisible(tree))
                drag_tree(process, remote, tree, 'Subtree', 'Group B')
                wait_for(process, 'logical subtree moved', lambda: [value['id'] for value in node(read_json(logical), 2)['children']] == [3])
                assert 3 in read_json(logical)['expanded'] and node(read_json(logical), 4)['path_utf16'] == units
                before = read_bytes(logical)
                drag_tree(process, remote, tree, 'Subtree', 'Group A', cancel=True)
                assert read_bytes(logical) == before, 'Escape committed a virtual drag'
                drag_tree(process, remote, tree, 'Subtree', 'Group A', cancel_mode=True)
                assert read_bytes(logical) == before, 'Capture cancellation committed a virtual drag'
                entries = tree_items(remote, tree)
                select_tree(process, remote, tree, entries['Group B'])
                wait_for(process, 'group B selected', lambda: read_json(logical)['selected'] == 2)
                before = read_bytes(logical)
                drag_tree(process, remote, tree, 'Group B', 'Group A', invalid='Subtree')
                assert read_bytes(logical) == before, 'Cycle drop changed logical workspace'
                entries = tree_items(remote, tree)
                select_tree(process, remote, tree, entries['Subtree'])
                wait_for(process, 'subtree selected', lambda: read_json(logical)['selected'] == 3)
                before = read_bytes(logical)
                rename(process, remote, tree, 'Canceled name', False)
                assert read_bytes(logical) == before
                rename(process, remote, tree, 'Renamed subtree')
                wait_for(process, 'logical rename persisted', lambda: node(read_json(logical), 3)['name'] == 'Renamed subtree')
                entries = tree_items(remote, tree)
                select_tree(process, remote, tree, entries['Reference alias'])
                rename(process, remote, tree, 'Renamed alias')
                wait_for(process, 'file alias renamed', lambda: node(read_json(logical), 4)['name'] == 'Renamed alias')
                assert linked.read_bytes() == linked_bytes and host.exists()
            finally:
                finish(process, main, remote)
            process, main, remote, groups = launch(executable, root, profile, host)
            try:
                tree = wait_for(process, 'restored workspace', lambda: windows(process, parent=main, class_name='SysTreeView32', title='Folder as Workspace'))[0]
                assert read_json(grouping)['groups'][1][0] == 'workspace'
                entries = tree_items(remote, tree)
                assert 'Renamed subtree' in entries and 'Renamed alias' in entries
                assert node(read_json(logical), 2)['children'][0]['id'] == 3
                select_tree(process, remote, tree, entries['Renamed alias'])
                post(tree, WM_KEYDOWN, 0x0D)
                editor = windows(process, parent=main, class_name='Scintilla')[0]
                wait_for(process, 'file reference opened', lambda: editor_bytes(editor) == linked_bytes)
                wait_for(process, 'opening a reference focuses its editor', lambda: gui_thread(tree).focus == editor)
                select_tree(process, remote, tree, entries['Renamed alias'])
                post(tree, WM_KEYDOWN, 0x2E)
                dialog = wait_for(process, 'logical removal confirmation', lambda: windows(process, class_name='#32770', title='Remove Virtual Entry'))[0]
                dialog_command(process, dialog, 7)
                wait_for(process, 'removal canceled', lambda: not user32.IsWindowVisible(dialog))
                wait_for(process, 'workspace keyboard focus restored after removal canceled', lambda:
                         gui_thread(tree).focus == tree and user32.IsWindowEnabled(main))
                assert node(read_json(logical), 4) is not None
                post(tree, WM_KEYDOWN, 0x2E)
                dialog = wait_for(process, 'logical removal confirmation', lambda: windows(process, class_name='#32770', title='Remove Virtual Entry'))[0]
                dialog_command(process, dialog, 6)
                wait_for(process, 'reference removed only from model', lambda: node(read_json(logical), 4) is None)
                wait_for(process, 'workspace keyboard focus restored after removal', lambda:
                         gui_thread(tree).focus == tree and user32.IsWindowEnabled(main))
                assert linked.read_bytes() == linked_bytes
                # Simulate a concurrent instance changing the sidecar. A failed
                # save must retain its bytes and roll back the staged tree edit.
                entries = tree_items(remote, tree)
                select_tree(process, remote, tree, entries['Renamed subtree'])
                external = read_bytes(logical) + b'\n '
                logical.write_bytes(external)
                rename(process, remote, tree, 'Must not commit', expect_focus=False)
                dialog = wait_for(process, 'sidecar conflict error', lambda: windows(process, class_name='#32770'))[0]
                acknowledge(process, main, dialog)
                assert read_bytes(logical) == external
                assert 'Renamed subtree' in tree_items(remote, tree)
                assert 'Must not commit' not in tree_items(remote, tree)
                assert linked.read_bytes() == linked_bytes
            finally:
                finish(process, main, remote)
        finally:
            user32.SetCursorPos(original_cursor.x, original_cursor.y)
        print('PASS built-in panel select/move/reorder/close/cancel/restart and virtual subtree/alias/cycle/Escape/remove/persistence; referenced files unchanged')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('--workspace', type=Path)
    args = parser.parse_args()
    if ctypes.sizeof(ctypes.c_void_p) != 8:
        parser.error('Windows x64 Python required')
    verify(args.executable.resolve(strict=True), args.workspace)
