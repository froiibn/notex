"""Windows x64 editor Preferences transaction and native behavior checks."""
import argparse
import ctypes
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import CLONE_TO_OTHER_VIEW, WM_COMMAND, WM_SETTEXT, post, send, user32, wait_for, windows
from native_language_preferences_smoke import launch, open_preferences
from native_parity_gaps_smoke import dismiss_error

BM_SETCHECK, CB_SETCURSEL = 0xF1, 0x14E
TITLE = "Editor display and selection"


def display(process, preferences):
    post(preferences, WM_COMMAND, 1250)
    return wait_for(process, TITLE, lambda: windows(process, class_name="#32770", title=TITLE))[0]


def text(dialog, control, value):
    value = ctypes.create_unicode_buffer(str(value))
    assert send(user32.GetDlgItem(dialog, control), WM_SETTEXT, 0, ctypes.addressof(value))


def configure(dialog):
    for control, index in [(1300, 3), (1302, 2), (1303, 2), (1308, 3), (1309, 0)]:
        send(user32.GetDlgItem(dialog, control), CB_SETCURSEL, index)
    for control, value in [(1301, 0), (1304, 4), (1305, 13), (1306, 17), (1307, 5)]:
        text(dialog, control, value)
    for control, checked in [(1310, False), (1311, True), (1312, True), (1313, True),
                             (1319, False), (1320, False), (1321, False), (1322, True)]:
        send(user32.GetDlgItem(dialog, control), BM_SETCHECK, int(checked))


def verify_native(editors):
    # Explicit Scintilla observations, not a mirror of JSON serialization.
    expected = {2189: 3, 2075: 0, 2278: 1, 2597: 7, 2473: 2,
                2156: 13, 2158: 17, 2564: 0}
    return all(send(editor, message) == value for editor in editors for message, value in expected.items())


def verify(executable):
    with TemporaryDirectory(prefix="notex-display-settings-") as directory:
        root = Path(directory)
        profile = root / "profile"
        profile.mkdir()
        document = root / "view.txt"
        document.write_text("editor display\nunchanged document\n", encoding="utf-8")
        original = document.read_bytes()
        with launch(executable, profile, document) as (process, main, editor):
            post(main, WM_COMMAND, CLONE_TO_OTHER_VIEW)
            panes = wait_for(process, "cloned editors", lambda:
                result if len(result := windows(process, parent=main, class_name="Scintilla")) == 2 else None)
            before = [(send(pane, 2189), send(pane, 2075), send(pane, 2564)) for pane in panes]
            preferences = open_preferences(process, main)
            advanced = display(process, preferences)
            configure(advanced)
            post(advanced, WM_COMMAND, 1)
            wait_for(process, "nested options accepted", lambda: not user32.IsWindowVisible(advanced))
            post(preferences, WM_COMMAND, 2)
            wait_for(process, "parent Cancel", lambda: not user32.IsWindowVisible(preferences))
            assert before == [(send(pane, 2189), send(pane, 2075), send(pane, 2564)) for pane in panes]
            print("PASS: accepting nested options then cancelling Preferences changes neither editor", flush=True)

            preferences = open_preferences(process, main)
            advanced = display(process, preferences)
            configure(advanced)
            text(advanced, 1304, 0)
            post(advanced, WM_COMMAND, 1)
            error = wait_for(process, "invalid frame width", lambda:
                result if (result := [w for w in windows(process, class_name="#32770", title=TITLE) if w != advanced]) else None)[0]
            dismiss_error(process, error)
            assert user32.IsWindowVisible(advanced)
            text(advanced, 1304, 4)
            post(advanced, WM_COMMAND, 1)
            wait_for(process, "nested options accepted", lambda: not user32.IsWindowVisible(advanced))
            post(preferences, WM_COMMAND, 1)
            wait_for(process, "native settings on both panes", lambda: verify_native(panes))
            saved = json.loads((profile / "editor-settings.json").read_text(encoding="utf-8"))
            view = saved["view_options"]
            assert view["caret_period"] == 0 and view["text_padding"]["left"] == 13
            assert view["current_line"] == "frame" and view["fold_markers"] == "box"
            assert not view["multi_selection"] and not view["column_to_multi"]
            assert document.read_bytes() == original
            print("PASS: numeric validation, zero blink/padding bounds, native pane settings and saved policy", flush=True)

        with launch(executable, profile, document) as (process, main, editor):
            assert verify_native([editor])
            checkpoint = (profile / "editor-settings.json").read_bytes()
            # Keep an open handle so the native exclusive-share guard fails.
            lock = profile / "editor-settings.lock"
            with lock.open("wb"):
                preferences = open_preferences(process, main)
                advanced = display(process, preferences)
                text(advanced, 1301, 500)
                post(advanced, WM_COMMAND, 1)
                wait_for(process, "nested pending change", lambda: not user32.IsWindowVisible(advanced))
                post(preferences, WM_COMMAND, 1)
                error = wait_for(process, "settings persistence failure", lambda:
                    windows(process, class_name="#32770", title="notex"))[0]
                dismiss_error(process, error)
                assert verify_native([editor])
                assert (profile / "editor-settings.json").read_bytes() == checkpoint
            print("PASS: restart and failed persistence retain previous settings and document bytes", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True))
