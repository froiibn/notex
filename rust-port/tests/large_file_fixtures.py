"""Write large log fixtures for large_file_benchmark.py.

Typical logs: timestamped lines of 80 to 200 bytes with LF or CRLF endings.
Long lines: JSON records of about 256 KiB each, and one file that is a single line.
Each file ends with a marker line, so a test can check that the end was loaded.
"""

import argparse
from pathlib import Path
import random

MIB = 1024 * 1024
LEVELS = ['INFO ', 'DEBUG', 'WARN ', 'ERROR', 'TRACE']
SERVICES = ['order.OrderService', 'auth.TokenStore', 'http.RequestLog', 'db.Pool', 'cache.Lru']
END = b'__NOTEX_LARGE_FILE_END__'


def log_block(seed, eol):
    rng = random.Random(seed)
    lines = []
    for index in range(40_000):
        second = (seed * 40_000 + index) // 100
        stamp = f'2026-12-{1 + second // 86400 % 28:02d} {second // 3600 % 24:02d}:{second // 60 % 60:02d}:{second % 60:02d}.{index % 1000:03d}'
        detail = ' '.join(f'k{rng.randrange(100)}={rng.randrange(10 ** rng.randrange(1, 9))}' for _ in range(rng.randrange(2, 12)))
        lines.append(f'{stamp} [{rng.choice(LEVELS)}] [worker-{rng.randrange(64):02d}] {rng.choice(SERVICES)} - request {index} {detail}')
    return (eol.join(lines) + eol).encode('ascii')


def write_log(path, size, eol):
    blocks = [log_block(seed, eol) for seed in range(8)]
    with path.open('wb') as stream:
        written = 0
        index = 0
        while written + len(blocks[0]) < size:
            block = blocks[index % len(blocks)]
            stream.write(block)
            written += len(block)
            index += 1
        stream.write(END + eol.encode())


def write_encoded_log(path, size, encoding, bom=b''):
    # Korean text in CP949 or UTF-16: the logs of Korean Windows programs.
    lines = log_block(0, '\r\n').decode('ascii').split('\r\n')
    block = '\r\n'.join(line + (' 사용자 요청 처리 완료' if index % 7 == 0 else '')
                         for index, line in enumerate(lines)).encode(encoding)
    with path.open('wb') as stream:
        stream.write(bom)
        written = 0
        while written + len(block) < size:
            stream.write(block)
            written += len(block)
        stream.write(END.decode().encode(encoding) + '\r\n'.encode(encoding))


def write_long_lines(path, size):
    rng = random.Random(7)
    record = '{"id":%d,"payload":"' + ''.join(rng.choice('abcdefghijklmnopqrstuvwxyz0123456789') for _ in range(256 * 1024)) + '"}\n'
    with path.open('wb') as stream:
        written = 0
        index = 0
        while written < size:
            line = (record % index).encode('ascii')
            stream.write(line)
            written += len(line)
            index += 1
        stream.write(END + b'\n')


def write_single_line(path, size):
    unit = b'0123456789abcdef' * 4096
    with path.open('wb') as stream:
        for _ in range(size // len(unit)):
            stream.write(unit)
        stream.write(END)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('directory', type=Path)
    parser.add_argument('--only', default='')
    arguments = parser.parse_args()
    arguments.directory.mkdir(parents=True, exist_ok=True)
    plan = {
        'log-100MB.log': lambda path: write_log(path, 100 * MIB, '\n'),
        'log-crlf-150MB.log': lambda path: write_log(path, 150 * MIB, '\r\n'),
        'log-500MB.log': lambda path: write_log(path, 500 * MIB, '\n'),
        'log-1GB.log': lambda path: write_log(path, 1024 * MIB, '\n'),
        'log-cp949-100MB.log': lambda path: write_encoded_log(path, 100 * MIB, 'cp949'),
        'log-cp949-500MB.log': lambda path: write_encoded_log(path, 500 * MIB, 'cp949'),
        'log-utf16-100MB.log': lambda path: write_encoded_log(path, 100 * MIB, 'utf-16-le', b'\xff\xfe'),
        'longlines-100MB.log': lambda path: write_long_lines(path, 100 * MIB),
        'singleline-32MB.log': lambda path: write_single_line(path, 32 * MIB),
    }
    only = set(filter(None, arguments.only.split(',')))
    for name, write in plan.items():
        path = arguments.directory / name
        if (only and name not in only) or path.exists():
            continue
        write(path)
        print(f'{name}: {path.stat().st_size} bytes')


if __name__ == '__main__':
    main()
