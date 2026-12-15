"""Exercise styled streaming, encoding fallbacks and undo on Windows x64."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from native_app_smoke import SCI_GETCHARAT, SCI_GETLENGTH, SCI_UNDO, WM_CHAR, send, wait_for
from native_document_sidebar_smoke import close_app, open_app

MIB = 1024 * 1024
SCI_GETEOLMODE = 2030
SCI_GETDOCUMENTOPTIONS = 2379
SCI_GETLEXER = 4002
SCI_GETMODIFY = 2159


def verify_file(executable, path, text, eol, lexer=None):
    process, main, editors, _ = open_app(executable, path.parent, [path])
    try:
        expected = len(text)
        editor = wait_for(process, 'full input loaded', lambda: next(
            (handle for handle in editors() if send(handle, SCI_GETLENGTH) == expected), None))
        for offset in (0, 1, 128 * 1024 - 1, 128 * 1024, expected - 2, expected - 1):
            assert send(editor, SCI_GETCHARAT, offset) & 0xff == text[offset], offset
        assert send(editor, SCI_GETEOLMODE) == eol
        assert send(editor, SCI_GETDOCUMENTOPTIONS) == 0  # Keep normal styled documents.
        assert send(editor, SCI_GETMODIFY) == 0
        if lexer is not None:
            assert send(editor, SCI_GETLEXER) == lexer
        send(editor, WM_CHAR, ord('X'))
        wait_for(process, 'edit streamed input', lambda: send(editor, SCI_GETLENGTH) == expected + 1)
        send(editor, SCI_UNDO)
        assert send(editor, SCI_GETLENGTH) == expected
        assert send(editor, SCI_GETMODIFY) == 0
        close_app(process, main)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


def verify(executable):
    with TemporaryDirectory(prefix='notex-streamed-open-') as temporary:
        root = Path(temporary)
        profile = root / 'profile'
        profile.mkdir()
        (profile / 'editor-settings.json').write_text('{"detect_encoding":false}', encoding='utf-8')
        # Put a complete multibyte scalar across a streaming block boundary.
        header = b'#!/usr/bin/env python3\r\n# '
        chunk = header + b'x' * (128 * 1024 - 1 - len(header)) + '\U0001F980\r\n'.encode()
        payload = chunk + (b'#0123456789abcdef\n' * 500_000) + b'#\0end\n'
        assert len(payload) > 8 * MIB
        plain = root / 'stream-script'
        plain.write_bytes(payload)
        verify_file(executable, plain, payload, 0, 2)  # Python from a shebang without extension.

        bom = root / 'marked.txt'
        bom.write_bytes(b'\xef\xbb\xbf' + payload)
        verify_file(executable, bom, payload, 0)

        legacy = root / 'unmarked-utf16.txt'
        utf16 = 'ABCD\n' * 900_000
        legacy.write_bytes(utf16.encode('utf-16le'))
        verify_file(executable, legacy, utf16.encode(), 2)

        # A detected legacy code page streams too: a Korean log written by a Windows program.
        (profile / 'editor-settings.json').write_text('{"detect_encoding":true}', encoding='utf-8')
        korean = root / 'korean.log'
        line = '2026-12-16 09:00:00 [정보] 요청 처리 완료 사용자=홍길동\r\n'
        text = line * 200_000 + '끝'
        korean.write_bytes(text.encode('cp949'))
        assert korean.stat().st_size > 8 * MIB
        verify_file(executable, korean, text.encode(), 0)
    print('PASS styled 8+ MiB streaming, UTF-8 BOM, Unicode and NUL, shebang, UTF-16 fallback, '
          'Korean code page and undo')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    verify(parser.parse_args().executable.resolve(strict=True))
