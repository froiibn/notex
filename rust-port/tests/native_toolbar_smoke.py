"""Exercise the native toolbar and legacy toolbar ABI on Windows."""

import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile


def write_icon(path, rgb):
    side = 16
    dib = struct.pack("<IiiHHIIiiII", 40, side, side * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    dib += (0xff000000 | rgb).to_bytes(4, "little") * (side * side)
    dib += bytes(4 * side)
    icon = struct.pack("<HHHBBBBHHII", 0, 1, 1, side, side, 0, 0, 1, 32, len(dib), 22)
    path.write_bytes(icon + dib)


def verify_custom(work, executable, plugin):
    for name, selected in [
        ("default", ""),
        ("도구 & 상태", "도구 &amp; 상태"),
        ("outside", r"..\outside"),
    ]:
        profile = work / f"custom-{name}"
        icon_dir = profile / ("toolbarIcons" if name != "outside" else "") / name
        icon_dir.mkdir(parents=True)
        for key, color in [("new", 0xb43ac9), ("new_disabled", 0x133ea2),
                           ("save", 0x17c489), ("save_disabled", 0xca6a3e)]:
            write_icon(icon_dir / f"{key}.ico", color)
        (icon_dir / "open.ico").write_bytes(b"invalid icon")
        (profile / "toolbarButtonsConf.xml").write_text(
            f'<NotepadPlus><ToolBarIcons icoFolderName="{selected}"/></NotepadPlus>',
            encoding="utf-8",
        )
        log = work / f"custom-{name}.log"
        env = dict(os.environ, NOTEX_TOOLBAR_LOG=str(log),
                   NOTEX_TOOLBAR_CUSTOM="ignored" if name == "outside" else "active")
        completed = subprocess.run(
            [str(executable), "--profile", str(profile), "--plugin", str(plugin)],
            cwd=work, env=env, timeout=16,
        )
        assert completed.returncode == 0, completed.returncode
        result = log.read_text(encoding="ascii")
        assert result.strip() == "PASS", result


def verify(source, plugin):
    with tempfile.TemporaryDirectory(prefix="notex-toolbar-") as temporary:
        work = Path(temporary)
        executable = work / "NoteX.exe"
        shutil.copyfile(source, executable)
        profile = work / "profile"
        profile.mkdir()
        (profile / "config.xml").write_text(
            '<NotepadPlus><GUIConfigs><GUIConfig name="ToolBar" visible="yes">large2</GUIConfig>'
            '<GUIConfig name="DarkMode" enable="no" lightToolBarIconSet="3" darkToolBarIconSet="1"/>'
            '</GUIConfigs></NotepadPlus>',
            encoding="utf-8",
        )
        (profile / "editor-settings.json").write_text('{"tab_width":4}', encoding="utf-8")

        for restart in [False, True]:
            log = work / ("restart.log" if restart else "initial.log")
            env = os.environ.copy()
            env["NOTEX_TOOLBAR_LOG"] = str(log)
            if restart:
                env["NOTEX_TOOLBAR_RESTART"] = "1"
            process = subprocess.Popen(
                [str(executable), "--profile", str(profile), "--plugin", str(plugin)],
                cwd=work,
                env=env,
            )
            try:
                assert process.wait(timeout=16) == 0, process.returncode
                result = log.read_text(encoding="ascii")
                assert result.strip() == "PASS", result
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
            saved = json.loads((profile / "editor-settings.json").read_text(encoding="utf-8"))
            assert saved["toolbar_icons"] == "large2"
            assert saved["toolbar_icon_sets"] == ["standard", "large"]

        selected = (
            '<Standard><Button index="0" id="41001" hide="yes"/>'
            '<Button index="1" id="41006" hide="yes"/><Button index="7" id="0" hide="yes"/></Standard>'
            '<Plugin><Button hide="yes"/><Button hide="yes"/><Button hide="no"/></Plugin>'
        )
        for mode, controls in [
            ("selected", selected),
            ("all", '<Standard hideAll="yes"/><Plugin hideAll="yes"/>'),
        ]:
            config = profile / "toolbarButtonsConf.xml"
            config.write_text(f"<NotepadPlus><ToolbarButtons>{controls}</ToolbarButtons></NotepadPlus>",
                              encoding="utf-8")
            log = work / f"{mode}.log"
            env = dict(os.environ, NOTEX_TOOLBAR_LOG=str(log), NOTEX_TOOLBAR_RESTART="1",
                       NOTEX_TOOLBAR_VISIBILITY=mode)
            process = subprocess.Popen(
                [str(executable), "--profile", str(profile), "--plugin", str(plugin)],
                cwd=work,
                env=env,
            )
            try:
                assert process.wait(timeout=16) == 0, process.returncode
                result = log.read_text(encoding="ascii")
                assert result.strip() == "PASS", result
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()

        verify_custom(work, executable, plugin)

    print("Passed custom toolbar artwork, all 32 toolbar commands, native click and overflow, command states, plugin icons, visibility rules, and restart.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("plugin", type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.plugin.resolve(strict=True))
