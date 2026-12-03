use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before formats");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows format source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "bool IsValidFormatEtc(const FORMATETC *pFE) noexcept",
            "bool IsValidFormatEtc(const FORMATETC *pFE) noexcept {return notex_windows_format_valid(pFE);}",
        ),
        (
            "bool SupportedFormat(const FORMATETC *pFE) noexcept",
            "bool SupportedFormat(const FORMATETC *pFE) noexcept {return notex_windows_format_supported(pFE);}",
        ),
        (
            "STDMETHODIMP FormatEnumerator::Next(ULONG celt, FORMATETC *rgelt, ULONG *pceltFetched)",
            "STDMETHODIMP FormatEnumerator::Next(ULONG celt,FORMATETC *rgelt,ULONG *pceltFetched) {return notex_windows_format_next(formats.data(),formats.size(),&pos,celt,rgelt,pceltFetched);}",
        ),
        (
            "STDMETHODIMP FormatEnumerator::Skip(ULONG celt)",
            "STDMETHODIMP FormatEnumerator::Skip(ULONG celt) {pos=notex_windows_format_skip(pos,celt);return S_OK;}",
        ),
        (
            "STDMETHODIMP DropSource::QueryContinueDrag(BOOL fEsc, DWORD grfKeyState)",
            "STDMETHODIMP DropSource::QueryContinueDrag(BOOL fEsc,DWORD grfKeyState) {return notex_windows_drag_continue(fEsc,grfKeyState);}",
        ),
        (
            "STDMETHODIMP DataObject::QueryGetData(FORMATETC *pFE)",
            "STDMETHODIMP DataObject::QueryGetData(FORMATETC *pFE) {return notex_windows_format_query(sci->DragIsRectangularOK(pFE->cfFormat),pFE);}",
        ),
        (
            "STDMETHODIMP DataObject::GetCanonicalFormatEtc(FORMATETC *, FORMATETC *pFEOut)",
            "STDMETHODIMP DataObject::GetCanonicalFormatEtc(FORMATETC *,FORMATETC *pFEOut) {notex_windows_format_fill(pFEOut,CF_UNICODETEXT);return S_OK;}",
        ),
    ] {
        let start = source
            .find(signature)
            .expect("Windows format policy method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows format method end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        source.replace_range(start..end, body);
        ported.push_str(body);
        ported.push('\n');
    }
    let signature = "bool DragIsRectangularOK(CLIPFORMAT fmt) const noexcept";
    let start = source
        .find(signature)
        .expect("Windows rectangular format inline");
    let end = start
        + source[start..]
            .find("\n\t}")
            .expect("rectangular format end")
        + 3;
    original.push_str(&source[start..end].replace(
        "bool DragIsRectangularOK(",
        "bool ScintillaWin::DragIsRectangularOK(",
    ));
    original.push('\n');
    let body = "bool DragIsRectangularOK(CLIPFORMAT fmt) const noexcept {return notex_windows_rectangular_format(drag.rectangular,fmt,cfColumnSelect);}";
    source.replace_range(start..end, body);
    ported.push_str(&body.replace(
        "bool DragIsRectangularOK(",
        "bool ScintillaWin::DragIsRectangularOK(",
    ));
    ported.push('\n');
    let start = source
        .find("class ScintillaWin :")
        .expect("Windows format declarations position");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_formats.inc"), original)
        .expect("Windows format reference");
    fs::write(output.join("notex_windows_formats_adapter.inc"), ported)
        .expect("Windows format adapter");
}
const DECLARATIONS: &str = r#"
static_assert(sizeof(FORMATETC)==32&&offsetof(FORMATETC,cfFormat)==0&&offsetof(FORMATETC,ptd)==8&&offsetof(FORMATETC,dwAspect)==16&&offsetof(FORMATETC,lindex)==20&&offsetof(FORMATETC,tymed)==24);
static_assert(CF_UNICODETEXT==13&&DVASPECT_CONTENT==1&&TYMED_HGLOBAL==1&&S_OK==0&&S_FALSE==1&&E_POINTER==static_cast<HRESULT>(0x80004003u)&&DRAGDROP_S_CANCEL==0x40101&&DRAGDROP_S_DROP==0x40100&&MK_LBUTTON==1);
extern "C" bool notex_windows_format_valid(const FORMATETC *) noexcept;
extern "C" bool notex_windows_format_supported(const FORMATETC *) noexcept;
extern "C" HRESULT notex_windows_format_query(bool,const FORMATETC *) noexcept;
extern "C" void notex_windows_format_fill(FORMATETC *,CLIPFORMAT) noexcept;
extern "C" HRESULT notex_windows_format_next(const CLIPFORMAT *,size_t,ULONG *,ULONG,FORMATETC *,ULONG *) noexcept;
extern "C" ULONG notex_windows_format_skip(ULONG,ULONG) noexcept;
extern "C" HRESULT notex_windows_drag_continue(BOOL,DWORD) noexcept;
extern "C" bool notex_windows_rectangular_format(bool,CLIPFORMAT,CLIPFORMAT) noexcept;
"#;
