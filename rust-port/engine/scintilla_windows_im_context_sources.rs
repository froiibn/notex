use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before IMContext");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows IMContext source");
}
pub fn replace(source: &mut String, output: &Path) {
    let start = source.find("class IMContext {").expect("IMContext class");
    let end = start
        + source[start..]
            .find("\nclass GlobalMemory;")
            .expect("IMContext class end");
    let mut body = source[start..end].to_owned();
    fs::write(output.join("notex_reference_windows_im_context.inc"), &body)
        .expect("IMContext oracle");
    for (signature, replacement) in [
        ("std::vector<BYTE> GetImeAttributes() const", ATTRIBUTES),
        (
            "LONG GetCompositionStringLength(DWORD dwIndex) const noexcept",
            "LONG GetCompositionStringLength(DWORD dwIndex) const noexcept {const LONG bytes=::ImmGetCompositionStringW(hIMC,dwIndex,nullptr,0);return notex_windows_im_character_length(bytes);}",
        ),
        (
            "std::wstring GetCompositionString(DWORD dwIndex) const",
            TEXT,
        ),
        (
            "void SetCompositionWindow(Point pos) const noexcept",
            "void SetCompositionWindow(Point pos) const noexcept {COMPOSITIONFORM form{};notex_windows_im_composition_form(&form,pos.x,pos.y);::ImmSetCompositionWindow(hIMC,&form);}",
        ),
        (
            "void SetCandidateWindowPos(Point pos, PRectangle rcClient, int lineHeight) const noexcept",
            "void SetCandidateWindowPos(Point pos,PRectangle rcClient,int lineHeight) const noexcept {CANDIDATEFORM form{};notex_windows_im_candidate_form(&form,pos.x,pos.y,rcClient.left,rcClient.right,lineHeight);::ImmSetCandidateWindow(hIMC,&form);}",
        ),
        (
            "void SetCompositionFont(const ViewStyle &vs, int style, UINT dpi) const",
            FONT,
        ),
        (
            "void Notify(bool complete) const noexcept",
            "void Notify(bool complete) const noexcept {::ImmNotifyIME(hIMC,NI_COMPOSITIONSTR,notex_windows_im_notify(complete),0);}",
        ),
    ] {
        let first = body.find(signature).expect("IMContext policy method");
        let last = first + body[first..].find("\n\t}").expect("IMContext policy end") + 3;
        body.replace_range(first..last, replacement);
    }
    let adapter = format!("{DECLARATIONS}\n{body}");
    source.replace_range(start..end, &adapter);
    fs::write(output.join("notex_windows_im_context_adapter.inc"), adapter)
        .expect("IMContext adapter");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
static_assert(sizeof(void *)==8&&sizeof(wchar_t)==2&&sizeof(COMPOSITIONFORM)==28&&sizeof(CANDIDATEFORM)==32&&sizeof(LOGFONTW)==92&&offsetof(LOGFONTW,lfWeight)==16&&offsetof(LOGFONTW,lfItalic)==20&&offsetof(LOGFONTW,lfCharSet)==23&&offsetof(LOGFONTW,lfFaceName)==28&&LF_FACESIZE==32&&FontSizeMultiplier==100&&pointsPerInch==72&&CFS_POINT==2&&CFS_EXCLUDE==128&&DEFAULT_CHARSET==1&&CPS_COMPLETE==1&&CPS_CANCEL==4);
using NotexWindowsImContextCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" void notex_windows_im_buffer(void *,NotexWindowsImContextCall,bool) noexcept;
extern "C" LONG notex_windows_im_character_length(LONG) noexcept;
extern "C" void notex_windows_im_composition_form(COMPOSITIONFORM *,double,double) noexcept;
extern "C" void notex_windows_im_candidate_form(CANDIDATEFORM *,double,double,double,double,int) noexcept;
extern "C" DWORD notex_windows_im_notify(bool) noexcept;
extern "C" void notex_windows_im_font(void *,NotexWindowsImContextCall,LOGFONTW *) noexcept;
"#;
const ATTRIBUTES: &str = r#"
std::vector<BYTE> GetImeAttributes() const {
 struct Context{const IMContext &d;std::vector<BYTE> output;std::exception_ptr failure;};Context c{*this,{},{}};
 const auto native=[](void *opaque,int op,ptrdiff_t a,ptrdiff_t,ptrdiff_t *value)noexcept{auto &c=*static_cast<Context *>(opaque);try{if(op==0)*value=::ImmGetCompositionStringW(c.d.hIMC,GCS_COMPATTR,nullptr,0);else if(op==1)c.output=std::vector<BYTE>(static_cast<size_t>(a),0);else ::ImmGetCompositionStringW(c.d.hIMC,GCS_COMPATTR,c.output.data(),static_cast<DWORD>(c.output.size()));return true;}catch(...){c.failure=std::current_exception();return false;}};
 notex_windows_im_buffer(&c,native,false);if(c.failure)std::rethrow_exception(c.failure);return std::move(c.output);
}
"#;
const TEXT: &str = r#"
std::wstring GetCompositionString(DWORD dwIndex) const {
 struct Context{const IMContext &d;DWORD index;LONG bytes;std::wstring output;std::exception_ptr failure;};Context c{*this,dwIndex,0,{},{}};
 const auto native=[](void *opaque,int op,ptrdiff_t a,ptrdiff_t,ptrdiff_t *value)noexcept{auto &c=*static_cast<Context *>(opaque);try{if(op==0){c.bytes=::ImmGetCompositionStringW(c.d.hIMC,c.index,nullptr,0);*value=c.bytes;}else if(op==3)c.output=std::wstring(static_cast<size_t>(a),0);else ::ImmGetCompositionStringW(c.d.hIMC,c.index,c.output.data(),static_cast<DWORD>(c.bytes));return true;}catch(...){c.failure=std::current_exception();return false;}};
 notex_windows_im_buffer(&c,native,true);if(c.failure)std::rethrow_exception(c.failure);return std::move(c.output);
}
"#;
const FONT: &str = r#"
void SetCompositionFont(const ViewStyle &vs,int style,UINT dpi) const {
 LOGFONTW font{};struct Context{const ViewStyle &vs;int style;UINT dpi;LOGFONTW &font;std::exception_ptr failure;};Context c{vs,style,dpi,font,{}};
 const auto native=[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *value)noexcept{auto &c=*static_cast<Context *>(opaque);try{switch(op){case 10:*value=c.vs.styles[c.style].size;break;case 11:*value=c.vs.zoomLevel;break;case 12:*value=::MulDiv(static_cast<int>(a),c.dpi,static_cast<int>(b));break;case 13:*value=static_cast<LONG>(c.vs.styles[c.style].weight);break;case 14:*value=c.vs.styles[c.style].italic;break;case 15:*value=c.vs.styles[c.style].fontName!=nullptr;break;case 16:UTF16FromUTF8(std::string_view(c.vs.styles[c.style].fontName),c.font.lfFaceName,static_cast<size_t>(a));break;}return true;}catch(...){c.failure=std::current_exception();return false;}};
 notex_windows_im_font(&c,native,&font);if(c.failure)std::rethrow_exception(c.failure);::ImmSetCompositionFontW(hIMC,&font);
}
"#;
