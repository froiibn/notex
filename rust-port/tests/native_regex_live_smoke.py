"""Compare actual Windows x64 Scintilla regex APIs in private portable copies.

Uses a UI-thread DLL, genuine Document/watchers/undo and the shipped editor ABI.
No personal profile, plugin directory or document is changed.
"""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_remaining_lexer_smoke import pe_x64
from upstream_inputs import upstream_dir

REGEX=0x00A00004


def cases():
    bases=[
        ("literal",b"ab aab",r"a","<$0>",True),
        ("captures",b"ab aa ab",r"(?<name>a)(b)?",r"$2:$+{name}:$1",True),
        ("backref",b"aab abb aa",r"(a|b)\1",r"[$1]",True),
        ("lookbehind_range",b"ab ab",r"(?<=a)b","X",True),
        ("negative_look",b"ab cb bb",r"(?<!a)b","Y",False),
        ("lookahead",b"ab ac",r"a(?=b)","Z",True),
        ("recursive",b"aabb ab aaabbb",r"(?<p>a(?&p)?b)",r"<$1>",True),
        ("subroutine",b"aa ab aa",r"(a)(?1)",r"$1",False),
        ("branch_reset",b"aa bb ab",r"(?|(a)|(b))\1",r"$1",True),
        ("define",b"aa bb aa",r"(?(DEFINE)(?<p>a))(?&p)",r"$+{p}",False),
        ("atomic_capture",b"ab ac a",r"(?>a(b))c|a",r"$1",False),
        ("keep",b"ab aab",r"a\Kb",r"<$0>",True),
        ("skip",b"ab ac b",r"a(*SKIP)(*FAIL)|b",r"Y",False),
        ("lazy",b"aaa b aa",r"a+?",r"$0",False),
        ("possessive",b"aaa b aa",r"a*+a",r"$0",False),
        ("empty_star",b"ab aab",r"a*",r"X",True),
        ("empty_lazy",b"ab aab",r"a*?",r"X",True),
        ("line_start",b"a\r\nb\na",r"^",r">",True),
        ("line_end",b"a\r\nb\na",r"$",r"<",True),
        ("word_boundary",b"ab aab",r"\b",r"|",True),
        ("crlf",b"a\r\nb\na",r"\R",r"/",True),
        ("dot",b"a\r\nb\na",r".+",r"$0",False),
        ("conditional",b"ab b ab",r"(a)?b",r"(?1YES:NO)",True),
        ("case_format",b"ab CD ab",r"([a-z]+)",r"\U$1\E",True),
        ("prefix_suffix",b"ab aa",r"(a)",r"$`|$0|$'",False),
        ("compile_error",b"abc",r"(",r"X",False),
        ("recursion_error",b"abc",r"(?R)",r"X",False),
        ("embedded_nul",b"a\0b ab",r"a.b",r"X",False),
    ]
    result=[]
    for name,text,pattern,replacement,replace in bases:
        for api in range(3):
            for backward in (False,True):
                result.append(dict(name=f"{name}/api{api}/{'backward' if backward else 'forward'}",cp=65001,text=text,pattern=pattern.encode(),replacement=replacement.encode(),replace=replace,flags=REGEX|0x20000000,start=len(text) if backward else 0,end=0 if backward else len(text),steps=5,api=api))
    for cp,text in [(0,b"ab aab\r\na"),(949,"가나다 ab aab".encode("cp949")),(65001,"한글é😀 ab aab\r\n마지막".encode())]:
        for pattern in (".",".+","[^a]+","(a)","(?<=a)b","^a",r"\A",r"\z",r"\G."):
            for start,end in ((0,len(text)),(len(text),0),(1,len(text)-1)):
                result.append(dict(name=f"codepage{cp}/{pattern}/{start}:{end}",cp=cp,text=text,pattern=pattern.encode(),replacement=b"$1",replace=False,flags=REGEX|0x20000000,start=start,end=end,steps=3,api=2))
    for empty in (0,0x20000000,0x40000000,0x80000000,0xC8000000):
        for pattern in ("^","$","a*","a*?",r"\b",r"\R"):
            for backward in (False,True):
                text=b"a\r\nb a";result.append(dict(name=f"empty{empty:x}/{pattern}/{backward}",cp=65001,text=text,pattern=pattern.encode(),replacement=b"X",replace=True,flags=REGEX|empty,start=len(text) if backward else 0,end=0 if backward else len(text),steps=6,api=2))
    text=b"a"*(2*1024*1024)+b"b\n"
    result.append(dict(name="large_2MiB",cp=65001,text=text,pattern=b"a+b",replacement=b"",replace=False,flags=REGEX|0x20000000,start=0,end=len(text),steps=1,api=2))
    return result


def build_helper(repository,folder,compiler):
    source=repository/"rust-port/tests/native_regex_live_plugin.cxx";dll=folder/"RegexLiveFixture.dll"
    includes=[upstream_dir(repository)/"PowerEditor/src/MISC/PluginsManager",upstream_dir(repository)/"scintilla/include"]
    if Path(compiler).stem.casefold() in ("cl","cl.exe"):
        command=[compiler,"/nologo","/LD","/MT","/EHsc","/std:c++17","/utf-8","/O2","/DUNICODE","/D_UNICODE",*[f"/I{path}" for path in includes],str(source),f"/Fe:{dll}",f"/Fo:{folder}/","/link","user32.lib"]
    else:
        command=[compiler,"-std=c++17","-shared","-O2","-DUNICODE","-D_UNICODE","-static-libstdc++","-static-libgcc",*[argument for path in includes for argument in ("-I",str(path))],str(source),"-o",str(dll),"-luser32"]
    subprocess.run(command,check=True,capture_output=True,text=True);pe_x64(dll);return dll


def smoke(executable,dll,folder,selected,timeout):
    folder.mkdir();binary=folder/"NoteX.exe";shutil.copy2(executable,binary)
    request=folder/"request.tsv";result=folder/"result.tsv";document=folder/"fixture.txt";document.write_bytes(b"")
    with request.open("w",encoding="ascii",newline="\n") as output:
        for index,case in enumerate(selected):
            fields=[index,case["cp"],case["flags"],case["start"],case["end"],case["steps"],case["api"],int(case["replace"]),case["pattern"].hex(),case["text"].hex(),case["replacement"].hex()]
            output.write("\t".join(map(str,fields))+"\n")
    env=dict(os.environ,NOTEX_REGEX_LIVE_REQUEST=str(request),NOTEX_REGEX_LIVE_RESULT=str(result));env.pop("NOTEX_PROFILE_DIR",None)
    process=subprocess.Popen([str(binary),"--multi-instance","--no-session","--profile",str(folder/"profile"),"--plugin",str(dll),"--",str(document)],cwd=folder,env=env)
    try:
        code=process.wait(timeout=timeout)
        if code:raise AssertionError(f"Private regex process exited {code}: {executable}")
        rows=result.read_text(encoding="ascii").splitlines()
        if any(line.startswith("ERROR") for line in rows):raise AssertionError(rows[-1])
        groups=[[]for _ in selected]
        for row in rows:
            fields=row.split("\t");groups[int(fields[0])].append(fields[1:])
        if any(not group for group in groups):raise AssertionError("Live DLL did not report every case")
        return groups
    finally:
        if process.poll() is None:process.kill();process.wait(timeout=10)


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("original",type=Path);parser.add_argument("candidate",type=Path);parser.add_argument("--compiler",default="g++");parser.add_argument("--report",type=Path,required=True);parser.add_argument("--workspace",type=Path);parser.add_argument("--timeout",type=int,default=180);parser.add_argument("--filter")
    args=parser.parse_args()
    if ctypes.sizeof(ctypes.c_void_p)!=8:parser.error("Windows x64 Python required")
    original=args.original.resolve(strict=True);candidate=args.candidate.resolve(strict=True);pe_x64(original);pe_x64(candidate)
    selected=[case for case in cases()if not args.filter or args.filter in case["name"]]
    if not selected:raise AssertionError("No selected cases")
    with TemporaryDirectory(prefix="notex-regex-live-",dir=args.workspace) as directory:
        root=Path(directory);dll=build_helper(Path(__file__).resolve().parents[2],root,args.compiler)
        print(f"Collecting original {len(selected)} live regex cases",flush=True);expected=smoke(original,dll,root/"original",selected,args.timeout)
        print(f"Collecting candidate {len(selected)} live regex cases",flush=True);actual=smoke(candidate,dll,root/"candidate",selected,args.timeout)
    results=[]
    for case,first,second in zip(selected,expected,actual,strict=True):
        passed=first==second;results.append(dict(name=case["name"],passed=passed,observations=len(first),**({}if passed else dict(original=first,candidate=second))))
        if not passed:print(f"FAIL {case['name']}: {first[:2]} != {second[:2]}",flush=True)
    report=dict(original=str(original),candidate=str(candidate),original_sha256=hashlib.sha256(original.read_bytes()).hexdigest(),candidate_sha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),cases=len(selected),observations=sum(map(len,expected)),failures=sum(not row["passed"]for row in results),results=results)
    args.report.parent.mkdir(parents=True,exist_ok=True);args.report.write_text(json.dumps(report,indent=2),encoding="utf-8")
    if report["failures"]:raise AssertionError(f"{report['failures']}/{len(selected)} actual Windows regex cases differ")
    print(f"PASS actual Windows x64 regex: {len(selected)} cases, {report['observations']} API/capture/replacement/undo snapshots",flush=True)


if __name__=="__main__":main()
