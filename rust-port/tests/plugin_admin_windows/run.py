import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import zipfile

import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from upstream_inputs import upstream_dir


def fixture(stage, run, generation):
    workspace = next(parent for parent in stage.parents if (parent / "rust-port/Cargo.toml").is_file())
    dll = run / f"fixture-{generation}.dll"
    subprocess.run([
        "C:/Program Files/mingw64/bin/g++.exe", "-std=c++17", "-shared", "-static",
        "-static-libstdc++", "-static-libgcc", "-DUNICODE", f"-DTEST_GENERATION={generation}",
        "-I" + str(upstream_dir(workspace) / "PowerEditor/src/MISC/PluginsManager"),
        "-I" + str(upstream_dir(workspace) / "scintilla/include"),
        str(stage / "fixture.cpp"),
        str(stage / "fixture.def"),
        "-o", str(dll),
    ], check=True, cwd=run)
    return dll


def wait_for(path, app, value=None):
    until = time.monotonic() + 14
    while time.monotonic() < until:
        if path.exists() and (value is None or path.read_text().strip() == value):
            return
        time.sleep(.1)
    subprocess.run(["taskkill", "/T", "/F", "/IM", app.name], capture_output=True)
    raise AssertionError(path)


def run_case(exe, runner, one, two, run, phase):
    case = run / phase
    case.mkdir()
    app = case / f"notex-package-{os.getpid()}-{phase}.exe"
    shutil.copyfile(exe, app)
    plugins = case / "plugins"
    plugin = plugins / "PackageFixture"
    original = plugin / "PackageFixture.dll"
    archive = case / "plugin.zip"
    if phase in ("update", "sidecar", "sidecar-update"):
        (plugin / "assets").mkdir(parents=True)
        shutil.copyfile(one, original)
        (plugin / "assets/sidecar.txt").write_bytes(b"sidecar")
        (plugin / "user-data.txt").write_bytes(b"unrelated retained data")
    if phase not in ("official", "remote"):
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as files:
            files.write(two if phase in ("update", "sidecar", "sidecar-update") else one,
                        "PackageFixture.dll")
            files.writestr("assets/sidecar.txt", b"changed" if phase in ("sidecar", "sidecar-update") else b"sidecar")
            if phase == "sidecar-update":
                files.writestr("assets/nested/added.txt", b"added sidecar")
            if phase == "traversal":
                files.writestr("../escaped.txt", b"never extracted")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        if phase == "corrupt":
            digest = ("0" if digest[0] != "0" else "1") + digest[1:]
        (case / "catalog.json").write_text(json.dumps({
            "version": "1.0", "arch": "64", "npp-plugins": [{
                "folder-name": "PackageFixture", "display-name": "Package DLL Fixture",
                "version": "2.0", "author": "Fixture", "description": "Isolated test",
                "homepage": "", "repository": "", "id": digest,
            }]
        }), encoding="utf-8")
    env = dict(os.environ, NOTEX_PACKAGE_FIXTURE=str(case), NOTEX_PACKAGE_PHASE=phase,
               APPDATA=str(case), LOCALAPPDATA=str(case), TEMP=str(case), TMP=str(case))
    env.pop("NOTEX_PROFILE_DIR", None)
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = 1
    profile = case / "profile"
    profile.mkdir()
    arguments = [str(app), "--no-session", "--multi-instance", "--profile", str(profile),
                 "--plugin", str(runner)]
    if phase in ("update", "sidecar-update"):
        arguments.append("--load-installed-plugins")
    try:
        result = subprocess.run(arguments, cwd=case, env=env, timeout=70, startupinfo=startup)
    except subprocess.TimeoutExpired as error:
        stage = case / "stage.txt"
        raise AssertionError((phase, case, stage.read_text() if stage.exists() else "no fixture")) from error
    assert result.returncode == 0, (phase, result.returncode, case)
    if phase == "official":
        assert (case / "official.txt").exists()
        assert not plugins.exists()
    elif phase == "remote":
        assert (case / "queued.txt").exists()
        wait_for(case / "restarted.txt", app)
        downloaded = plugins / "NppExport/NppExport.dll"
        assert downloaded.read_bytes().startswith(b"MZ")
        assert not list(plugins.rglob("*.pending")) and not (case / "loaded.txt").exists()
        print(f"HTTPS NppExport DLL SHA-256 {hashlib.sha256(downloaded.read_bytes()).hexdigest()}",
              flush=True)
    elif phase in ("corrupt", "traversal", "sidecar"):
        assert (case / "refused.txt").exists()
        assert not list(plugins.glob(".notex-package-*"))
        assert not list(plugins.rglob("*.pending"))
        assert not list(plugins.rglob(".notex-update"))
        assert not (case / "escaped.txt").exists()
        if phase == "sidecar":
            assert original.read_bytes() == one.read_bytes()
            assert (plugin / "assets/sidecar.txt").read_bytes() == b"sidecar"
        else:
            assert not original.exists()
    else:
        assert (case / "queued.txt").exists()
        wait_for(case / "restarted.txt", app)
        assert original.read_bytes() == (two if phase in ("update", "sidecar-update") else one).read_bytes()
        assert (plugin / "assets/sidecar.txt").read_bytes() == (b"changed" if phase == "sidecar-update" else b"sidecar")
        assert not list(plugins.rglob("*.pending"))
        assert not list(plugins.rglob(".notex-update"))
        assert not list(plugins.rglob("*.zip.update"))
        assert not list(plugins.rglob(".notex-package-update.json"))
        if phase in ("update", "sidecar-update"):
            assert (plugin / "user-data.txt").read_bytes() == b"unrelated retained data"
            if phase == "sidecar-update":
                assert (plugin / "assets/nested/added.txt").read_bytes() == b"added sidecar"
            wait_for(case / "loaded.txt", app, "2")
        else:
            assert not (case / "loaded.txt").exists()
            env["NOTEX_PACKAGE_PHASE"] = "verify"
            result = subprocess.run([*arguments, "--load-installed-plugins"], cwd=case, env=env,
                                    timeout=12, startupinfo=startup)
            assert result.returncode == 0
            wait_for(case / "loaded.txt", app, "1")
    print(f"PASS {phase}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    parser.add_argument("cases", nargs="*", default=["install", "update", "corrupt", "traversal", "sidecar-update"])
    args = parser.parse_args()
    stage = Path(__file__).resolve().parent
    workspace = next(parent for parent in stage.parents if (parent / "rust-port/Cargo.toml").is_file())
    scratch = workspace / "rust-port/target/verification/plugin-admin-packages-x64"
    scratch.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="package-", dir=scratch))
    print(f"Fixture {run}", flush=True)
    runner, one, two = [fixture(stage, run, generation) for generation in range(3)]
    for case in args.cases:
        run_case(args.executable.resolve(strict=True), runner, one, two, run, case)
