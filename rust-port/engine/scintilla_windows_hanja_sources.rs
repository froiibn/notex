use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let mut source = fs::read_to_string(repository.join("scintilla/win32/HanjaDic.cxx"))
        .unwrap()
        .replace("\r\n", "\n");
    let first = source.find("class HanjaDic {").unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    let mut original = source[first..last].to_owned();
    original.push('\n');
    for (signature, body) in [
        (
            "\tbool OpenHanjaDic(LPCOLESTR lpszProgID) noexcept",
            OPEN_ONE,
        ),
        ("\tbool Open() noexcept", OPEN),
        ("\tbool IsHanja(wchar_t hanja) const noexcept", IS_HANJA),
        (
            "\tbool HanjaToHangul(const ScopedBSTR &bstrHanja, ScopedBSTR &bstrHangul) const noexcept",
            CONVERT,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n\t}\n").unwrap() + 3;
        source.replace_range(first..last, body);
    }
    let first = source.find("class HanjaDic {").unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    let ported_class = source[first..last].to_owned();
    let first = source
        .find("bool GetHangulOfHanja(std::wstring &inout) noexcept")
        .unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    original.push_str(&source[first..last]);
    source.replace_range(first..last, LOOP);
    let first = source.find("class HanjaDic {").unwrap();
    source.insert_str(first, DECLARATIONS);
    source.insert_str(0, "#include <cstddef>\n#include <optional>\n");
    fs::write(output.join("notex_reference_windows_hanja.inc"), original).unwrap();
    fs::write(
        output.join("notex_windows_hanja_adapter.inc"),
        format!("{DECLARATIONS}\n{ported_class}\n{LOOP}"),
    )
    .unwrap();
    let path = output.join("notex_scintilla_hanja.cxx");
    fs::write(&path, source).unwrap();
    path
}
const DECLARATIONS: &str = r#"
using NotexWindowsHanjaCall=bool (*)(void *,int,size_t,ptrdiff_t *)noexcept;
extern "C" bool notex_windows_hanja_control(void *,NotexWindowsHanjaCall,int)noexcept;
extern "C" bool notex_windows_hanja_result(HRESULT,int,int)noexcept;
static_assert(HANJA_UNKNOWN==0&&sizeof(wchar_t)==2);
"#;
const OPEN_ONE: &str = r#"
 bool OpenHanjaDic(LPCOLESTR lpszProgID)noexcept{
  struct Context{HanjaDic &d;LPCOLESTR name;CLSID clsid;IHanjaDic *instance;};Context context{*this,lpszProgID,{},nullptr};
  const auto native=+[](void *opaque,int op,size_t,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);switch(op){
   case 0:*reply=CLSIDFromProgID(c.name,&c.clsid);break;
   case 1:c.instance=nullptr;*reply=CoCreateInstance(c.clsid,nullptr,CLSCTX_INPROC_SERVER,IID_IHanjaDic,reinterpret_cast<LPVOID *>(&c.instance));break;
   case 2:*reply=c.instance!=nullptr;break;case 3:c.d.HJinterface.reset(c.instance);break;case 4:*reply=c.instance->OpenMainDic();break;
  }return true;};return notex_windows_hanja_control(&context,native,0);
 }
"#;
const OPEN: &str = r#"
 bool Open()noexcept{
  const auto native=+[](void *opaque,int op,size_t,ptrdiff_t *reply)noexcept{auto &d=*static_cast<HanjaDic *>(opaque);switch(op){case 5:*reply=d.OpenHanjaDic(OLESTR("imkrhjd.hanjadic"));break;case 6:*reply=d.OpenHanjaDic(OLESTR("mshjdic.hanjadic"));break;}return true;};return notex_windows_hanja_control(this,native,1);
 }
"#;
const IS_HANJA: &str = r#"
 bool IsHanja(wchar_t hanja)const noexcept{HANJA_TYPE type=HANJA_UNKNOWN;const HRESULT result=HJinterface->GetHanjaType(hanja,&type);return notex_windows_hanja_result(result,1,static_cast<int>(type));}
"#;
const CONVERT: &str = r#"
 bool HanjaToHangul(const ScopedBSTR &input,ScopedBSTR &output)const noexcept{BSTR converted=nullptr;const HRESULT result=HJinterface->HanjaToHangul(input.get(),&converted);output.reset(converted);return notex_windows_hanja_result(result,0,0);}
"#;
const LOOP: &str = r#"
bool GetHangulOfHanja(std::wstring &inout)noexcept{
 struct Context{std::wstring &text;HanjaDic dict;std::optional<ScopedBSTR> output;};Context context{inout,{},{}};
 const auto native=+[](void *opaque,int op,size_t a,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);switch(op){
  case 7:*reply=c.dict.Open();break;case 8:*reply=c.text.length();break;case 9:*reply=c.text[a];break;
  case 10:*reply=c.dict.IsHanja(static_cast<wchar_t>(a));break;
  case 11:c.output.emplace();*reply=c.dict.HanjaToHangul(ScopedBSTR(static_cast<wchar_t>(a)),*c.output);break;
  case 12:c.text[a]=*c.output->get();break;case 13:c.output.reset();break;case 14:c.dict.Close();break;
 }return true;};return notex_windows_hanja_control(&context,native,2);
}
"#;
