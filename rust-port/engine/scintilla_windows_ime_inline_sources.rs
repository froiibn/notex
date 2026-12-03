use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before inline IME");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows inline IME source");
}
pub fn replace(source: &mut String, output: &Path) {
    let signature = "sptr_t ScintillaWin::HandleCompositionInline(uptr_t, sptr_t lParam)";
    let start = source.find(signature).expect("inline IME method");
    let end = start
        + source[start..]
            .find("\n}\n")
            .expect("inline IME method end")
        + 2;
    fs::write(
        output.join("notex_reference_windows_ime_inline.inc"),
        &source[start..end],
    )
    .expect("inline IME oracle");
    let adapter = format!("{DECLARATIONS}\n{ADAPTER}");
    source.replace_range(start..end, &adapter);
    fs::write(output.join("notex_windows_ime_inline_adapter.inc"), adapter)
        .expect("inline IME adapter");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
static_assert(sizeof(wchar_t)==2&&GCS_RESULTSTR==0x800&&GCS_COMPSTR==8&&GCS_CURSORPOS==0x80&&CS_NOMOVECARET==0x4000&&IndicatorTarget==33&&static_cast<int>(CharacterSource::ImeResult)==2&&static_cast<int>(CharacterSource::TentativeInput)==1);
struct NotexWindowsImeInlineReply {Sci::Position value;size_t length;const void *pointer;};
using NotexWindowsImeInlineCall=bool (*)(void *,int,Sci::Position,Sci::Position,NotexWindowsImeInlineReply *) noexcept;
extern "C" Sci::Position notex_windows_inline_composition(void *,NotexWindowsImeInlineCall,Sci::Position) noexcept;
"#;
const ADAPTER: &str = r#"
sptr_t ScintillaWin::HandleCompositionInline(uptr_t,sptr_t lParam) {
 struct Context {ScintillaWin &d;std::optional<IMContext> imc;std::wstring result,composition;std::vector<int> indicators;std::string encoded;int page;std::exception_ptr failure;};Context context{*this,{},{},{},{},{},0,{}};
 const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,NotexWindowsImeInlineReply *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
  try{auto &d=c.d;switch(op){
  case 0:c.imc.emplace(d.MainHWND());reply->value=static_cast<bool>(*c.imc);break;
  case 1:reply->value=d.pdoc->IsReadOnly();break;
  case 2:reply->value=d.SelectionContainsProtected();break;
  case 3:c.imc->Notify(a!=0);break;
  case 4:reply->value=d.pdoc->TentativeActive();break;
  case 5:d.pdoc->TentativeUndo();break;
  case 6:d.view.imeCaretBlockOverride=a!=0;break;
  case 7:d.HideCursorIfPreferred();break;
  case 8:c.result=c.imc->GetCompositionString(GCS_RESULTSTR);break;
  case 9:d.AddWString(c.result,static_cast<CharacterSource>(a));std::wstring().swap(c.result);break;
  case 10:c.composition=c.imc->GetCompositionString(GCS_COMPSTR);reply->length=c.composition.size();reply->pointer=c.composition.data();break;
  case 11:d.ShowCaretAtCurrentPosition();break;
  case 12:d.ClearBeforeTentativeStart();break;
  case 13:d.SetCandidateWindowPos(*c.imc);break;
  case 14:d.pdoc->TentativeStart();break;
  case 15:c.indicators=MapImeIndicators(c.imc->GetImeAttributes());reply->length=c.indicators.size();reply->pointer=c.indicators.data();break;
  case 16:c.page=d.CodePageOfDocument();break;
  case 17:c.encoded=StringEncode(std::wstring_view(c.composition).substr(static_cast<size_t>(a),static_cast<size_t>(b)),c.page);break;
  case 18:d.InsertCharacter(c.encoded,static_cast<CharacterSource>(a));break;
  case 19:d.DrawImeIndicator(c.indicators[static_cast<size_t>(a)],c.encoded.size());break;
  case 20:reply->value=c.imc->GetImeCaretPos();break;
  case 21:reply->value=d.CurrentPosition();break;
  case 22:reply->value=d.pdoc->GetRelativePositionUTF16(a,b);break;
  case 23:d.MoveImeCarets(a);break;
  case 24:reply->value=d.KoreanIME();break;
  case 25:d.EnsureCaretVisible();break;
  case 30:std::vector<int>().swap(c.indicators);std::wstring().swap(c.composition);break;
  case 32:std::string().swap(c.encoded);break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const Sci::Position result=notex_windows_inline_composition(&context,native,lParam);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
