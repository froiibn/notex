"""Exercise Windows x64 language preferences with isolated legacy profiles."""

import argparse
from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import (
    SCI_COLOURISE, SCI_GETSTYLEAT, UDL, WM_CLOSE, WM_COMMAND, WM_SETTEXT,
    post, send, user32, wait_for, windows,
)

SCI_GETLEXER = 4002
SCI_GETTABWIDTH = 2121
SCI_GETUSETABS = 2125
SCI_GETBACKSPACEUNINDENTS = 2263
SCI_STYLEGETFORE = 2481


@contextmanager
def launch(executable, profile, document=None):
    arguments = [str(executable), "--multi-instance", "--no-session", "--profile", str(profile)]
    if document is not None:
        arguments.append(str(document))
    with subprocess.Popen(arguments, cwd=profile.parent) as process:
        try:
            main = wait_for(process, "main window", lambda: windows(process, class_name="notex"))[0]
            editor = wait_for(process, "editor", lambda: windows(process, parent=main, class_name="Scintilla"))[0]
            yield process, main, editor
            post(main, WM_CLOSE)
            assert process.wait(timeout=10) == 0
        finally:
            if process.poll() is None:
                process.kill()


def open_preferences(process, main, title="Preferences"):
    post(main, WM_COMMAND, 48011)
    return wait_for(process, title, lambda: windows(process, class_name="#32770", title=title))[0]


def configure(profile):
    profile.mkdir()
    (profile / "config.xml").write_text(
        '<NotepadPlus><GUIConfigs>'
        '<GUIConfig name="MaitainIndent">2</GUIConfig>'
        '<GUIConfig name="TabSetting" size="8" replaceBySpace="yes" backspaceUnindent="yes"/>'
        '<GUIConfig name="MISC" backSlashIsEscapeCharacterForSql="no"/>'
        '<GUIConfig name="NewDocDefaultSettings" lang="15" udl="Fixture UDL"/>'
        '<GUIConfig name="auto-completion" autoCAction="2" triggerFromNbChar="4" funcParams="no"/>'
        '<GUIConfig name="globalOverride" fg="yes"/>'
        '</GUIConfigs></NotepadPlus>',
        encoding="utf-8",
    )
    (profile / "userDefineLang.xml").write_bytes(UDL)
    (profile / "langs.xml").write_text(
        '<NotepadPlus><Languages><Language name="python" ext="py" tabSettings="3" backspaceUnindent="no"/>'
        '<Language name="sql" ext="sql"/></Languages></NotepadPlus>', encoding="utf-8",
    )
    (profile / "stylers.xml").write_text(
        '<NotepadPlus><LexerStyles/><GlobalStyles><WidgetStyle name="Global override" styleID="0" '
        'fgColor="112233"/><WidgetStyle name="Default Style" styleID="32" fgColor="445566"/>'
        '</GlobalStyles></NotepadPlus>', encoding="utf-8",
    )


def verify(executable):
    with TemporaryDirectory(prefix="notex-language-x64-") as directory:
        root = Path(directory)
        profile = root / "profile"
        configure(profile)
        with launch(executable, profile) as (process, main, editor):
            wait_for(process, "default named UDL", lambda: send(editor, SCI_GETLEXER) == 152)
            assert send(editor, SCI_GETTABWIDTH) == 8
            assert send(editor, SCI_GETUSETABS) == 0
            assert send(editor, SCI_GETBACKSPACEUNINDENTS) == 1
            dialog = open_preferences(process, main)
            assert send(user32.GetDlgItem(dialog, 1200), 327) == 1  # Basic indentation
            assert send(user32.GetDlgItem(dialog, 1241), 327) == 1  # Document completion
            trigger = user32.GetDlgItem(dialog, 1242)
            assert send(trigger, 0x000E) == 1
            updated = ctypes.create_unicode_buffer("6")
            assert send(trigger, WM_SETTEXT, 0, ctypes.addressof(updated))
            post(dialog, WM_COMMAND, 1)
            wait_for(process, "preferences saved", lambda: (profile / "editor-settings.json").is_file())
            values = json.loads((profile / "editor-settings.json").read_text())
            assert values["completion"]["trigger_chars"] == 6
            assert values["default_udl"] == "Fixture UDL"
            assert values["style_overrides"]["foreground"]

        python_file = root / "sample.py"
        python_file.write_text("def demo():\n    return 7\n", encoding="utf-8")
        with launch(executable, profile, python_file) as (process, _, editor):
            wait_for(process, "profile-specific Python width", lambda: send(editor, SCI_GETTABWIDTH) == 3)
            assert send(editor, SCI_GETUSETABS) == 1
            assert send(editor, SCI_GETBACKSPACEUNINDENTS) == 0
            assert send(editor, SCI_STYLEGETFORE, 32) == 0x332211

        sql_file = root / "sample.sql"
        sql = "SELECT 'a\\'b';\n"
        sql_file.write_text(sql, encoding="utf-8")
        with launch(executable, profile, sql_file) as (process, _, editor):
            wait_for(process, "SQL lexer", lambda: send(editor, SCI_GETLEXER) == 7)
            send(editor, SCI_COLOURISE, 0, -1)
            assert send(editor, SCI_GETSTYLEAT, sql.index("a")) != send(editor, SCI_GETSTYLEAT, sql.index("b"))
            assert send(editor, SCI_GETTABWIDTH) == 8

        with launch(executable, profile, python_file) as (process, main, _):
            post(main, WM_COMMAND, 1000)  # Default editor theme
            wait_for(process, "theme selection saved", lambda: (profile / "theme-selection.json").is_file())
        with launch(executable, profile, python_file) as (process, _, editor):
            wait_for(process, "new theme after restart without a session",
                     lambda: send(editor, SCI_STYLEGETFORE, 32) != 0x332211)

        arabic = root / "arabic"
        arabic.mkdir()
        (arabic / "nativeLang.xml").write_text(
            '<NotepadPlus><Native-Langue filename="arabic.xml"/></NotepadPlus>', encoding="utf-8",
        )
        with launch(executable, arabic) as (process, main, _):
            dialog = open_preferences(process, main, "تفضيلات")
            user32.GetWindowLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int]
            user32.GetWindowLongPtrW.restype = ctypes.c_ssize_t
            assert user32.GetWindowLongPtrW(dialog, -20) & 0x00400000  # WS_EX_LAYOUTRTL
            post(dialog, WM_COMMAND, 2)
            wait_for(process, "preferences closed", lambda: not user32.IsWindowVisible(dialog))

        korean = root / "korean"
        korean.mkdir()
        (korean / "nativeLang.xml").write_text(
            '<NotepadPlus><Native-Langue filename="korean.xml"/></NotepadPlus>', encoding="utf-8",
        )
        with launch(executable, korean) as (process, main, _):
            dialog = open_preferences(process, main, "환경설정")
            assert not user32.GetWindowLongPtrW(dialog, -20) & 0x00400000
            post(dialog, WM_COMMAND, 2)
            wait_for(process, "preferences closed", lambda: not user32.IsWindowVisible(dialog))
    print("PASS legacy language preferences, profile tab rules, global style override, persisted choices and Arabic RTL")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    verify(parser.parse_args().executable.resolve(strict=True))
