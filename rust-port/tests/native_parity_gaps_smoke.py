"""Windows x64 acceptance for UDL preview and persistent Document List columns."""

import argparse
import ctypes
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import (
    CLONE_TO_OTHER_VIEW, SCI_COLOURISE, SCI_GETLENGTH, SCI_GETSTYLEAT,
    SCI_GOTOPOS, SCI_UNDO, UDL, WM_CHAR, WM_COMMAND, WM_SETTEXT,
    editor_bytes, post, send, user32, wait_for, windows,
)
from native_language_preferences_smoke import launch

SCI_STYLEGETFORE = 2481
CB_GETCOUNT, CB_GETLBTEXT, CB_GETLBTEXTLEN, CB_SETCURSEL = 0x146, 0x148, 0x149, 0x14E
LVM_GETCOLUMNWIDTH, LVM_SETCOLUMNWIDTH = 0x101D, 0x101E


def verify_project_drag(executable, root, plugin):
    from native_dock_smoke import run
    from xml.etree import ElementTree
    profile = root / "project-profile"
    profile.mkdir()
    workspace = root / "workspace.xml"
    original = ('<NotepadPlus><Project name="Fixture"><Folder name="Source">'
                '<File name="source.rs"/></Folder><Folder name="Target"/></Project></NotepadPlus>')
    workspace.write_text(original, encoding="utf-8")
    units = [int.from_bytes(str(workspace).encode("utf-16-le")[offset:offset + 2], "little")
             for offset in range(0, len(str(workspace).encode("utf-16-le")), 2)]
    (profile / "project-panels.json").write_text(json.dumps([units, None, None]))
    # WM_NOTIFY is not supported across processes. Exercise real TreeView
    # notifications on the GUI thread using our original-header fixture DLL.
    run(executable, plugin, profile, "project-drag")
    saved = ElementTree.fromstring(workspace.read_bytes())
    assert saved.find("./Project/Folder[@name='Target']/Folder[@name='Source']/File").get("name") == "source.rs"
    run(executable, plugin, profile, "project-restart")
    print("PASS: project subtree drag, Escape, cycle rejection, expanded state, explicit save and restart")


def set_text(dialog, control, text):
    value = ctypes.create_unicode_buffer(text)
    assert send(control, WM_SETTEXT, 0, ctypes.addressof(value))
    # Multiline EDIT deliberately does not send EN_CHANGE for WM_SETTEXT.
    # Deliver the same notification as a user keystroke after test replacement.
    send(dialog, WM_COMMAND, 1005 | (0x300 << 16), control)


def field(dialog, label):
    combo = user32.GetDlgItem(dialog, 1004)
    for index in range(send(combo, CB_GETCOUNT)):
        value = ctypes.create_unicode_buffer(send(combo, CB_GETLBTEXTLEN, index) + 1)
        send(combo, CB_GETLBTEXT, index, ctypes.addressof(value))
        if value.value == label:
            send(combo, CB_SETCURSEL, index)
            send(dialog, WM_COMMAND, 1004 | (1 << 16), combo)
            return user32.GetDlgItem(dialog, 1005)
    raise AssertionError(f"Missing UDL field {label}")


def manager(process, main):
    post(main, WM_COMMAND, 46250)
    return wait_for(process, "UDL manager", lambda: windows(process, title="User Defined Language", class_name="#32770"))[0]


def dismiss_error(process, error):
    # On this localized Windows build, the sole confirmation button can have
    # IDCANCEL rather than IDOK. Use the observed button, not a guessed ID.
    buttons = wait_for(process, "sole error confirmation button", lambda:
                       result if len(result := windows(process, parent=error, class_name="Button")) == 1 else None)
    user32.SetForegroundWindow.argtypes = [ctypes.c_void_p]
    user32.SetForegroundWindow(error)
    send(buttons[0], 0x00F5)
    wait_for(process, "error dismissed", lambda: not user32.IsWindowVisible(error))


def styles(editors, keyword, ordinary):
    for editor in editors:
        send(editor, SCI_COLOURISE, 0, -1)
    return all(send(editor, SCI_GETSTYLEAT, 0) == keyword and send(editor, SCI_GETSTYLEAT, 8) == ordinary for editor in editors)


def verify_udl(executable, root):
    profile = root / "udl-profile"
    profile.mkdir()
    source = profile / "userDefineLang.xml"
    source.write_bytes(UDL)
    document = root / "sample.fixtureudl"
    original = b"UNICORN alpaca\n"
    document.write_bytes(original)
    with launch(executable, profile, document) as (process, main, editor):
        post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
        editors = wait_for(process, "cloned editors", lambda: (result if len(result := windows(process, parent=main, class_name="Scintilla")) == 2 else None))
        wait_for(process, "original UDL styles", lambda: styles(editors, 4, 0))
        send(editor, SCI_GOTOPOS, len(original))
        post(editor, WM_CHAR, ord("!"), 1)
        wait_for(process, "undo seed", lambda: editor_bytes(editor) == original + b"!")
        dialog = manager(process, main)
        set_text(dialog, field(dialog, "Keywords · Group 1"), "alpaca")
        wait_for(process, "live keyword preview in both panes", lambda: styles(editors, 0, 4))
        assert all(editor_bytes(pane) == original + b"!" for pane in editors)
        post(dialog, WM_COMMAND, 2)
        wait_for(process, "cancel restores both panes", lambda: styles(editors, 4, 0))
        assert not (profile / "user-languages.json").exists()
        send(editor, SCI_UNDO)
        wait_for(process, "preview preserves undo and shared text", lambda: all(editor_bytes(pane) == original for pane in editors))

        dialog = manager(process, main)
        content = field(dialog, "Style · KEYWORDS1")
        set_text(dialog, content, "fgColor=FF0000\nbgColor=FFFFFF\nfontStyle=1")
        wait_for(process, "live style preview", lambda: all(send(pane, SCI_STYLEGETFORE, 4) == 0x0000FF for pane in editors))
        set_text(dialog, content, "fgColor=GGGGGG")
        # Invalid intermediate input must leave the last valid preview and
        # keep the dialog responsive, rather than opening an error popup.
        send(dialog, 0x0113, 1)
        assert all(send(pane, SCI_STYLEGETFORE, 4) == 0x0000FF for pane in editors)
        set_text(dialog, content, "fgColor=00FF00\nbgColor=FFFFFF\nfontStyle=0")
        wait_for(process, "corrected live preview", lambda: all(send(pane, SCI_STYLEGETFORE, 4) == 0x00FF00 for pane in editors))
        post(dialog, WM_COMMAND, 1)
        wait_for(process, "saved UDL", lambda: (profile / "user-languages.json").exists())
        assert all(send(pane, SCI_STYLEGETFORE, 4) == 0x00FF00 for pane in editors)
        assert all(editor_bytes(pane) == original for pane in editors)
        saved = (profile / "user-languages.json").read_bytes()
        with (profile / "user-languages.lock").open("wb"):
            dialog = manager(process, main)
            set_text(dialog, field(dialog, "Style · KEYWORDS1"), "fgColor=0000FF\nbgColor=FFFFFF\nfontStyle=0")
            wait_for(process, "preview before rejected persistence", lambda: all(send(pane, SCI_STYLEGETFORE, 4) == 0xFF0000 for pane in editors))
            post(dialog, WM_COMMAND, 1)
            error = wait_for(process, "catalog lock error", lambda: windows(process, class_name="#32770", title="notex"))[0]
            wait_for(process, "failed save restores original preview", lambda: all(send(pane, SCI_STYLEGETFORE, 4) == 0x00FF00 for pane in editors))
            dismiss_error(process, error)
        assert (profile / "user-languages.json").read_bytes() == saved
    assert source.read_bytes() == UDL and document.read_bytes() == original
    with launch(executable, profile, document) as (process, _, editor):
        wait_for(process, "saved UDL after restart", lambda: send(editor, SCI_STYLEGETFORE, 4) == 0x00FF00)
    print("PASS: live UDL keywords/styles, both panes, invalid draft, Cancel, undo, save and restart")


def document_list(process, main):
    post(main, WM_COMMAND, 44070)
    return wait_for(process, "Document List", lambda: windows(process, parent=main, class_name="SysListView32", title="Document List"))[0]


def verify_columns(executable, root, plugin):
    profile = root / "column-profile"
    profile.mkdir()
    (profile / "config.xml").write_text(
        "<NotepadPlus><GUIConfigs><GUIConfig name='MISC' fileSwitcherNoGroups='yes' "
        "fileSwitcherWithoutExtColumn='yes' fileSwitcherExtWidth='73' "
        "fileSwitcherWithoutPathColumn='no' fileSwitcherPathWidth='191'/></GUIConfigs></NotepadPlus>", encoding="utf-8")
    document = root / "columns.txt"
    document.write_text("column fixture\n", encoding="utf-8")
    settings = profile / "document-list.json"
    with launch(executable, profile, document) as (process, main, _):
        listing = document_list(process, main)
        assert send(listing, LVM_GETCOLUMNWIDTH, 1) == 0
        assert send(listing, LVM_GETCOLUMNWIDTH, 2) == 191
        post(main, WM_COMMAND, 43506)
        wait_for(process, "extension restored to imported width", lambda: send(listing, LVM_GETCOLUMNWIDTH, 1) == 73)
        post(main, WM_COMMAND, 43507)
        wait_for(process, "folder hidden", lambda: send(listing, LVM_GETCOLUMNWIDTH, 2) == 0)
        assert send(listing, LVM_SETCOLUMNWIDTH, 1, 92)
        post(main, WM_COMMAND, 43508)
        wait_for(process, "resized columns saved", lambda: settings.exists() and json.loads(settings.read_text())["widths"][1] == 92)
        values = json.loads(settings.read_text())
        assert values["hidden"] == [False, False, True] and values["widths"][2] == 191
        assert values["grouped"] is False
        post(main, WM_COMMAND, 43505)
        wait_for(process, "group change preserves columns", lambda: json.loads(settings.read_text())["grouped"])
        assert json.loads(settings.read_text())["hidden"] == [False, False, True]
        before = settings.read_bytes()
        with (profile / "document-list.lock").open("wb"):
            post(main, WM_COMMAND, 43507)
            error = wait_for(process, "column lock error", lambda: windows(process, class_name="#32770"))[0]
            assert send(listing, LVM_GETCOLUMNWIDTH, 2) == 0
            dismiss_error(process, error)
        assert settings.read_bytes() == before
    with launch(executable, profile, document) as (process, main, _):
        listing = document_list(process, main)
        assert send(listing, LVM_GETCOLUMNWIDTH, 1) == 92
        assert send(listing, LVM_GETCOLUMNWIDTH, 2) == 0
        post(main, WM_COMMAND, 43507)
        wait_for(process, "hidden width retained after restart", lambda: send(listing, LVM_GETCOLUMNWIDTH, 2) == 191)
    from native_dock_smoke import run
    run(executable, plugin, profile, "columns-drag")
    values = json.loads(settings.read_text())
    assert values["order"] == [2, 0, 1] and values["widths"][2] == 149
    run(executable, plugin, profile, "columns-restart")
    print("PASS: legacy Document List columns, toggle, width retention, grouping and restart")


def verify_detection(executable, root):
    text = "#!/usr/bin/env python\nprint('언어 감지')\n"
    for name, data, lexer in [
        ("utf8", text.encode("utf-8"), 2),
        ("utf8bom", text.encode("utf-8-sig"), 2),
        ("utf16le", b"\xff\xfe" + text.encode("utf-16-le"), 0),
        ("utf16be", b"\xfe\xff" + text.encode("utf-16-be"), 0),
    ]:
        profile = root / ("detection-" + name)
        profile.mkdir()
        document = root / (name + ".unknownfixture")
        document.write_bytes(data)
        with launch(executable, profile, document) as (process, main, editor):
            wait_for(process, name + " lexer", lambda: send(editor, 4002) == lexer)
            assert editor_bytes(editor) == text.encode("utf-8")
            post(main, WM_COMMAND, 41014)  # original Reload command
            wait_for(process, name + " reload lexer", lambda: send(editor, 4002) == lexer)
        assert document.read_bytes() == data
    print("PASS: raw-byte language detection for UTF-8/BOM and UTF-16 LE/BE without changing file bytes")


def verify_markdown_defaults(executable, root):
    document = root / "bundled.md"
    document.write_text("# Heading\n\n**strong** and `code`\n", encoding="utf-8")
    for appearance, name in [(0, "Markdown (preinstalled)"), (1, "Markdown (preinstalled dark mode)")]:
        profile = root / ("markdown-default-" + str(appearance))
        profile.mkdir()
        (profile / "editor-settings.json").write_text(json.dumps({"appearance": ["light", "dark"][appearance]}))
        with launch(executable, profile, document) as (process, main, editor):
            wait_for(process, "bundled Markdown UDL", lambda: send(editor, 4002) == 152)
            dialog = manager(process, main)
            listing = user32.GetDlgItem(dialog, 1001)
            selected = send(listing, 0x188)
            label = ctypes.create_unicode_buffer(send(listing, 0x18A, selected) + 1)
            send(listing, 0x189, selected, ctypes.addressof(label))
            assert label.value == name, (label.value, name)
            post(dialog, WM_COMMAND, 2)
        # An explicit catalog deletion must survive restart instead of being
        # silently repopulated from bundled defaults.
        (profile / "user-languages.json").write_text("[]", encoding="utf-8")
        with launch(executable, profile, document) as (process, _, editor):
            wait_for(process, "explicit empty UDL catalog", lambda: send(editor, 4002) == 98)
    print("PASS: original Markdown light/dark defaults and persisted opt-out")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--dock-plugin", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="notex-parity-gaps-x64-") as directory:
        root = Path(directory)
        verify_udl(args.executable.resolve(), root)
        verify_columns(args.executable.resolve(), root, args.dock_plugin.resolve())
        verify_detection(args.executable.resolve(), root)
        verify_markdown_defaults(args.executable.resolve(), root)
        verify_project_drag(args.executable.resolve(), root, args.dock_plugin.resolve())
