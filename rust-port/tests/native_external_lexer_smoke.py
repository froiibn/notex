"""Test a native MSVC x64 lexer DLL compiled with the original headers.

Build native_external_lexer_plugin.cxx and lexilla/lexlib/DefaultLexer.cxx into
NativeExternal.dll, exporting CreateLexer, GetLexerCount, and GetLexerName.
Pass the MSVC notex.exe and the DLL path to this script.
"""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_app_smoke import editor_bytes, post, send, wait_for, windows, WM_CLOSE, WM_COMMAND


FIXTURE_XML = """<NotepadPlus>
  <Languages>
    <Language name="notex_fixture_beta" ext="fixtureamb" tabSettings="139"/>
    <Language name="notex_fixture_alpha" ext="fixtureamb py" tabSettings="135"
        backspaceUnindent="yes" commentLine="##" commentStart="&lt;*" commentEnd="*&gt;">
      <Keywords name="instre1">fixture_word</Keywords>
    </Language>
  </Languages>
  <LexerStyles>
    <LexerType name="notex_fixture_alpha" desc="Zeta Fixture" ext="fixturestyle">
      <WordsStyle styleID="42" fgColor="123456" keywordClass="instre1">user_word</WordsStyle>
    </LexerType>
    <LexerType name="notex_fixture_beta" desc="Alpha Fixture" ext="fixturestyle" excluded="yes">
      <WordsStyle styleID="43" fgColor="654321"/>
    </LexerType>
  </LexerStyles>
</NotepadPlus>
"""
SOURCE = b"fixture_word plain user_word\n"
NPPMSG = 1024 + 1000


def launch(executable, dll, profile, sources, log):
    env = dict(os.environ, NOTEX_LEXER_FIXTURE_LOG=str(log))
    process = subprocess.Popen(
        [str(executable), "--multi-instance", "--profile", str(profile),
         "--plugin", str(dll), *map(str, sources)],
        cwd=profile.parent,
        env=env,
    )
    return process, wait_for(process, "main window", lambda: windows(process, class_name="notex"))[0]


def verify_lexer(process, main, *, style, width, foreground, keywords=False):
    editor = wait_for(process, "visible Scintilla", lambda: windows(process, parent=main, class_name="Scintilla"))[0]
    wait_for(process, "document opening", lambda: editor_bytes(editor) == SOURCE)
    send(editor, 4003, 0, -1)
    assert send(editor, 2038, SOURCE.find(b"plain")) == style
    assert send(editor, 2481, style) == foreground
    assert send(editor, 2121) == width and not send(editor, 2125)
    assert bool(send(editor, 2263)) is keywords
    if keywords:
        assert send(editor, 2038, 0) == send(editor, 2038, SOURCE.find(b"user_word")) == 51
    assert send(editor, 2223, 0) & 0x2000
    return editor


def finish(process, main):
    post(main, WM_CLOSE)
    assert process.wait(timeout=20) == 0


def verify(exe, fixture):
    with TemporaryDirectory(prefix="notex-external-lexer-") as name:
        root = Path(name)
        binary = root / "notex.exe"
        dll = root / "NativeExternal.dll"
        shutil.copy2(exe, binary)
        shutil.copy2(fixture, dll)
        profile = root / "profile"
        config = profile / "plugins" / "Config"
        config.mkdir(parents=True)
        (config / "NativeExternal.xml").write_text(FIXTURE_XML, encoding="utf-8")
        source = root / "one.py"
        other = root / "two.fixturestyle"
        last = root / "three.fixtureamb"
        for path in [source, other, last]:
            path.write_bytes(SOURCE)

        logfile = root / "first.txt"
        process, main = launch(binary, dll, profile, [source, other, last], logfile)
        try:
            for index, style, width, color, keywords in [
                (0, 42, 7, 0x563412, True),   # External default wins over built-in Python.
                (1, 43, 11, 0x214365, False),  # Style-description rank chooses the hidden lexer.
                (2, 42, 7, 0x563412, True),   # Last declaration beats reversed factory order.
            ]:
                assert send(main, NPPMSG + 28, 0, index)
                verify_lexer(process, main, style=style, width=width, foreground=color, keywords=keywords)

            post(main, WM_COMMAND, 22000)
            expected = [
                "query language 97", "query setter 0", "query metadata 1", "query indent-mode 1",
                "query exclusions 1",
                "query invalid-indent 1",
            ]
            wait_for(process, "in-process plugin query", lambda: logfile.exists()
                     and "query exclusions" in logfile.read_text(encoding="ascii"))
            queries = logfile.read_text(encoding="ascii")
            assert all(value in queries for value in expected), queries
            first = send(main, NPPMSG + 60)
            assert first and send(main, NPPMSG + 64, first) == 97
            send(main, WM_COMMAND, 407)
            editors = wait_for(process, "cloned views", lambda:
                               len(found := windows(process, parent=main, class_name="Scintilla")) >= 2 and found)
            assert send(editors[0], 2357) == send(editors[1], 2357)
            before = logfile.read_text(encoding="ascii").splitlines()
            assert before.count(f"notification buffer {first}") == 1
            send(main, WM_COMMAND, 42035)
            assert all(editor_bytes(editor).startswith(b"##") for editor in editors[:2])
            send(editors[0], 2176)
            assert editor_bytes(editors[1]) == SOURCE

            # Removing the lexer from the shared document must release it once
            # while both views remain live. Then restore the explicitly chosen name.
            assert send(main, NPPMSG + 65, first, 0)
            latest = logfile.read_text(encoding="ascii").splitlines()
            assert len([line for line in latest if line.startswith("release ")]) == 1, latest
            send(main, WM_COMMAND, 46165)
            finish(process, main)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
        result = logfile.read_text(encoding="ascii").splitlines()
        created = [line for line in result if line.startswith("create ")]
        released = [line for line in result if line.startswith("release ")]
        assert len(created) == len(released) == 4, result
        assert released[-1].endswith(" 0"), result
        print("\n".join(result))

        logfile = root / "restart.txt"
        restarted, main = launch(binary, dll, profile, [], logfile)
        try:
            editor = verify_lexer(restarted, main, style=42, width=7, foreground=0x563412, keywords=True)
            assert editor_bytes(editor) == SOURCE
            finish(restarted, main)
        finally:
            if restarted.poll() is None:
                restarted.kill()
                restarted.wait()
        print(logfile.read_text(encoding="ascii"), end="")

    print("Passed native MSVC external lexer factory, precedence, metadata, both views, "
          "notifications, final release of lexer instances, and profile restart.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("fixture", type=Path)
    args = parser.parse_args()
    verify(args.exe.resolve(strict=True), args.fixture.resolve(strict=True))
