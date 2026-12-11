"""Actual Windows style controls, transactional preview, fonts and locale/RTL.

Uses isolated profiles and documents; run only after root grants GUI validation.
"""
import argparse
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
import tempfile
import xml.etree.ElementTree as ET

from native_app_smoke import (
    CLONE_TO_OTHER_VIEW, SCI_COLOURISE, SCI_GETDOCPOINTER, SCI_GETSTYLEAT,
    SCI_GOTOPOS, SCI_UNDO, WM_CHAR, WM_COMMAND, WM_SETTEXT, editor_bytes,
    post, send, user32, wait_for as original_wait_for, windows,
)
from native_language_preferences_smoke import launch
from native_remaining_lexer_smoke import RemoteMemory, kernel32
from upstream_inputs import upstream_dir

COMMAND = 46001
CB_GETCOUNT, CB_GETLBTEXT, CB_GETLBTEXTLEN = 0x146, 0x148, 0x149
CB_SETCURSEL, CB_FINDSTRINGEXACT, LB_SETCURSEL = 0x14E, 0x158, 0x186
WM_GETTEXT, WM_GETTEXTLENGTH, BM_CLICK = 0xD, 0xE, 0xF5
FG, BG, SIZE, FONT, BOLD, ITALIC, UNDERLINE = 2481, 2482, 2485, 2486, 2483, 2484, 2488
THEME = '''<?xml version="1.0" encoding="UTF-8"?>
<NotepadPlus><LexerStyles><LexerType name="python" desc="Python" ext="fixturepy">
<WordsStyle name="DEFAULT" styleID="0" fgColor="112233" bgColor="FFFFFF" fontName="Consolas" fontSize="11"/>
<WordsStyle name="KEYWORDS" desc="Fixture keyword description" styleID="5" fgColor="334455" bgColor="FFFFFF" fontName="Consolas" fontSize="11" keywordClass="instre1"></WordsStyle>
</LexerType></LexerStyles><GlobalStyles>
<WidgetStyle name="Global override" styleID="0" fgColor="223344" bgColor="FFFFFF" fontName="Consolas" fontSize="11"/>
<WidgetStyle name="Default Style" styleID="32" fgColor="112233" bgColor="FFFFFF" fontName="Consolas" fontSize="11"/>
</GlobalStyles></NotepadPlus>'''

user32.GetWindowLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int]
user32.GetWindowLongPtrW.restype = ctypes.c_ssize_t
user32.IsWindowEnabled.argtypes = [wintypes.HWND]
user32.IsWindowEnabled.restype = wintypes.BOOL
user32.GetLayeredWindowAttributes.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD), ctypes.POINTER(ctypes.c_ubyte), ctypes.POINTER(wintypes.DWORD)]
user32.GetLayeredWindowAttributes.restype = wintypes.BOOL
kernel32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD,
                                ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
kernel32.CreateFileW.restype = wintypes.HANDLE


def control(dialog, identity):
    result = user32.GetDlgItem(dialog, identity)
    assert result, identity
    return result


def click(process, dialog, identity):
    button = wait_for(process, f"dialog button {identity} ready", lambda:
                      handle if (handle := user32.GetDlgItem(dialog, identity)) and
                      user32.IsWindowVisible(handle) and user32.IsWindowEnabled(handle) else None)
    post(button, BM_CLICK)


def dismiss_notice(process, dialog):
    # Windows can assign IDCANCEL to the only acknowledgement button, even
    # for MB_OK. Locate that button after it has actually been constructed.
    def sole_button():
        buttons = [handle for handle in windows(process, parent=dialog, class_name="Button")
                   if user32.IsWindowEnabled(handle)]
        return buttons[0] if len(buttons) == 1 else None
    post(wait_for(process, "single notice acknowledgement button", sole_button), BM_CLICK)


def wait_for(process, description, predicate):
    try:
        return original_wait_for(process, description, predicate)
    except AssertionError as error:
        visible = []
        for hwnd in windows(process):
            title = ctypes.create_unicode_buffer(512)
            user32.GetWindowTextW(hwnd, title, len(title))
            visible.append({"hwnd": hwnd, "title": title.value,
                            "enabled": bool(user32.IsWindowEnabled(hwnd))})
        raise AssertionError(f"{error}; visible process windows: {visible}") from error


def text(hwnd):
    value = ctypes.create_unicode_buffer(send(hwnd, WM_GETTEXTLENGTH) + 1)
    send(hwnd, WM_GETTEXT, len(value), ctypes.addressof(value))
    return value.value


def edit(dialog, identity, value, notification=0x300):
    handle = control(dialog, identity)
    value = ctypes.create_unicode_buffer(value)
    send(handle, WM_SETTEXT, 0, ctypes.addressof(value))
    post(dialog, WM_COMMAND, identity | notification << 16, handle)


def select(dialog, identity, name=None, index=None):
    handle = control(dialog, identity)
    if name is not None:
        value = ctypes.create_unicode_buffer(name)
        index = send(handle, CB_FINDSTRINGEXACT, -1, ctypes.addressof(value))
        assert index >= 0, name
    send(handle, LB_SETCURSEL if identity == 1102 else CB_SETCURSEL, index)
    send(dialog, WM_COMMAND, identity | 1 << 16, handle)


def font(process, pane, style):
    remote = RemoteMemory(process)
    try:
        pointer = remote.allocate(capacity=1024)
        length = send(pane, FONT, style, pointer)
        return remote.read(pointer, length).decode("utf-8")
    finally:
        remote.close()


def fixture(root, locale="english"):
    profile = root / locale
    profile.mkdir()
    theme = profile / "stylers.xml"
    theme.write_text(THEME, encoding="utf-8")
    units = list(__import__("struct").unpack("<" + "H" * (len(str(theme).encode("utf-16-le")) // 2), str(theme).encode("utf-16-le")))
    (profile / "theme-selection.json").write_text(json.dumps({"File": units}, separators=(",", ":")), encoding="utf-8")
    (profile / "editor-settings.json").write_text('{"style_overrides":{}}', encoding="utf-8")
    (profile / "langs.xml").write_text('<NotepadPlus><Languages><Language name="python" ext="py pyw"><Keywords name="instre1">BASEWORD</Keywords></Language></Languages></NotepadPlus>', encoding="utf-8")
    (profile / "nativeLang.xml").write_text(f'<NotepadPlus><Native-Langue filename="{locale}.xml"/></NotepadPlus>', encoding="utf-8")
    (profile / "themes").mkdir()
    (profile / "themes/Fixture Theme.xml").write_text(THEME.replace("112233", "887766"), encoding="utf-8")
    document = root / f"sample-{locale}.py"
    document.write_bytes(b"UNIQUEWORD BASEWORD normal\r\n")
    return profile, document


def dialog(process, main, title="Style Configurator"):
    wait_for(process, "main window ready for Style command", lambda: user32.IsWindowEnabled(main))
    post(main, WM_COMMAND, COMMAND)
    return wait_for(process, title, lambda: windows(process, class_name="#32770", title=title))[0]


def close_dialog(process, window, accept=False):
    click(process, window, 1 if accept else 2)
    wait_for(process, "style dialog closes", lambda: not user32.IsWindowVisible(window))


def check_views(panes, doc, content):
    for pane in panes:
        assert send(pane, SCI_GETDOCPOINTER) == doc
        assert editor_bytes(pane) == content
        assert send(pane, 2174), "Undo lost during style preview"


def functional(executable, root):
    profile, document = fixture(root)
    original_xml = (profile / "stylers.xml").read_bytes()
    original_selection = json.loads((profile / "theme-selection.json").read_text())
    with launch(executable, profile, document) as (process, main, pane):
        post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
        panes = wait_for(process, "two panes", lambda: value if len(value := windows(process, parent=main, class_name="Scintilla")) == 2 else None)
        doc = send(pane, SCI_GETDOCPOINTER)
        content = document.read_bytes()
        send(pane, SCI_GOTOPOS, len(content))
        post(pane, WM_CHAR, ord("!"), 1)
        wait_for(process, "shared edit", lambda: editor_bytes(pane) == content + b"!")
        baseline = send(pane, FG, 5)
        window = dialog(process, main)
        assert send(control(window, 1110), CB_GETCOUNT) > 1
        select(window, 1101, "Python")
        wait_for(process, "python styles", lambda: text(control(window, 1125)) == "py pyw")
        select(window, 1102, index=1)
        wait_for(process, "default keywords", lambda: text(control(window, 1126)) == "BASEWORD")
        assert text(control(window, 1127)) == "Fixture keyword description"
        for identity in (1125, 1126):
            handle = control(window, identity)
            assert user32.GetWindowLongPtrW(handle, -16) & 0x800
            before = text(handle)
            send(handle, WM_CHAR, ord("x"), 1)
            assert text(handle) == before
        edit(window, 1104, "445566")
        select(window, 1110, "Consolas")
        edit(window, 1111, "13")
        edit(window, 1115, "UNIQUEWORD")
        edit(window, 1103, "styletest")
        wait_for(process, "both-pane preview", lambda: all(send(value, FG, 5) == 0x665544 and send(value, SIZE, 5) == 13 for value in panes))
        for value in panes:
            send(value, SCI_COLOURISE, 0, -1)
            assert send(value, SCI_GETSTYLEAT, 0) == 5
            assert font(process, value, 5).casefold() == "consolas"
        check_views(panes, doc, content + b"!")
        send(control(window, 1128), BM_CLICK)
        wait_for(process, "transparency", lambda: user32.GetWindowLongPtrW(window, -20) & 0x80000)
        edit(window, 1129, "60")
        colour, alpha, flags = wintypes.DWORD(), ctypes.c_ubyte(), wintypes.DWORD()
        wait_for(process, "opacity60", lambda: user32.GetLayeredWindowAttributes(window, ctypes.byref(colour), ctypes.byref(alpha), ctypes.byref(flags)) and alpha.value == 153)
        send(control(window, 1128), BM_CLICK)
        assert not user32.IsWindowEnabled(control(window, 1129))
        close_dialog(process, window)
        wait_for(process, "Cancel restores both panes", lambda: all(send(value, FG, 5) == baseline for value in panes))
        check_views(panes, doc, content + b"!")
        assert not (profile / "styles.xml").exists()
        assert (profile / "stylers.xml").read_bytes() == original_xml
        assert json.loads((profile / "theme-selection.json").read_text()) == original_selection

        window = dialog(process, main)
        select(window, 1100, "User: Fixture Theme")
        wait_for(process, "user theme preview", lambda: send(pane, FG, 32) == 0x667788)
        close_dialog(process, window)
        window = dialog(process, main)
        edit(window, 1104, "AA1122")
        send(control(window, 1118), BM_CLICK)
        select(window, 1101, "Python")
        select(window, 1102, index=1)
        edit(window, 1104, "445566")
        edit(window, 1115, "UNIQUEWORD")
        edit(window, 1103, "styletest")
        # A read-only-sharing handle prevents the selection record's atomic
        # replacement. The style XML must not be published first.
        lock = kernel32.CreateFileW(str(profile / "theme-selection.json"), 0x80000000, 1, None, 3, 0, None)
        assert lock not in (None, ctypes.c_void_p(-1).value)
        try:
            close_dialog(process, window, accept=True)
            error = wait_for(process, "failed style save error", lambda: windows(process, class_name="#32770"))[0]
            dismiss_notice(process, error)
            wait_for(process, "failed-save error closes", lambda: not user32.IsWindowVisible(error))
            wait_for(process, "main window enabled after failed save", lambda: user32.IsWindowEnabled(main))
            wait_for(process, "failed save restores preview", lambda: all(send(value, FG, 5) == baseline for value in panes))
            assert not (profile / "styles.xml").exists()
            assert json.loads((profile / "theme-selection.json").read_text()) == original_selection
            assert not json.loads((profile / "editor-settings.json").read_text())["style_overrides"]["foreground"]
            check_views(panes, doc, content + b"!")
        finally:
            kernel32.CloseHandle(lock)

        window = dialog(process, main)
        select(window, 1101, "Python")
        select(window, 1102, index=1)
        edit(window, 1104, "445566")
        edit(window, 1115, "UNIQUEWORD")
        edit(window, 1103, "styletest")
        close_dialog(process, window, accept=True)
        wait_for(process, "style save", lambda: (profile / "styles.xml").is_file())
        xml = ET.parse(profile / "styles.xml")
        assert xml.find('.//LexerType[@name="python"]').get("ext") == "styletest"
        assert xml.find('.//WordsStyle[@name="KEYWORDS"]').text == "UNIQUEWORD"
        check_views(panes, doc, content + b"!")
        send(pane, SCI_UNDO)
        assert all(editor_bytes(value) == content for value in panes)
    reopened = root / "restart.styletest"
    reopened.write_bytes(content)
    with launch(executable, profile, reopened) as (process, main, pane):
        try:
            wait_for(process, "extension restart detection (SCLEX_PYTHON=2)", lambda: send(pane, 4002) == 2)
        except AssertionError as error:
            raise AssertionError(f"{error}; actual SCI_GETLEXER={send(pane, 4002)}") from error
        send(pane, SCI_COLOURISE, 0, -1)
        assert send(pane, FG, 5) == 0x665544 and send(pane, SCI_GETSTYLEAT, 0) == 5
        window = dialog(process, main)
        assert user32.IsWindowVisible(control(window, 1130))
        post(control(window, 1131), BM_CLICK)
        help_window = wait_for(process, "Global override help", lambda: next((value for value in windows(process, class_name="#32770") if value != window), None))
        dismiss_notice(process, help_window)
        wait_for(process, "help closes", lambda: not user32.IsWindowVisible(help_window))
        saved_xml = (profile / "styles.xml").read_bytes()
        edit(window, 1104, "ABCDEF")
        post(control(window, 1130), BM_CLICK)
        discard = wait_for(process, "discard preview confirmation", lambda: next((value for value in windows(process, class_name="#32770") if value != window), None))
        click(process, discard, 2)
        wait_for(process, "Go Preferences cancelled", lambda: not user32.IsWindowVisible(discard))
        assert user32.IsWindowVisible(window)
        post(control(window, 1130), BM_CLICK)
        discard = wait_for(process, "discard preview accepted", lambda: next((value for value in windows(process, class_name="#32770") if value != window), None))
        click(process, discard, 1)
        preferences = wait_for(process, "Go to Preferences", lambda: windows(process, class_name="#32770", title="Preferences"))[0]
        click(process, preferences, 2)
        assert (profile / "styles.xml").read_bytes() == saved_xml


def localized(executable, root, locale):
    profile, document = fixture(root, locale)
    repo = Path(__file__).resolve().parents[2]
    native = ET.parse(upstream_dir(repo) / f"PowerEditor/installer/nativeLang/{locale}.xml").find(".//StyleConfig")
    with launch(executable, profile, document) as (process, main, pane):
        window = dialog(process, main, native.get("title"))
        expected = {int(value.get("id")): value.get("name").strip() for value in native.findall("Item")}
        sub = {int(value.get("id")): value.get("name").strip() for value in native.findall("SubDialog/Item")}
        assert text(control(window, 1)) == expected[2301]
        assert text(control(window, 2)) == expected[2]
        for identity, original in [(1112, 2204), (1113, 2205), (1114, 2218), (1138, 2208), (1139, 2209), (1133, 2214)]:
            assert text(control(window, identity)) == sub[original]
        assert bool(user32.GetWindowLongPtrW(window, -20) & 0x400000) == (locale == "arabic")
        close_dialog(process, window)


def verify(executable, report=None):
    with tempfile.TemporaryDirectory(prefix="notex-style-controls-") as directory:
        root = Path(directory)
        functional(executable, root)
        localized(executable, root, "korean")
        localized(executable, root, "arabic")
    evidence = {"schema": 1, "status": "passed", "checks": ["default extensions/keywords readonly and description", "installed fonts and both-pane live preview", "dialog transparency/opacity", "Cancel and failed selection-save rollback preserve text/Undo/XML", "user themes and saved keywords/extensions restart", "Go Preferences and Global override help", "Korean resource labels and Arabic RTL"]}
    if report:
        report.parent.mkdir(parents=True, exist_ok=True)
        report.write_text(json.dumps(evidence, indent=2), encoding="utf-8")
    print(json.dumps(evidence, indent=2), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--report", type=Path)
    arguments = parser.parse_args()
    verify(arguments.executable.resolve(strict=True), arguments.report)
