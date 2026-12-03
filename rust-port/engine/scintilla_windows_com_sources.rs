use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "STDMETHODIMP ScintillaWin::QueryInterface(REFIID riid, PVOID *ppv)",
            WINDOW_QUERY,
        ),
        (
            "STDMETHODIMP FormatEnumerator::QueryInterface(REFIID riid, PVOID *ppv)",
            ENUM_QUERY,
        ),
        (
            "STDMETHODIMP FormatEnumerator::Clone(IEnumFORMATETC **ppenum)",
            CLONE,
        ),
        (
            "STDMETHODIMP DataObject::EnumFormatEtc(DWORD dwDirection, IEnumFORMATETC **ppEnum)",
            ENUM_FORMAT,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let replacement = format!("{signature}{{\n{body}\n}}");
        source.replace_range(first..last, &replacement);
        ported.push_str(&replacement);
        ported.push('\n');
    }
    let first = source
        .find("STDMETHODIMP FormatEnumerator::QueryInterface(")
        .unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_com.inc"), original).unwrap();
    fs::write(output.join("notex_windows_com_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
extern "C" int notex_windows_com_select(const GUID *,bool)noexcept;
extern "C" bool notex_windows_com_enum_get(DWORD)noexcept;
struct NotexWindowsComFailure{int status;HRESULT result;};
extern "C" NotexWindowsComFailure notex_windows_com_failure(bool)noexcept;
static_assert(sizeof(GUID)==16&&offsetof(GUID,Data4)==8&&DATADIR_GET==1&&static_cast<int>(Status::BadAlloc)==2&&static_cast<int>(Status::Failure)==1);
"#;
const WINDOW_QUERY: &str = r#"
 *ppv=nullptr;
 switch(notex_windows_com_select(&riid,false)){
  case 1:*ppv=&dt;break;case 2:*ppv=&ds;break;case 3:*ppv=&dob;break;
 }
 return *ppv?S_OK:E_NOINTERFACE;
"#;
const ENUM_QUERY: &str = r#"
 *ppv=nullptr;
 if(!notex_windows_com_select(&riid,true))return E_NOINTERFACE;
 *ppv=this;AddRef();return S_OK;
"#;
const CLONE: &str = r#"
 FormatEnumerator *pfe;
 try{pfe=new FormatEnumerator(pos,formats.data(),formats.size());}
 catch(...){return notex_windows_com_failure(true).result;}
 return pfe->QueryInterface(IID_IEnumFORMATETC,reinterpret_cast<void **>(ppenum));
"#;
const ENUM_FORMAT: &str = r#"
 try{
  if(!notex_windows_com_enum_get(dwDirection)){*ppEnum=nullptr;return notex_windows_com_failure(false).result;}
  const CLIPFORMAT formats[]={CF_UNICODETEXT};
  FormatEnumerator *pfe=new FormatEnumerator(0,formats,std::size(formats));
  return pfe->QueryInterface(IID_IEnumFORMATETC,reinterpret_cast<void **>(ppEnum));
 }catch(std::bad_alloc &){const auto failure=notex_windows_com_failure(true);sci->errorStatus=static_cast<Status>(failure.status);return failure.result;}
 catch(...){const auto failure=notex_windows_com_failure(false);sci->errorStatus=static_cast<Status>(failure.status);return failure.result;}
"#;
