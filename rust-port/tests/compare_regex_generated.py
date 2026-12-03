"""Broader original/isolated Rust matcher differential; never selects production."""
from pathlib import Path
import argparse
import json
import random
from compare_regex_syntax import run


def cases():
    explicit=[
        (r"\Qab\E+","abbb"),(r"a(?#comment)+","aaa"),(r"a\Q\E+","aaa"),(r"\Q\E+",""),
        (r"(a(b)?)+","aba"),(r"(a|aa)*","aaaa"),(r"((a)?)*","aa"),(r"((a?)*?)?","aa"),
        (r"(?=(a|ab))\1c","abc"),(r"(a)(?1)","aa"),(r"(?1)(a)","aa"),
        (r"(?<p>a(?&p)?b)","aabb"),(r"(?|(a)(b)|(c))(d)","cd"),(r"(?|(a)|(b))\1","bb"),
        (r"(?|(a)|(b))(?1)","ba"),(r"(?i)[Z-a]+","_[z]A"),(r"(?i)[a-z]+","A_az"),
        (r"(?i)[[:upper:]]+","aA"),(r"[\W_]+","a _b"),(r"[-a]+","-aa"),(r"[]a]+","]a"),
        (r"[[]+","[["),(r"[\-a]+","-a"),(r"[^]]+","abc]"),(r"[[:alpha:][:digit:]]+","abc123"),
        (r"(?(?=a)(a)|(b))","a"),(r"(?<p>a\Kb)(?&p)","abab"),(r"a(*SKIP)b|ac","ac"),
        (r"(?:(a)(*ACCEPT)b)","a"),(r"(?<p>a)(?(R1)b|c)","ac"),(r"a{2","a{2"),
        (r"(a)?(?(1)b|c)","c"),(r"(a)?b\1","ba"),(r"(a?){2,4}","a"),(r"a*+a","aaa"),
        (r"(?i)(?<first>a)\k<first>","aA"),(r"\Z","a\r\n\f"),(r"\G.","abc"),
        (r"(a)\12","aa2"),(r"(a)\g{1}","aa"),(r"(a)\g<1>","aa"),(r"(a)\k'1'","aa"),
        (r"(a)\g-1","aa"),(r"(a)\g{-1}","aa"),(r"(ab)(?-1)","abab"),(r"(?+1)(ab)","abab"),
        (r"(?<x>a)(?P>x)","aa"),(r"(?P<x>a)","a"),(r"\k<x>(?<x>a)","a"),
        (r"(?:(?<x>a)|(?<x>b))\k<x>","bb"),(r"(?:(?<x>a)|(?<x>b))\k<x>","aa"),
        (r"(a)?(?(0)a|b)","b"),(r"(?(DEFINE)a|b)",""),(r"(?(?<=a)b|c)","ab"),
        (r"(?<p>a(?(R&p)b|c))(?&p)","acab"),(r"(?=)",""),(r"(?<=)",""),(r"(?!)",""),
        (r"\q\j\m\o\y\F\I\J\M\O\T\Y\E","qjmoyFIJMOTYE"),
        (r"\`a\'","a"),(r"\N{newline}","\n"),(r"\N{space}"," "),
        (r"[[.newline.]]","\n"),(r"[[.ch.]]","ch"),(r"[[=a=]]","á"),
        (r"\xFF", "ÿ"),(r"\x{FF}", "ÿ"),(r"\0377","ÿ"),(r"[\1]","\x01"),
        (r"(?i)[A-z]+","_[aZ"),(r"(?i)[a-Z]+","_[aZ"),
        (r"(*MARK:name)a","a"),(r"a(*SKIP:name)b|ac","ac"),(r"(?i-m:ab)$","Ab\n"),
        (r"(?x)a # comment\n b","ab"),(r"(?x:a b)c","abc"),(r"a(?#unterminated","a"),
        (r"a(?i)+","aaa"),("\\Qabc\\","abc"),(r"\R","\x85"),(r"\H+","abc"),
        (r"(?R)","aab"),(r"(?0)","aab"),(r"(?1)(a?)","aab"),
        (r"(?<p>(?&p)a)","aab"),(r"(?<p>a?|(?&p))","aab"),(r"(?<p>(?&p)?)","aab"),
        (r"(?<a>(?&b))(?<b>(?&a))","aab"),(r"(?(DEFINE)(?<p>(?&p)))(?&p)","aab"),
        (r"(?R)?a","aab"),(r"(?<p>a|(?&p))","aab"),(r"(?<p>(?&p)|a)","aab"),
        (r"(?<p>a?(?&p))","aab"),(r"(?<p>(?=a)(?&p))","aab"),(r"(?<p>(?&p){0})","aab"),
    ]
    for mode in ("ansi","wide"):
        for index,(pattern,text) in enumerate(explicit):
            yield dict(name=f"explicit_{index}",mode=mode,pattern=pattern,text=text,case=True,dot=False)
    rng=random.Random(0x569AC1)
    atoms=["a","b","c",".","[ab]","[^a]",r"\w",r"\d",r"\h",r"\R",r"\X","(a)","(b?)","(?:ab|a)","(a|b)","(?=a)","(?!b)","(?<=a)","(?<!c)"]
    quantifiers=["","?","*","+","{1,3}","??","*?","+?","*+","++"]
    alphabet="abc \r\n"
    for index in range(12000):
        pattern="".join(rng.choice(atoms)+rng.choice(quantifiers) for _ in range(rng.randrange(1,4)))
        if rng.randrange(4)==0: pattern+="|"+rng.choice(atoms)
        if rng.randrange(5)==0: pattern="("+pattern+r")\1"
        text="".join(rng.choice(alphabet)for _ in range(rng.randrange(0,9)))
        yield dict(name=f"generated_{index}",mode="wide"if index&1 else"ansi",pattern=pattern,text=text,case=bool(rng.randrange(2)),dot=bool(rng.randrange(2)))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("oracle",type=Path);parser.add_argument("candidate",type=Path);parser.add_argument("--report",type=Path,required=True)
    args=parser.parse_args();requests=list(cases());native=run(args.oracle.resolve(strict=True),requests);rust=run(args.candidate.resolve(strict=True),requests)
    rows=[]
    for case,expected,actual in zip(requests,native,rust,strict=True):
        passed=expected==actual or expected.startswith("error")and actual.startswith("error") or expected.startswith("runtime-error")and actual.startswith("runtime-error")
        rows.append(case|dict(oracle=expected,candidate=actual,passed=passed))
        if not passed: print(f"DIFF {case['mode']} {case['name']} pattern={case['pattern']!r} input={case['text']!r}: {expected!r} vs {actual!r}")
    report=dict(cases=len(rows),matches=sum(c['passed']for c in rows),differences=sum(not c['passed']for c in rows),results=rows)
    args.report.write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding="utf8")
    print(f"AUDIT {report['cases']} cases, {report['matches']} equal, {report['differences']} different")


if __name__=="__main__":main()
