use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let signature="Editor::Editor() : durationWrapOneByte(wrapOneByteExpected, wrapOneByteMinimum, wrapOneByteMaximum)";let first=source.find(signature).unwrap();let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;
 let hash=source[first..end].bytes().fold(0xcbf29ce484222325u64,|hash,byte|(hash^u64::from(byte)).wrapping_mul(0x100000001b3));assert_eq!(hash,0x1bae3ada3464fcc8,"review changed editor initial state");
 fs::write(output.join("notex_reference_editor_defaults_body.inc"),&source[open+1..end-1]).unwrap();
 for name in ["editor_defaults_body.inc","editor_defaults_fields.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let body=fs::read_to_string(manifest.join("engine/editor_defaults_body.inc")).unwrap();source.replace_range(open+1..end-1,&body);
 let mut clocks=String::new();let mut port_clocks=String::new();
 for(old,new)in[
  ("Timer::Timer() noexcept :\n\t\tticking(false), ticksToWait(0), tickerID{} {}","Timer::Timer()noexcept{int64_t value[3];notex_editor_clock_defaults(false,value);ticking=static_cast<bool>(value[0]);ticksToWait=static_cast<int>(value[1]);tickerID=reinterpret_cast<TickerID>(value[2]);}"),
  ("Idler::Idler() noexcept :\n\t\tstate(false), idlerID(nullptr) {}","Idler::Idler()noexcept{int64_t value[3];notex_editor_clock_defaults(true,value);state=static_cast<bool>(value[0]);idlerID=reinterpret_cast<IdlerID>(value[2]);}")
 ]{assert!(source.contains(old));clocks.push_str(old);clocks.push('\n');port_clocks.push_str(new);port_clocks.push('\n');source.replace_range(source.find(old).unwrap()..source.find(old).unwrap()+old.len(),new);}
 fs::write(output.join("notex_reference_editor_clock.inc"),clocks).unwrap();fs::write(output.join("notex_editor_clock.inc"),port_clocks).unwrap();
 let mut keys=String::new();let mut port_keys=String::new();
 for(kind,name)in[("KeyMod","KeyModFromWParam"),("Keys","KeysFromWParam")]{let signature=format!("constexpr {kind} {name}(uptr_t x)");let first=source.find(&signature).unwrap();let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;keys.push_str(&source[first..end]);keys.push('\n');let expression=if kind=="Keys"{"x&0xffff"}else{"x>>16"};let modifier=if kind=="Keys"{"false"}else{"true"};let changed=format!("{signature}{{if(!__builtin_is_constant_evaluated())return static_cast<{kind}>(notex_editor_key_field(x,{modifier}));return static_cast<{kind}>({expression});}}\n");source.replace_range(first..end,&changed);port_keys.push_str(&changed);}
 fs::write(output.join("notex_reference_editor_key_fields.inc"),keys).unwrap();fs::write(output.join("notex_editor_key_fields.inc"),port_keys).unwrap();
 source.insert_str(0,"#include <array>\n#include <cstdint>\nextern \"C\" void notex_editor_defaults(int64_t*)noexcept;\nextern \"C\" void notex_editor_clock_defaults(bool,int64_t*)noexcept;\nextern \"C\" int32_t notex_editor_key_field(uintptr_t,bool)noexcept;\n");
}
pub fn header(output:&Path){
 let path=output.join("Editor.h");let mut source=fs::read_to_string(&path).unwrap();
 for(name,kind)in[("CaretPolicySlop","CaretPolicy"),("VisiblePolicySlop","VisiblePolicy")]{
  let first=source.find(&format!("struct {name} {{")).unwrap();let end=first+source[first..].find("\n};").unwrap()+3;fs::write(output.join(format!("notex_reference_{name}.inc")),&source[first..end]).unwrap();
  let extra=if name=="CaretPolicySlop"{format!("{name}(Scintilla::{kind} p,intptr_t s)noexcept: {name}(static_cast<uintptr_t>(p),s){{}}\n")}else{String::new()};
  let changed=format!("struct {name}{{Scintilla::{kind} policy;int slop;{extra}{name}(uintptr_t p=0,intptr_t s=0)noexcept{{const auto bits=notex_editor_slop(p,s);policy=static_cast<Scintilla::{kind}>(static_cast<int32_t>(bits));slop=static_cast<int32_t>(bits>>32);}}}};");source.replace_range(first..end,&changed);fs::write(output.join(format!("notex_{name}.inc")),changed).unwrap();
 }
 source.insert_str(0,"#include <cstdint>\nextern \"C\" uint64_t notex_editor_slop(uintptr_t,intptr_t)noexcept;\n");fs::write(path,source).unwrap();
}
