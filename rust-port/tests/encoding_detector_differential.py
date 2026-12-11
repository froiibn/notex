"""Build and compare unchanged native detector/model data against Rust on x64."""
from pathlib import Path
import argparse
import ctypes
import json
import random
import re
import subprocess
from upstream_inputs import upstream_dir

ROOT = Path(__file__).resolve().parents[2]
VENDOR = upstream_dir(ROOT) / "PowerEditor/src/uchardet"


def run(command):
    subprocess.run(list(map(str, command)), cwd=ROOT, check=True, capture_output=True, text=True)


def build(root, msvc):
    embedded = {"nsMBCSSM.cpp", "nsEscSM.cpp", "JpCntx.cpp", "nsLatin1Prober.cpp"}
    sources = [p for p in VENDOR.glob("*.cpp") if p.name not in embedded and not p.name.startswith("Lang")]
    sources += [upstream_dir(ROOT) / "PowerEditor/src/EncodingMapper.cpp", ROOT / "rust-port/tests/encoding_detector_reference.cxx"]
    original = root / ("OriginalEncodingMsvc.dll" if msvc else "OriginalEncoding.dll")
    rust = root / ("RustEncodingMsvc.dll" if msvc else "RustEncoding.dll")
    if msvc:
        run(["cl.exe", "/nologo", "/EHsc", "/utf-8", "/std:c++17", "/O2", "/MT", "/LD", f"/I{VENDOR}", f"/I{upstream_dir(ROOT) / 'PowerEditor/src'}", f"/I{upstream_dir(ROOT) / 'scintilla/include'}", f"/Fo{root}\\", *sources, "/link", f"/OUT:{original}"])
        run(["rustup", "run", "1.99.1-x86_64-pc-windows-msvc", "rustc", "--edition=2024", "--crate-type", "cdylib", "--cfg", 'feature="native-lexer-reference-tests"', "-O", "-C", "target-feature=+crt-static", ROOT / "rust-port/src/encoding_detector_core.rs", "-o", rust])
    else:
        run(["g++", "-std=c++17", "-O2", "-shared", f"-I{VENDOR}", f"-I{upstream_dir(ROOT) / 'PowerEditor/src'}", f"-I{upstream_dir(ROOT) / 'scintilla/include'}", *sources, "-o", original, "-static", "-static-libgcc", "-static-libstdc++"])
        run(["rustc", "--edition=2024", "--crate-type", "cdylib", "--cfg", 'feature="native-lexer-reference-tests"', "-O", ROOT / "rust-port/src/encoding_detector_core.rs", "-o", rust])
    return ctypes.CDLL(str(original)), ctypes.CDLL(str(rust))


def configure(original, rust):
    funcs = []
    for library, prefix, names in [(original, "reference_", ["name", "code_page", "from_alias", "from_index", "to_index", "table_value", "ratio"]),
                                    (rust, "notex_encoding_", ["name", "from_alias", "from_index", "to_index", "table_value", "ratio"])]:
        for name in names:
            function = getattr(library, prefix + name)
            if name == "name":
                function.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.c_size_t]
                function.restype = ctypes.c_size_t
            elif name in ("code_page", "from_alias"):
                function.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
                function.restype = ctypes.c_int
            elif name == "table_value":
                function.argtypes = [ctypes.c_int, ctypes.c_int]
                function.restype = ctypes.c_int
            else:
                function.argtypes = [ctypes.c_int]
                function.restype = ctypes.c_uint if name == "ratio" else ctypes.c_int
    rust.notex_original_detect_code_page.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    rust.notex_original_detect_code_page.restype = ctypes.c_int


def verify(original, rust, root):
    configure(original, rust)
    tables = (ROOT / "rust-port/tests/encoding_detector_tables_reference.h").read_text()
    counts = re.findall(r"case (\d+): return index >= 0 && index < (\d+)", tables)
    scalar_count = 0
    for table, size in counts:
        table, size = int(table), int(size)
        for index in range(-1, size + 1):
            first = original.reference_table_value(table, index)
            second = rust.notex_encoding_table_value(table, index)
            assert first == second, ("table", table, index, first, second)
            scalar_count += 1
    ratio_count = 0
    while original.reference_ratio(ratio_count):
        assert original.reference_ratio(ratio_count) == rust.notex_encoding_ratio(ratio_count), ("ratio", ratio_count)
        ratio_count += 1
    for index in range(-10, 70):
        assert original.reference_from_index(index) == rust.notex_encoding_from_index(index), ("index", index)
    for page in range(-2, 65537):
        assert original.reference_to_index(page) == rust.notex_encoding_to_index(page), ("page", page)
    aliases = re.findall(r'\(\d+, "([^"]*)"\)', (ROOT / "rust-port/src/encoding_model_data.rs").read_text())
    alias_count = 0
    for alias in [token for line in aliases for token in line.split()] + ["utf-8", "utf8", "", "UTF-16", "KOI8-R", "ISO-2022-JP"]:
        for value in [alias, alias.upper(), alias.lower(), " " + alias, alias + " ", alias + "\0suffix", "".join(c.upper() if i % 2 else c.lower() for i, c in enumerate(alias))]:
            value = value.encode()
            assert original.reference_from_alias(value, len(value)) == rust.notex_encoding_from_alias(value, len(value)), ("alias", value)
            alias_count += 1

    buffer_a = ctypes.create_string_buffer(64)
    buffer_b = ctypes.create_string_buffer(64)
    failures = []
    checked = 0
    def compare(data, label):
        nonlocal checked
        size_a = original.reference_name(data, len(data), buffer_a, 64)
        size_b = rust.notex_encoding_name(data, len(data), buffer_b, 64)
        first, second = buffer_a.value, buffer_b.value
        page_a = original.reference_code_page(data, len(data))
        page_b = rust.notex_original_detect_code_page(data, len(data))
        checked += 1
        if first != second or page_a != page_b or size_a != size_b:
            (root / f"failure-{len(failures)}.bin").write_bytes(data)
            failures.append({"label": label, "length": len(data), "bytes_prefix": data[:128].hex(), "original": first.decode(), "rust": second.decode(), "page_a": page_a, "page_b": page_b})
            if len(failures) >= 10:
                raise AssertionError(failures)

    for value in range(256):
        compare(bytes([value]), f"byte-{value}")
    for value in range(65536):
        compare(value.to_bytes(2, "big"), f"pair-{value}")
    texts = {
        "ru": "Съешь ещё этих мягких французских булок, да выпей чаю. Это русский текст для проверки определения кодировки. ",
        "bg": "Българският език е южнославянски език. Проверка на разпознаването на текстовото кодиране. ",
        "el": "Αυτή είναι μια ελληνική πρόταση για την αναγνώριση της κωδικοποίησης του κειμένου. ",
        "he": "זהו טקסט בעברית לבדיקת זיהוי קידוד התווים והבדלה בין סדר חזותי ולוגי. ",
        "th": "ภาษาไทยเป็นภาษาราชการของประเทศไทย ทดสอบการตรวจจับการเข้ารหัสข้อความ ",
        "ja": "これは文字コードの判定を確認するための日本語の文章です。ひらがなカタカナ漢字を含みます。 ",
        "ko": "이 문장은 문자 인코딩 감지를 검증하기 위한 한국어 예제입니다. 한글과 문장 부호를 포함합니다. ",
        "zh": "这是一段用于检测字符编码的中文文本，包含常用汉字和标点符号。 ",
        "zt": "這是一段用於檢測字元編碼的中文文字，包含常用漢字和標點符號。 ",
        "en": "<tag>Plain ASCII words.</tag> Café naïve déjà vu. ",
    }
    codecs = ["utf-8", "cp1251", "koi8-r", "cp866", "cp855", "mac_cyrillic", "iso8859-5", "iso8859-7", "cp1253", "cp1255", "iso8859-8", "tis-620", "shift_jis", "euc_jp", "iso2022_jp", "euc_kr", "iso2022_kr", "gb18030", "gb2312", "hz", "big5", "cp1252"]
    for language, text in texts.items():
        for codec in codecs:
            try:
                data = text.encode(codec)
            except UnicodeEncodeError:
                continue
            for repeated in [1, 4, 30, 100]:
                compare(data * repeated, f"{language}-{codec}-{repeated}")
            for position in [0, 1, 2, 3, len(data)//2, len(data)-1]:
                compare(data[:position], f"{language}-{codec}-prefix-{position}")
            compare(text[::-1].encode(codec), f"{language}-{codec}-reversed")
    for data in [b"", b"\xef\xbb\xbf", b"\xff\xfe", b"\xff\xfe\0", b"\xfe\xff\0", b"~{abc~}", b"\x1b$B$3$s$K$A$O\x1b(B"]:
        compare(data, "special")
    randomizer = random.Random(734237)
    for length in [0, 1, 2, 3, 4, 7, 15, 31, 64, 127, 256, 1024, 4096, 131076]:
        for sample in range(60 if length < 4096 else 8):
            compare(randomizer.randbytes(length), f"random-{length}-{sample}")
            compare(bytes(randomizer.choice(b"ASCII words \x80\x82\xa0\xc1\xc2\xe0\xf1\xff") for _ in range(length)), f"biased-{length}-{sample}")
    report = {"table_values": scalar_count, "tables": len(counts), "f32_ratios": ratio_count, "mapper_aliases": alias_count, "detector_cases": checked, "failures": failures}
    (root / "report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    assert not failures, failures
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--msvc", action="store_true")
    args = parser.parse_args()
    work = ROOT / "rust-port/target/verification" / ("encoding-native-msvc-x64" if args.msvc else "encoding-native-x64")
    work.mkdir(exist_ok=True, parents=True)
    try:
        first, second = build(work, args.msvc)
        verify(first, second, work)
    except subprocess.CalledProcessError as error:
        print(error.stdout, error.stderr)
        raise
