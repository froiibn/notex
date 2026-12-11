"""Exercise original-header plugin docking and private-profile restoration on Windows.

Build native_dock_plugin.cxx as an x64 Unicode DLL named DockFixture.dll using
the original PluginsManager, DockingWnd, and Scintilla include directories.
Pass the executable and fixture DLL to this script.
"""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import windows, wait_for, post, WM_CLOSE


OLD_CONFIG = """<NotepadPlus><GUIConfigs>
  <GUIConfig name="DockingManager" leftWidth="203" rightWidth="263" topHeight="200" bottomHeight="175">
    <FloatingWindow cont="8" x="240" y="180" width="360" height="246"/>
    <PluginDlg pluginName="DOCKFIXTURE.DLL" id="0" curr="1" prev="-1" isVisible="yes"/>
    <PluginDlg pluginName="DockFixture.dll" id="1" curr="1" prev="-1" isVisible="yes"/>
    <PluginDlg pluginName="DockFixture.dll" id="2" curr="8" prev="2" isVisible="yes"/>
    <PluginDlg pluginName="DockFixture.dll" id="3" curr="8" prev="2" isVisible="yes"/>
    <PluginDlg pluginName="DockFixture.dll" id="4" curr="1" prev="-1" isVisible="no"/>
    <ActiveTabs cont="1" activeTab="0"/>
    <ActiveTabs cont="8" activeTab="1"/>
  </GUIConfig>
  <GUIConfig name="multiInst" pluginPanels="no"/>
</GUIConfigs></NotepadPlus>
"""


def run(executable, library, profile, phase, *flags, load=True):
    log = profile.parent / f"{phase}.txt"
    env = dict(os.environ, NOTEX_DOCK_FIXTURE_LOG=str(log), NOTEX_DOCK_FIXTURE_PHASE=phase)
    arguments = [str(executable), "--profile", str(profile), "--multi-instance", *flags]
    if load:
        arguments += ["--plugin", str(library)]
    process = subprocess.Popen(arguments, env=env, cwd=profile.parent)
    try:
        if load:
            try:
                assert process.wait(timeout=20) == 0
            except subprocess.TimeoutExpired as exc:
                trace = log.read_text(encoding="ascii") if log.exists() else "(no plugin trace)"
                raise AssertionError(f"Timed out in {phase}: {trace}") from exc
            contents = log.read_text(encoding="ascii")
            assert "PASS" in contents.splitlines() and "FAIL" not in contents, (phase, contents)
            return contents
        host = wait_for(process, "unopted window", lambda: windows(process, class_name="notex"))[0]
        post(host, WM_CLOSE)
        assert process.wait(timeout=10) == 0
        assert not log.exists(), "The dock layout loaded a DLL without opt-in"
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=10)


def verify(executable, library):
    with TemporaryDirectory(prefix="notex-dock-") as temp:
        root = Path(temp)
        binary = root / "NoteX.exe"
        dll = root / "DockFixture.dll"
        shutil.copy2(executable, binary)
        shutil.copy2(library, dll)
        profile = root / "profile"
        profile.mkdir()
        config = profile / "config.xml"
        config.write_text(OLD_CONFIG, encoding="utf-8")
        layout = profile / "plugin-dock-layout.json"

        run(binary, dll, profile, "unopted", load=False)
        assert not layout.exists()
        print(run(binary, dll, profile, "legacy"), end="")
        stored = json.loads(layout.read_text(encoding="utf-8"))
        assert stored["right_width"] == 263
        assert [panel["id"] for panel in stored["tabs"] if panel["open"]] == [1, 0, 2, 3]
        assert [panel["id"] for panel in stored["tabs"] if panel["active"]] == [0, 3]
        assert any(panel["id"] == 4 and not panel["open"] for panel in stored["tabs"])
        assert config.read_text(encoding="utf-8") == OLD_CONFIG

        before = layout.read_bytes()
        print(run(binary, dll, profile, "skip", "--no-session"), end="")
        assert layout.read_bytes() == before
        print(run(binary, dll, profile, "json"), end="")
        print(run(binary, dll, profile, "group"), end="")
        print(run(binary, dll, profile, "group-restart"), end="")
        config.write_text(OLD_CONFIG.replace('pluginPanels="no"', 'pluginPanels="yes"'), encoding="utf-8")
        print(run(binary, dll, profile, "keep", "--no-session"), end="")

        upgrade = root / "upgrade"
        upgrade.mkdir()
        (upgrade / "config.xml").write_text(OLD_CONFIG, encoding="utf-8")
        old_native = upgrade / "plugin-dock-layout.json"
        old_native.write_text('{"right_width":281}', encoding="utf-8")
        print(run(binary, dll, upgrade, "upgrade"), end="")
        upgraded = json.loads(old_native.read_text(encoding="utf-8"))
        assert upgraded["layout_version"] == 1 and upgraded["right_width"] == 281

        tab_profile = root / "tabs"
        tab_profile.mkdir()
        (tab_profile / "config.xml").write_text(OLD_CONFIG, encoding="utf-8")
        print(run(binary, dll, tab_profile, "tab-drag"), end="")
        tab_layout = json.loads((tab_profile / "plugin-dock-layout.json").read_text(encoding="utf-8"))
        assert [panel["id"] for panel in tab_layout["tabs"] if panel["container"] == 1 and panel["open"]] == [0, 1]
        print(run(binary, dll, tab_profile, "tab-restart"), end="")
        tab_before = (tab_profile / "plugin-dock-layout.json").read_bytes()
        print(run(binary, dll, tab_profile, "tab-transient", "--no-session"), end="")
        assert (tab_profile / "plugin-dock-layout.json").read_bytes() == tab_before

        merge_profile = root / "merge"
        merge_profile.mkdir()
        (merge_profile / "config.xml").write_text(OLD_CONFIG, encoding="utf-8")
        print(run(binary, dll, merge_profile, "group-merge"), end="")
        merged = json.loads((merge_profile / "plugin-dock-layout.json").read_text(encoding="utf-8"))
        assert {panel["container"] for panel in merged["tabs"] if panel["open"]} == {8}

    print("Passed plugin dock import, selected and hidden tabs, shared floating geometry, "
          "original dialog close veto, caption drag and redock, individual tab reorder/detach/merge, "
          "isolated restart, and opt-in/no-session policy.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("plugin", type=Path)
    args = parser.parse_args()
    verify(args.exe.resolve(strict=True), args.plugin.resolve(strict=True))
