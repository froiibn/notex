"""Inventory Boost ECMAScript acceptance against an isolated Rust candidate.

This is an audit tool, not a production compatibility gate or a fallback.
"""
from pathlib import Path
import argparse
import json
import subprocess


def cases():
    samples = [
        ("literal", "abc", "xxabc!"),
        ("alternation", "ab|a", "ab"),
        ("greedy", "a+", "aaaa"),
        ("lazy", "a+?", "aaaa"),
        ("possessive", "a++a", "aaaa"),
        ("atomic", "(?>a+)a", "aaaa"),
        ("lookahead", r"a(?=b)", "ab"),
        ("negative_lookahead", r"a(?!c)", "ab"),
        ("lookbehind", r"(?<=a)b", "ab"),
        ("negative_lookbehind", r"(?<!c)b", "ab"),
        ("lookbehind_alternatives", r"(?<=a|bc)d", "bcd"),
        ("backreference", r"(a)\1", "aa"),
        ("unmatched_backreference", r"(a)?b\1", "b"),
        ("named_backreference", r"(?<first>a)\k<first>", "aa"),
        ("mixed_named_numbered", r"(?<first>a)(b)\2\1", "abba"),
        ("duplicate_names", r"(?<same>a)|(?<same>b)", "b"),
        ("conditional_number", r"(a)?(?(1)b|c)", "ab"),
        ("conditional_name", r"(?<first>a)?(?(<first>)b|c)", "ab"),
        ("conditional_assertion", r"(?(?=a)ab|cd)", "ab"),
        ("recursive_whole", r"\((?:[^()]|(?R))*\)", "(a(b)c)"),
        ("subroutine_number", r"(ab)(?1)", "abab"),
        ("subroutine_name", r"(?<part>ab)(?&part)", "abab"),
        ("define", r"(?(DEFINE)(?<part>ab))(?&part)", "ab"),
        ("branch_reset", r"(?|(a)|(b))(c)\1", "bcb"),
        ("skip_fail", r"a(*SKIP)(*FAIL)|b", "ab"),
        ("accept", r"a(*ACCEPT)b", "a"),
        ("commit", r"a(*COMMIT)b|ac", "ac"),
        ("prune", r"a(*PRUNE)b|ac", "ac"),
        ("then", r"a(*THEN)b|ac", "ac"),
        ("keep_out", r"ab\Kcd", "abcd"),
        ("quoted", r"\Q[a]+\E", "[a]+"),
        ("horizontal_space", r"\h+", " \tAB"),
        ("vertical_space", r"\v+", "\r\nAB"),
        ("linebreak", r"\R", "\r\n"),
        ("grapheme", r"\X", "a\u0301"),
        ("any_unit", r"\C", "a"),
        ("not_newline", r"\N", "a"),
        ("control_escape", r"\cA", "\x01"),
        ("octal", r"\077", "?"),
        ("hex_unicode", r"\x{1F600}", "😀"),
        ("unicode_escape", r"\u0041", "A"),
        ("word_start", r"\<abc\>", " abc "),
        ("word_posix", r"[[:<:]]abc[[:>:]]", " abc "),
        ("posix_digit", r"[[:digit:]]+", "123"),
        ("equivalence", r"[[=a=]]", "a"),
        ("empty", "", "abc"),
        ("empty_alternative", "a|", "b"),
        ("nullable_repeat", "(a?)*", "aaa"),
        ("nul_text", ".", "\0"),
        ("invalid_group", "(", "x"),
        ("invalid_range", "[z-a]", "x"),
        ("emoji_dot", ".", "😀"),
        ("emoji_literal", "😀", "😀"),
        ("emoji_class", "[😀]", "😀"),
        ("word_unicode", r"\w+", "한글é"),
        ("digit_unicode", r"\d+", "１２٣"),
        ("space_unicode", r"\s+", "\u00a0\u2000"),
    ]
    for mode in ("ansi", "wide"):
        for name, pattern, text in samples:
            yield dict(name=name, mode=mode, pattern=pattern, text=text, case=True, dot=False)
        for separator in ("\r", "\n", "\r\n", "\v", "\f", "\x85", "\u2028", "\u2029"):
            for pattern in (".", "^b", "a$"):
                for dot in (False, True):
                    yield dict(name=f"line_{ord(separator[0]):04x}_{len(separator)}_{pattern}_{dot}",
                               mode=mode, pattern=pattern, text="a"+separator+"b", case=True, dot=dot)
        for pattern, text in (("a", "A"), ("k", "K"), ("I", "ı"), ("i", "İ"), ("é", "É"), ("ß", "SS")):
            yield dict(name="case_"+pattern, mode=mode, pattern=pattern, text=text, case=False, dot=False)


def run(executable, requests):
    encoded = "".join(f"{c['mode']}\t{c['pattern'].encode().hex()}\t{c['text'].encode().hex()}\t{int(c['case'])}\t{int(c['dot'])}\n" for c in requests)
    result = subprocess.run([str(executable)], input=encoded, text=True, capture_output=True, timeout=60, check=True)
    output = result.stdout.splitlines()
    if len(output) != len(requests):
        raise AssertionError(f"Expected {len(requests)} results, got {len(output)}: {result.stderr}")
    return output


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("oracle",type=Path)
    parser.add_argument("candidate",type=Path)
    parser.add_argument("--report",type=Path,required=True)
    args=parser.parse_args()
    requests=list(cases())
    native=run(args.oracle.resolve(strict=True),requests)
    rust=run(args.candidate.resolve(strict=True),requests)
    rows=[]
    for case, expected, actual in zip(requests,native,rust,strict=True):
        passed=expected==actual or (expected.startswith("error") and actual.startswith("error"))
        rows.append(case|dict(oracle=expected,candidate=actual,passed=passed))
        if not passed:
            print(f"DIFF {case['mode']} {case['name']}: {expected!r} vs {actual!r}")
    report=dict(cases=len(rows),matches=sum(c['passed'] for c in rows),differences=sum(not c['passed'] for c in rows),results=rows,
                purpose="Candidate audit only; production Boost engine is not replaced")
    args.report.write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding="utf-8")
    print(f"AUDIT {report['cases']} cases, {report['matches']} equal, {report['differences']} different")


if __name__=="__main__":
    main()
