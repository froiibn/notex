use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before text");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows text source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "Sci::Position ScintillaWin::TargetAsUTF8(char *text) const",
            0,
        ),
        (
            "Sci::Position ScintillaWin::EncodedFromUTF8(const char *utf8, char *encoded) const",
            1,
        ),
        ("sptr_t ScintillaWin::GetTextLength()", 2),
        (
            "sptr_t ScintillaWin::GetText(uptr_t wParam, sptr_t lParam)",
            3,
        ),
        (
            "std::string ScintillaWin::EncodeWString(std::wstring_view wsv)",
            4,
        ),
    ] {
        let start = source.find(signature).expect("Windows text method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows text method end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let input = if kind == 1 { "utf8" } else { "nullptr" };
        let encoded = match kind {
            0 => "text",
            1 => "encoded",
            _ => "nullptr",
        };
        let wide = if kind == 3 {
            "static_cast<wchar_t *>(PtrFromSPtr(lParam))"
        } else {
            "nullptr"
        };
        let view = if kind == 4 { "wsv" } else { "{}" };
        let me = if kind < 2 {
            "*const_cast<ScintillaWin *>(this)"
        } else {
            "*this"
        };
        let requested = if kind == 3 { "wParam" } else { "0" };
        let present = match kind {
            0 => "text!=nullptr",
            1 => "encoded!=nullptr",
            3 => "lParam!=0",
            _ => "false",
        };
        let ret = if kind == 4 {
            "return std::move(context.bytes);"
        } else {
            "return result;"
        };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;const char *input;char *encoded;wchar_t *wide;std::wstring_view view;std::string bytes;std::wstring characters;UINT page;Sci::Position inputLength;std::exception_ptr failure;}};\nContext context{{{me},{input},{encoded},{wide},{view},{{}},{{}},0,0,{{}}}};\n{CALLBACK}\nconst Sci::Position result=notex_windows_text_policy(&context,native,{kind},{requested},{present});\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("Sci::Position ScintillaWin::TargetAsUTF8(")
        .expect("Windows text declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_windows_text.inc"), original)
        .expect("Windows text reference");
    fs::write(output.join("notex_windows_text_adapter.inc"), ported).expect("Windows text adapter");
}
const DECLARATIONS: &str = r#"
static_assert(CpUtf8==65001);
using NotexWindowsTextCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" Sci::Position notex_windows_text_policy(void *,NotexWindowsTextCall,int,size_t,bool) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.targetRange.Length();break;
 case 1:*reply=d.IsUnicodeMode();break;
 case 2:d.pdoc->GetCharRange(c.encoded,d.targetRange.start.Position(),a);break;
 case 3:c.bytes=d.RangeText(d.targetRange.start.Position(),d.targetRange.end.Position());break;
 case 4:c.characters=StringDecode(c.bytes,d.CodePageOfDocument());break;
 case 5:*reply=MultiByteLenFromWideChar(CpUtf8,c.characters);break;
 case 6:MultiByteFromWideChar(CpUtf8,c.characters,c.encoded,a);break;
 case 7:c.encoded[a]='\0';break;
 case 8:c.inputLength=a;*reply=WideCharLenFromMultiByte(CpUtf8,std::string_view(c.input,static_cast<size_t>(a)));break;
 case 9:c.characters.resize(static_cast<size_t>(a),L'\0');break;
 case 10:WideCharFromMultiByte(CpUtf8,std::string_view(c.input,static_cast<size_t>(c.inputLength)),c.characters.data(),a);break;
 case 11:*reply=MultiByteLenFromWideChar(d.CodePageOfDocument(),c.characters);break;
 case 12:MultiByteFromWideChar(d.CodePageOfDocument(),c.characters,c.encoded,a);break;
 case 13:*reply=d.pdoc->dbcsCodePage;break;
 case 14:*reply=d.pdoc->CountUTF16(0,d.pdoc->Length());break;
 case 15:c.page=d.CodePageOfDocument();break;
 case 16:*reply=d.pdoc->LinesTotal();break;
 case 17:*reply=d.pdoc->LineStart(a);break;
 case 18:c.bytes.resize(static_cast<size_t>(b));d.pdoc->GetCharRange(c.bytes.data(),a,b);break;
 case 19:*reply=WideCharLenFromMultiByte(c.page,c.bytes);break;
 case 20:*reply=d.GetTextLength();break;
 case 22:*reply=d.pdoc->GetRelativePositionUTF16(0,a);break;
 case 23:*reply=UTF16FromUTF8(c.bytes,c.wide,a);break;
 case 24:c.wide[a]=L'\0';break;
 case 25:c.characters.resize(static_cast<size_t>(a));break;
 case 26:WideCharFromMultiByte(c.page,c.bytes,c.characters.data(),c.characters.length());break;
 case 27:c.characters.copy(c.wide+a,static_cast<size_t>(b));break;
 case 28:*reply=UTF8Length(c.view);break;
 case 29:c.bytes.resize(static_cast<size_t>(a),'\0');break;
 case 30:UTF8FromUTF16(c.view,c.bytes.data(),a);break;
 case 31:c.bytes=StringEncode(c.view,d.CodePageOfDocument());break;
 case 32:memcpy(c.encoded,c.input,static_cast<size_t>(a));break;
 case 33:*reply=d.lengthForEncode;break;
 case 34:*reply=strlen(c.input);break;
 case 35:*reply=d.pdoc->Length();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
