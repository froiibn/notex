"""Exercise the legacy encoding ABI with a matching native test plugin."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from xml.etree import ElementTree


def verify(source, dll):
    with tempfile.TemporaryDirectory(prefix="notex-raw-plugin-") as directory:
        work = Path(directory)
        exe = work / "notex.exe"
        shutil.copyfile(source, exe)
        original = b"\xff\xfe" + "A\0가🙂\r\nZ".encode("utf-16le")
        mutated = b"\xff\xfe" + "B\0가🙂\r\nZ".encode("utf-16le")

        def run(mode, profile, doc=None, read_only=False, *, session=None, export=None):
            env = os.environ.copy()
            log = work / f"{mode}.log"
            env["NOTEX_ENCODING_MODE"] = mode
            env["NOTEX_ENCODING_RESULT"] = str(log)
            args = [str(exe), "--profile", str(profile), "--plugin", str(dll)]
            if read_only:
                args.append("-ro")
            if doc is not None:
                args.append(str(doc))
            if session is not None:
                args.extend(["-openSession", str(session)])
            if export is not None:
                env["NOTEX_ENCODING_XML"] = str(export)
            process = subprocess.Popen(args, cwd=work, env=env)
            try:
                assert process.wait(timeout=18) == 0, (mode, process.returncode)
                result = log.read_text(encoding="ascii").strip()
                assert result == "PASS", (mode, result)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()

        for mode, expected in [("roundtrip", original), ("rawsave", mutated), ("readonly", original)]:
            doc = work / f"{mode}.txt"
            doc.write_bytes(original)
            run(mode, work / f"{mode}-profile", doc, mode == "readonly")
            assert doc.read_bytes() == expected, mode

        legacy = '<?xml version="1.0" encoding="windows-1251"?>\n<a>Привет</a>\n'.encode("cp1251")
        ascii_text = b"plain ASCII\r\n"
        for mode, name, data in [("legacy", "legacy.xml", legacy), ("ascii", "ascii.txt", ascii_text)]:
            doc = work / name
            doc.write_bytes(data)
            run(mode, work / f"{mode}-profile", doc)
            assert doc.read_bytes() == data, mode

        run("setascii", work / "setascii-profile")
        profile = work / "recovery-profile"
        doc = work / "recover.txt"
        doc.write_bytes(original)
        run("recover", profile, doc)
        assert doc.read_bytes() == original
        snapshot = json.loads((profile / "session.json").read_text(encoding="utf-8"))
        entry = next(tab for tab in snapshot["tabs"] if tab.get("raw_recovery"))
        assert bytes(entry["raw_recovery"]["bytes"]) == mutated
        assert entry.get("other_view") is not None
        run("restore", profile)
        assert doc.read_bytes() == mutated

        xml = work / "raw.xml"
        doc = work / "export.txt"
        doc.write_bytes(original)
        run("xmlexport", work / "export-profile", doc, export=xml)
        assert doc.read_bytes() == original
        raw_nodes = [
            node
            for node in ElementTree.parse(xml).findall(".//File")
            if "notexRawBackup" in node.attrib
        ]
        backups = {node.attrib["notexRawBackup"] for node in raw_nodes}
        assert len(backups) == 1
        backup = backups.pop()
        assert (work / "backup" / backup).read_bytes() == mutated
        digest = hashlib.sha256(mutated).hexdigest()
        assert {node.attrib["notexRawSha256"] for node in raw_nodes} == {digest}
        run("restore", work / "import-profile", session=xml)
        assert doc.read_bytes() == mutated

    print("Passed plugin encoding, raw saves, cloned dirty recovery, and read-only safety.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("plugin", type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.plugin.resolve(strict=True))
