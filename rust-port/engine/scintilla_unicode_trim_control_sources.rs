use std::{fs,path::{Path,PathBuf}};
fn method(source:&str,signature:&str)->String{let first=source.find(signature).unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;source[first..end].to_owned()}
pub fn prepare(repository:&Path,manifest:&Path,output:&Path)->[PathBuf;2]{
 let mut unicode=fs::read_to_string(manifest.join("engine/scintilla_unicode.cxx")).unwrap().replace("\r\n","\n");
 let original=method(&unicode,"int UTF8Classify(const unsigned char *text");
 unicode=unicode.replace(&original,"int UTF8Classify(const unsigned char*text,size_t length)noexcept{return notex_unicode_native_classify(text,length);}");
 let original_draw=method(&unicode,"int UTF8DrawBytes(");
 unicode=unicode.replace(&original_draw,"int UTF8DrawBytes(const char*text,size_t length)noexcept{return notex_unicode_native_draw_bytes(reinterpret_cast<const unsigned char*>(text),length);}");
 unicode.insert_str(0,"#include <cstddef>\nextern \"C\" int notex_unicode_native_classify(const unsigned char*,size_t)noexcept;\nextern \"C\" int notex_unicode_native_draw_bytes(const unsigned char*,size_t)noexcept;\n");
 fs::write(output.join("notex_reference_native_unicode_control.inc"),format!("{original}\n{original_draw}\n")).unwrap();
 let mut trim=fs::read_to_string(manifest.join("engine/scintilla_document_trim.cxx")).unwrap().replace("\r\n","\n");
 let old=method(&trim,"void Document::TrimReplacement(");
 let adapter=r#"
struct NotexDocumentTrimRequest{const unsigned char*text;size_t textLen;intptr_t start,end;const unsigned char*left;size_t leftLen;const unsigned char*second;size_t totalLen;size_t prefix,suffix;};
extern "C" void notex_document_trim_control(void*,void(*)(void*,int,NotexDocumentTrimRequest*)noexcept,NotexDocumentTrimRequest*)noexcept;
void Document::TrimReplacement(std::string_view&text,Range&range)const noexcept{
 struct Context{const Document&document;std::string_view&text;Range&range;};Context c{*this,text,range};NotexDocumentTrimRequest r{};
 notex_document_trim_control(&c,[](void*opaque,int op,NotexDocumentTrimRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);switch(op){
 case 0:r->text=reinterpret_cast<const unsigned char*>(c.text.data());r->textLen=c.text.size();r->start=c.range.start;r->end=c.range.end;break;
 case 1:{const auto view=c.document.cb.AllView();r->left=reinterpret_cast<const unsigned char*>(view.segment1);r->leftLen=view.length1;r->second=reinterpret_cast<const unsigned char*>(view.segment2);r->totalLen=view.length;break;}
 case 2:c.text.remove_prefix(r->prefix);break;case 3:c.text.remove_suffix(r->suffix);break;case 4:c.range.start=r->start;break;case 5:c.range.end=r->end;break;
 }},&r);
}
"#;
 trim=trim.replace(&old,adapter);
 let original=fs::read_to_string(repository.join("scintilla/src/Document.cxx")).unwrap().replace("\r\n","\n");
 fs::write(output.join("notex_reference_document_trim_control.inc"),method(&original,"void Document::TrimReplacement(")).unwrap();
 fs::write(output.join("notex_document_trim_control_adapter.inc"),adapter).unwrap();
 let paths=[output.join("notex_scintilla_unicode.cxx"),output.join("notex_scintilla_document_trim.cxx")];for(path,source)in paths.iter().zip([unicode,trim]){fs::write(path,source).unwrap();}paths
}
