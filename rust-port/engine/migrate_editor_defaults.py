"""Offline generator: Rust default values and native typed field assignments."""
from pathlib import Path
import json,re
root=Path(__file__).resolve().parent.parent
original=(root.parent/'scintilla/src/Editor.cxx').read_text()
signature='Editor::Editor() : durationWrapOneByte(wrapOneByteExpected, wrapOneByteMinimum, wrapOneByteMaximum)'
start=original.index(signature);opening=original.index('{',start);end=original.index('\n}\n',opening)+2
method=original[start:end]
fingerprint=0xcbf29ce484222325
for byte in method.encode():fingerprint=((fingerprint^byte)*0x100000001b3)&((1<<64)-1)
named=json.loads((root/'engine/editor_default_values.json').read_text())
values=[];checks=[];fields=[]
def slot(value):
 index=len(values);values.append(value);return f'defaults[{index}]'
def number(expression):
 expression=expression.strip()
 if expression in named:
  value=named[expression]
  if expression not in ('true','false'):checks.append(f'static_assert(static_cast<int64_t>({expression})=={value});')
  return slot(value)
 return slot(int(float(expression.rstrip('f'))))
def assignment(match):
 field,expression=match.groups();expression=expression.strip()
 if expression=='SelectionSegment()':
  # A default empty value object; no project branch or runtime algorithm.
  fields.extend(['targetRange.start.Position()','targetRange.end.Position()'])
  return match[0]
 if expression.startswith('Point('):
  x,y=expression[6:-1].split(',');fields.extend([field+'.x',field+'.y'])
  return f'\t{field}=Point({number(x)},{number(y)});'
 if expression.startswith('SelectionPosition('):
  value=number(expression[len('SelectionPosition('):-1]);fields.extend([field+'.Position()',field+'.VirtualSpace()'])
  return f'\t{field}=SelectionPosition({value});'
 if expression.startswith('{'):
  if field=='caretPolicies.x':a,b=slot(9),slot(50)
  elif field=='caretPolicies.y':a,b=slot(8),slot(0)
  elif field=='visiblePolicy':a,b=slot(0),slot(0)
  else:raise ValueError((field,expression))
  kind='uintptr_t' if field=='visiblePolicy' else 'Scintilla::CaretPolicy'
  checks.append('static_assert(static_cast<int>(CaretPolicy::Slop|CaretPolicy::Even)==9&&static_cast<int>(CaretPolicy::Even)==8);')
  fields.extend([field+'.policy',field+'.slop'])
  return f'\t{field}={{static_cast<{kind}>({a}),{b}}};'
 fields.append(field)
 return f'\t{field}=static_cast<decltype({field})>({number(expression)});'
body=re.sub(r'^\t([\w.]+) = (.+);$',assignment,original[opening+1:end-1],flags=re.M)
body='\n std::array<int64_t,'+str(len(values))+'>defaults;notex_editor_defaults(defaults.data());\n'+'\n'.join(dict.fromkeys(checks))+'\n'+body
rust='''//! Original editor default values, with native fields retaining their ABI.
#[unsafe(no_mangle)]unsafe extern "C" fn notex_editor_defaults(output:*mut i64){
 const VALUES:[i64;COUNT]=[VALUES];
 unsafe{std::ptr::copy_nonoverlapping(VALUES.as_ptr(),output,VALUES.len())};
}
#[unsafe(no_mangle)]unsafe extern "C" fn notex_editor_clock_defaults(idler:bool,output:*mut i64){
 const TIMER:[i64;3]=[0,0,0];const IDLER:[i64;3]=[0,0,0];
 let values=if idler{&IDLER}else{&TIMER};unsafe{std::ptr::copy_nonoverlapping(values.as_ptr(),output,3)};
}
#[unsafe(no_mangle)]extern "C" fn notex_editor_slop(policy:usize,slop:isize)->u64{
 u64::from(policy as u32)|(u64::from(slop as u32)<<32)
}
#[unsafe(no_mangle)]extern "C" fn notex_editor_key_field(value:usize,modifiers:bool)->i32{
 if modifiers{(value>>16)as i32}else{(value&0xffff)as i32}
}
'''.replace('COUNT',str(len(values))).replace('[VALUES]','['+','.join(map(str,values))+']')
stage=root/'target/verification/native-engine-x64/editor-defaults/staged'
for name,text in {'src/scintilla_editor_defaults.rs':rust,'engine/editor_defaults_body.inc':body,'engine/editor_defaults_fields.inc':','.join(f'static_cast<int64_t>({field})' for field in fields),'engine/editor_defaults_manifest.json':json.dumps(dict(fingerprint=f'{fingerprint:016x}',count=len(values),fields=fields),indent=2)+'\n'}.items():
 path=stage/name;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(text)
print(json.dumps(dict(fingerprint=f'{fingerprint:016x}',count=len(values),fields=len(fields))))
