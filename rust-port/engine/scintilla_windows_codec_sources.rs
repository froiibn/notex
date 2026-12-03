use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "std::string StringEncode(std::wstring_view wsv, int codePage)",
            0,
        ),
        (
            "std::wstring StringDecode(std::string_view sv, int codePage)",
            1,
        ),
        (
            "std::wstring StringMapCase(std::wstring_view wsv, DWORD mapFlags)",
            2,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let (view, out) = if kind == 1 {
            ("std::string_view", "std::wstring")
        } else if kind == 0 {
            ("std::wstring_view", "std::string")
        } else {
            ("std::wstring_view", "std::wstring")
        };
        let input = if kind == 1 { "sv" } else { "wsv" };
        let page = if kind == 2 {
            "mapFlags"
        } else {
            "static_cast<DWORD>(codePage)"
        };
        let measure = match kind {
            0 => "MultiByteLenFromWideChar(c.flags,c.input)",
            1 => "WideCharLenFromMultiByte(c.flags,c.input)",
            _ => {
                "::LCMapStringW(LOCALE_SYSTEM_DEFAULT,c.flags,c.input.data(),static_cast<int>(c.input.length()),nullptr,0)"
            }
        };
        let convert = match kind {
            0 => "MultiByteFromWideChar(c.flags,c.input,c.output.data(),a)",
            1 => "WideCharFromMultiByte(c.flags,c.input,c.output.data(),a)",
            _ => {
                "::LCMapStringW(LOCALE_SYSTEM_DEFAULT,c.flags,c.input.data(),static_cast<int>(c.input.length()),c.output.data(),static_cast<int>(a))"
            }
        };
        let body = format!(
            "{signature}{{\nstruct Context{{{view} input;DWORD flags;{out} output;std::exception_ptr failure;}};Context context{{{input},{page},{{}},{{}}}};\nconst auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{{auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{{switch(op){{case 0:*reply=c.input.empty();break;case 1:*reply={measure};break;case 2:{{{out} allocated(static_cast<size_t>(a),0);c.output=std::move(allocated);break;}}case 3: {convert};break;}}return true;}}catch(...){{c.failure=std::current_exception();return false;}}}};\nnotex_windows_codec(&context,native,{kind},0);if(context.failure)std::rethrow_exception(context.failure);return std::move(context.output);\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    for (signature, kind) in [
        (
            "std::string ScintillaWin::UTF8FromEncoded(std::string_view encoded) const",
            3,
        ),
        (
            "std::string ScintillaWin::EncodedFromUTF8(std::string_view utf8) const",
            4,
        ),
        (
            "std::string ScintillaWin::CaseMapString(const std::string &s, CaseMapping caseMapping)",
            5,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let (input, caseinput, parameter) = match kind {
            3 => ("encoded", "nullptr", "0"),
            4 => ("utf8", "nullptr", "0"),
            _ => ("s", "&s", "static_cast<int>(caseMapping)"),
        };
        let body = format!(
            "{signature}{{\nstatic_assert(static_cast<int>(CaseMapping::same)==0&&static_cast<int>(CaseMapping::upper)==1);\nstruct Context{{const ScintillaWin &d;std::string_view input;const std::string *caseInput;std::wstring decoded,mapped;std::string result;std::exception_ptr failure;}};Context context{{*this,{input},{caseinput},{{}},{{}},{{}},{{}}}};\n{DOCUMENT_CALLBACK}\nnotex_windows_codec(&context,native,{kind},{parameter});if(context.failure)std::rethrow_exception(context.failure);return std::move(context.result);\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source.find("std::string StringEncode(").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_codec.inc"), original).unwrap();
    fs::write(output.join("notex_windows_codec_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
using NotexWindowsCodecCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" void notex_windows_codec(void *,NotexWindowsCodecCall,int,int)noexcept;
static_assert(CpUtf8==65001&&LCMAP_LINGUISTIC_CASING==0x01000000&&LCMAP_UPPERCASE==0x200&&LCMAP_LOWERCASE==0x100);
"#;
const DOCUMENT_CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
 case 0:*reply=c.input.empty();break;case 4:*reply=c.d.IsUnicodeMode();break;case 5:{std::string copied(c.input);c.result=std::move(copied);break;}
 case 6:*reply=c.d.CodePageOfDocument();break;case 7:c.decoded=StringDecode(c.input,static_cast<int>(a));break;
 case 8:c.result=StringEncode(c.decoded,static_cast<int>(a));break;
 case 11:c.result=StringEncode(c.mapped,static_cast<int>(a));break;
 case 9:c.result=CaseConvertString(*c.caseInput,a?CaseConversion::upper:CaseConversion::lower);break;
 case 10:c.mapped=StringMapCase(c.decoded,static_cast<DWORD>(a));break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;


