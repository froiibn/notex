"""Verify original-header query and allocator contracts against a Windows x64 executable."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("dll", type=Path)
    parser.add_argument("--workspace", type=Path, help="Existing directory for private test profiles")
    parser.add_argument("--upstream", action="store_true", help="Run the checks supported by an older upstream binary")
    args = parser.parse_args()
    source = args.exe.resolve(strict=True)
    dll = args.dll.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="notex-plugin-query-", dir=args.workspace) as temporary:
        root = Path(temporary)
        executable = root / source.name
        shutil.copyfile(source, executable)
        profile = root / "private-profile"
        document = root / "\uacbd\ub85c-\u03a9" / ".settings"
        document.parent.mkdir()
        document.touch()
        report = root / "result.txt"
        env = {
            **os.environ,
            "APPDATA": str(root),
            "LOCALAPPDATA": str(root),
            "TMP": str(root),
            "TEMP": str(root),
            "NOTEX_ABI_DOTFILE": str(document),
            "NOTEX_ABI_RESULT": str(report),
            "NOTEX_ABI_PROFILE": str(profile),
        }
        env.pop("NOTEX_PROFILE_DIR", None)
        env.pop("NOTEX_ABI_UPSTREAM", None)
        if args.upstream:
            env["NOTEX_ABI_UPSTREAM"] = "yes"
            for dependency in ("langs.model.xml", "stylers.model.xml"):
                shutil.copyfile(source.parent / dependency, root / dependency)
            (root / "doLocalConf.xml").touch()
            plugin = root / "plugins" / "Query" / "Query.dll"
            plugin.parent.mkdir(parents=True)
            shutil.copyfile(dll, plugin)
            command = [executable, "-multiInst", "-nosession", "-noUpdate", document]
        else:
            command = [executable, "--multi-instance", "--no-session", "--profile",
                       profile, "--plugin", dll, document]
        process = subprocess.Popen(command, cwd=root, env=env)
        try:
            if process.wait(timeout=25) != 0:
                raise RuntimeError(f"test app exited with {process.returncode}")
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)
            if report.is_file():
                print(report.read_text(encoding="ascii"), end="", flush=True)
        if not report.is_file() or not report.read_text(encoding="ascii").rstrip().endswith("TOTAL 0"):
            raise RuntimeError("plugin query assertions failed")


if __name__ == "__main__":
    main()
