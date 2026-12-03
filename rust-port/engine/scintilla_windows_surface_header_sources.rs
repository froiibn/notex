use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original platform header policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn header(output:&Path){
 let path=output.join("PlatWin.h");let mut source=fs::read_to_string(&path).expect("wheel generated PlatWin.h first").replace("\r\n","\n");
 let start=source.find("template<typename T, int lengthStandard>").unwrap();let end=source[start..].find("\n};").unwrap()+start+3;fs::write(output.join("notex_reference_windows_var_buffer.inc"),&source[start..end]).unwrap();
 let start=source.find("constexpr int stackBufferLength =").unwrap();let end=source[start..].find("\n};").unwrap()+start+3;fs::write(output.join("notex_reference_windows_text_wide.inc"),&source[start..end]).unwrap();
 replace(&mut source,"explicit VarBuffer(size_t length)","explicit VarBuffer(size_t length):buffer(nullptr){if(notex_windows_surface_header_predicate(0,length,lengthStandard))buffer=new T[length];else buffer=bufferStandard;}");
 replace(&mut source,"~VarBuffer() noexcept","~VarBuffer()noexcept{if(notex_windows_surface_header_predicate(1,reinterpret_cast<uintptr_t>(buffer),reinterpret_cast<uintptr_t>(bufferStandard))){delete[]buffer;buffer=nullptr;}}");
 replace(&mut source,"TextWide(std::string_view text, int codePage)",r#"TextWide(std::string_view text,int codePage):VarBuffer<wchar_t,stackBufferLength>(text.length()){
 struct Context{std::string_view text;int page;wchar_t*output;std::exception_ptr failure;}context{text,codePage,buffer,{}};
 const auto decode=[](void*opaque,unsigned kind,int*out)noexcept{auto&state=*static_cast<Context*>(opaque);try{switch(kind){case 0:*out=static_cast<int>(UTF16FromUTF8(state.text,state.output,state.text.length()));break;case 1:*out=::MultiByteToWideChar(state.page,0,state.text.data(),static_cast<int>(state.text.length()),state.output,static_cast<int>(state.text.length()));break;}return true;}catch(...){state.failure=std::current_exception();return false;}};
 notex_windows_text_wide(&context,codePage,&tlen,decode);if(context.failure)std::rethrow_exception(context.failure);
}"#);
 let original=replace(&mut source,"constexpr SIZE SizeOfRect(","constexpr SIZE SizeOfRect(RECT rc)noexcept{if(!__builtin_is_constant_evaluated()){int size[2]{};notex_windows_size_rect(rc.left,rc.top,rc.right,rc.bottom,size);return SIZE{size[0],size[1]};}return SIZE{rc.right-rc.left,rc.bottom-rc.top};}");fs::write(output.join("notex_reference_windows_size_rect.inc"),original).unwrap();
 replace(&mut source,"[[nodiscard]] explicit operator bool()", "[[nodiscard]] explicit operator bool()const noexcept{return notex_windows_surface_header_predicate(2,reinterpret_cast<uintptr_t>(hdc),reinterpret_cast<uintptr_t>(hbm));}");
 let marker="namespace Scintilla::Internal {";let at=source.find(marker).unwrap()+marker.len();source.insert_str(at,"\nextern \"C\" bool notex_windows_surface_header_predicate(unsigned,uintptr_t,uintptr_t)noexcept;\nextern \"C\" bool notex_windows_text_wide(void*,int,int*,bool(*)(void*,unsigned,int*)noexcept)noexcept;\nextern \"C\" void notex_windows_size_rect(int,int,int,int,int*)noexcept;\n");source.insert_str(0,"#include <exception>\n");
 let start=source.find("template<typename T, int lengthStandard>").unwrap();let end=source[start..].find("\n};").unwrap()+start+3;fs::write(output.join("notex_windows_var_buffer_adapter.inc"),&source[start..end]).unwrap();
 let start=source.find("constexpr int stackBufferLength =").unwrap();let end=source[start..].find("\n};").unwrap()+start+3;fs::write(output.join("notex_windows_text_wide_adapter.inc"),&source[start..end]).unwrap();
 let mut size=source.clone();let changed=replace(&mut size,"constexpr SIZE SizeOfRect(","");fs::write(output.join("notex_windows_size_rect_adapter.inc"),changed).unwrap();fs::write(path,source).unwrap();
}

