"""Inventory remaining original Editor.cxx bodies against generated product copy.

Classifies known partial migrations separately. Counts are source workload, never
feature-completion percentages; short native ABI forwarding methods remain visible.
"""
import argparse
from collections import Counter,defaultdict
import json
from pathlib import Path
import re
from upstream_inputs import upstream_dir

PARTIAL={"MoveSelectedLines","ChangeCaseOfSelection","LinesSplit","LineReverse","DelWordOrLine","LineTranspose","PasteRectangular"}


def end_brace(text,opening):
    depth=0;index=opening;state="code"
    while index<len(text):
        ch=text[index];pair=text[index:index+2]
        if state=="line":
            if ch=="\n":state="code"
        elif state=="block":
            if pair=="*/":state="code";index+=1
        elif state in ('"',"'"):
            if ch=="\\":index+=1
            elif ch==state:state="code"
        elif pair=="//":state="line";index+=1
        elif pair=="/*":state="block";index+=1
        elif ch in ('"',"'"):state=ch
        elif ch=="{":depth+=1
        elif ch=="}":
            depth-=1
            if depth==0:return index+1
        index+=1
    raise AssertionError("Unbalanced Editor function")


def functions(text):
    ordinal=Counter()
    for match in re.finditer(r"(?m)^[^\n{};]*\bEditor::(~?\w+)\s*\(",text):
        opening=text.find("{",match.end());semicolon=text.find(";",match.end())
        if semicolon>=0 and semicolon<opening:continue
        end=end_brace(text,opening);name=match[1];number=ordinal[name];ordinal[name]+=1
        yield (name,number),dict(name=name,overload=number,line=text.count("\n",0,match.start())+1,signature=" ".join(text[match.start():opening].split()),body=text[opening:end],lines=text[opening:end].count("\n")+1)


def category(name):
    if name=="WndProc":return "message dispatch"
    if re.search(r"Button|Mouse|Dwell|Drag|Drop|Cursor|HotSpot|MarginClick|PositionFrom|WordSelection|LineSelection|MoveExtends",name):return "mouse, drag, selection geometry"
    if re.search(r"Notify|Modification|Macro|ContainerNeeds",name):return "notifications and document changes"
    if re.search(r"Paint|Wrap|Scroll|Redraw|Invalidate|Surface|Layout|RangeDisplay|DisplayLine|Location|Rectangle|PositionFrom|XY|Origin|View|Visible|Style|PixMap|FormatRange",name):return "rendering, styling, wrapping and viewport"
    if re.search(r"Select|Insert|Paste|Clear|Cut|Copy|Line|Word|Char|Indent|Case|Undo|Redo|Position|Caret|Key|Duplicate|NewLine|Delete|AddText|Target|Find|Search|Tag|UTF|DocumentStart|DocumentEnd",name):return "editing, navigation, search and selection"
    return "state, properties and native ABI"


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("generated",type=Path);parser.add_argument("--json",type=Path,required=True);parser.add_argument("--markdown",type=Path,required=True);parser.add_argument("--pending",default="",help="Comma-separated fully staged method names not yet wired in generated source")
    args=parser.parse_args();repository=Path(__file__).resolve().parents[2]
    original=dict(functions((upstream_dir(repository)/"scintilla/src/Editor.cxx").read_text(encoding="utf-8")))
    generated=dict(functions(args.generated.read_text(encoding="utf-8")));pending=set(filter(None,args.pending.split(",")))
    dispatch_pending=repository/"rust-port/engine/editor_dispatch_pending.json"
    dispatch_pending=({key:value for key,value in json.loads(dispatch_pending.read_text(encoding="utf-8")).items()if key!="pending"}|{"inventory":str(dispatch_pending)})if dispatch_pending.exists()else None
    abi_path=repository/"rust-port/engine/native_editor_abi_review.json"
    abi_review={(x["name"],x["overload"]):x for x in json.loads(abi_path.read_text(encoding="utf-8"))["entries"]}if abi_path.exists()else{}
    rows=[]
    for key,item in original.items():
        current=generated.get(key);body=current["body"]if current else "";marker="notex_"in body
        review=abi_review.get(key);normalized="".join(re.sub(r"//[^\n]*|/\*.*?\*/","",body,flags=re.S).split())
        if review and normalized==review["normalized_body"]:status="reviewed native ABI / passive default"
        elif item["name"]in pending and not marker:status="staged, independently validated"
        elif item["name"]=="WndProc" and "notex_editor_dispatch"in body:status="Rust control flow / native ABI"if dispatch_pending and dispatch_pending.get("pending_messages",1)==0 else "partial migration"
        elif marker:status="partial migration"if item["name"]in PARTIAL and "notex_editor_legacy_full"not in body and "notex_editor_legacy_paste"not in body else "Rust control flow / native ABI"
        else:
            plain=re.sub(r"//[^\n]*|/\*.*?\*/","",body,flags=re.S)
            flow=bool(re.search(r"\b(if|for|while|switch|do|try)\b",plain))
            status="remaining native algorithm"if flow or item["lines"]>8 else "short native helper / ABI (review)"
        rows.append({key:value for key,value in item.items()if key!="body"}|dict(category=category(item["name"]),status=status,generated_line=current["line"]if current else None))
    counts=Counter(row["status"]for row in rows);
    report=dict(dispatch_pending=dispatch_pending,generated=str(args.generated.resolve()),method_overloads=len(rows),counts=dict(counts),rows=rows)
    args.json.parent.mkdir(parents=True,exist_ok=True);args.json.write_text(json.dumps(report,indent=2),encoding="utf-8")
    sections=defaultdict(list)
    for row in rows:
        if row["status"]in ("remaining native algorithm","partial migration","short native helper / ABI (review)"):sections[row["category"]].append(row)
    output=["# Remaining Editor native source inventory","",f"Generated source: `{report['generated']}`", "", "Counts describe method bodies/overloads and source workload. They do not measure feature parity or overall port completion.","",*[f"- {status}: {count}"for status,count in counts.items()],""]
    if dispatch_pending:output.extend(["## WndProc handler migration", "", f"{dispatch_pending.get('simple_messages',0)} of {dispatch_pending.get('messages',0)} message handlers have mapped Rust controllers; {dispatch_pending.get('pending_messages',0)} complex handlers remain native. Exact inventory: `{dispatch_pending['inventory']}`.", ""])
    for group,items in sections.items():
        output.extend([f"## {group}","", "| Original line | Method signature | Original lines | Status |","| ---: | --- | ---: | --- |"])
        for row in sorted(items,key=lambda row:row["line"]):output.append(f"| {row['line']} | `{row['signature']}` | {row['lines']} | {row['status']} |")
        output.append("")
    args.markdown.write_text("\n".join(output),encoding="utf-8")
    print(json.dumps(dict(dispatch_pending=dispatch_pending,method_overloads=len(rows),counts=dict(counts),remaining_categories={group:dict(overloads=len(items),original_lines=sum(row["lines"]for row in items))for group,items in sections.items()}),indent=2))


if __name__=="__main__":main()
