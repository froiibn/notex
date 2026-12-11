"""Differential real Windows completion popups, owner drawing and SCI protocols.

Private portable copies and UI-thread DLL; no installed profile or plugin changes.
Both hosts use the same bounds. The fixture clears only its private UI thread's
keyboard focus before sending synchronous SCI, key, wheel, and resize messages;
desktop activation cannot interrupt these completion API and rendering snapshots.
Focus-loss cancellation is covered by the native Windows lifecycle reference tests.
"""
import argparse
import ctypes
import hashlib
import itertools
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_remaining_lexer_smoke import pe_x64
from upstream_inputs import upstream_dir


def cases():
    result=[]
    bases=[("empty","",""),("case","Alpha?1 alpha?2 beta?3 gamma?1","a"),("custom","zulu?1 alpha?2 Beta?3 alpine?1","al"),("type","zero?1?2 one?3 two?0 ","o"),("unicode","가나다?1 가마?2 한글?3 Alpha?0","가")]
    for index,(base,cp,technology,order,ignore,options) in enumerate(itertools.product(bases,(65001,949),(0,1,3),(0,1,2),(0,1),(0,1))):
        name,text,prefix=base;encoding="utf-8"if cp==65001 else"cp949"
        separator=ord("|")if index%7==0 else ord(" ");typesep=ord(":")if index%7==0 else ord("?")
        rendered=text.replace(" ",chr(separator)).replace("?",chr(typesep)).encode(encoding);word=prefix.encode(encoding)
        result.append(dict(name=f"{name}/cp{cp}/technology{technology}/order{order}/ignore{ignore}/options{options}",cp=cp,technology=technology,order=order,ignore=ignore,options=options,behaviour=index%2,auto_hide=int(index%5!=0),width=(0,25,80)[index%3],height=(3,9,15)[index%3],separator=separator,typesep=typesep,entered=len(word),list=rendered,prefix=word,document=b"prefix:"+word))
    return result


def build(repository,folder,compiler):
    source=repository/"rust-port/tests/native_autocomplete_live_plugin.cxx";dll=folder/"CompletionLiveFixture.dll"
    includes=[upstream_dir(repository)/"PowerEditor/src/MISC/PluginsManager",upstream_dir(repository)/"scintilla/include"]
    if Path(compiler).stem.casefold()in("cl","cl.exe"):
        command=[compiler,"/nologo","/LD","/MT","/EHsc","/std:c++17","/utf-8","/O2","/DUNICODE","/D_UNICODE",*[f"/I{path}"for path in includes],str(source),f"/Fe:{dll}",f"/Fo:{folder}/","/link","user32.lib"]
    else:
        command=[compiler,"-std=c++17","-shared","-O2","-DUNICODE","-D_UNICODE","-static-libstdc++","-static-libgcc",*[argument for path in includes for argument in("-I",str(path))],str(source),"-o",str(dll),"-luser32"]
    completed=subprocess.run(command,capture_output=True,text=True)
    if completed.returncode:raise RuntimeError(completed.stdout+completed.stderr)
    pe_x64(dll);return dll


def smoke(executable,dll,folder,selected,timeout):
    folder.mkdir();binary=folder/"NoteX.exe";shutil.copy2(executable,binary);document=folder/"fixture.txt";document.write_bytes(b"");request=folder/"request.tsv";result=folder/"result.tsv"
    with request.open("w",encoding="ascii",newline="\n")as out:
        for index,case in enumerate(selected):
            fields=[index,*[case[key]for key in("cp","technology","options","order","ignore","behaviour","auto_hide","width","height","separator","typesep","entered")],case["list"].hex(),case["prefix"].hex(),case["document"].hex()]
            out.write("\t".join(map(str,fields))+"\n")
    env=dict(os.environ,NOTEX_AUTOC_LIVE_REQUEST=str(request),NOTEX_AUTOC_LIVE_RESULT=str(result));env.pop("NOTEX_PROFILE_DIR",None)
    process=subprocess.Popen([str(binary),"--multi-instance","--no-session","--profile",str(folder/"profile"),"--plugin",str(dll),"--",str(document)],cwd=folder,env=env)
    try:
        code=process.wait(timeout=timeout)
        if code:raise AssertionError(f"Completion fixture exited {code}: {executable}")
        rows=result.read_text(encoding="ascii").splitlines();groups=[[]for _ in selected]
        for row in rows:
            if row.startswith("ERROR"):raise AssertionError(row)
            fields=row.split("\t");groups[int(fields[0])].append(fields[1:])
        if any(len(group)!=7 for group in groups):raise AssertionError("Missing UI-thread completion snapshots")
        return groups
    finally:
        if process.poll()is None:process.kill();process.wait(timeout=10)


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("original",type=Path);parser.add_argument("candidate",type=Path);parser.add_argument("--compiler",default="g++");parser.add_argument("--report",required=True,type=Path);parser.add_argument("--workspace",type=Path);parser.add_argument("--timeout",type=int,default=240);parser.add_argument("--filter");args=parser.parse_args()
    if ctypes.sizeof(ctypes.c_void_p)!=8:parser.error("Windows x64 Python required")
    original=args.original.resolve(strict=True);candidate=args.candidate.resolve(strict=True);pe_x64(original);pe_x64(candidate);selected=[case for case in cases()if not args.filter or args.filter in case["name"]]
    if not selected:raise AssertionError("No selected cases")
    with TemporaryDirectory(prefix="notex-autocomplete-live-",dir=args.workspace)as directory:
        root=Path(directory);dll=build(Path(__file__).resolve().parents[2],root,args.compiler)
        print(f"Collecting original {len(selected)} actual completion cases",flush=True);expected=smoke(original,dll,root/"original",selected,args.timeout)
        print(f"Collecting candidate {len(selected)} actual completion cases",flush=True);actual=smoke(candidate,dll,root/"candidate",selected,args.timeout)
    results=[]
    for case,first,second in zip(selected,expected,actual,strict=True):
        passed=first==second;results.append(dict(name=case["name"],passed=passed,observations=len(first),**({}if passed else dict(original=first,candidate=second))))
        if not passed:print(f"FAIL {case['name']}: {first[:1]} != {second[:1]}",flush=True)
    report=dict(original=str(original),candidate=str(candidate),original_sha256=hashlib.sha256(original.read_bytes()).hexdigest(),candidate_sha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),cases=len(selected),observations=sum(map(len,expected)),failures=sum(not row["passed"]for row in results),results=results)
    args.report.parent.mkdir(parents=True,exist_ok=True);args.report.write_text(json.dumps(report,indent=2),encoding="utf-8")
    if report["failures"]:raise AssertionError(f"{report['failures']}/{len(selected)} actual completion cases differ")
    print(f"PASS actual Windows x64 completion: {len(selected)} cases, {report['observations']} popup/selection/owner-draw/complete/Undo snapshots",flush=True)


if __name__=="__main__":main()
