use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature =
        "sptr_t ScintillaWin::SciMessage(Message iMessage, uptr_t wParam, sptr_t lParam)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_message_sci.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(
        output.join("notex_windows_message_sci_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
}
const REPLACEMENT: &str = r#"
using NotexWindowsMessageSciCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_message_sci(void *,NotexWindowsMessageSciCall,unsigned int,uintptr_t,ptrdiff_t)noexcept;
static_assert(static_cast<int>(Message::GetDirectFunction)==2184&&static_cast<int>(Message::GetDirectStatusFunction)==2772&&static_cast<int>(Message::GetDirectPointer)==2185&&static_cast<int>(Message::GetBoostRegexErrmsg)==5000&&static_cast<int>(Message::GrabFocus)==2400&&static_cast<int>(Message::SetTechnology)==2630&&static_cast<int>(Message::SetBidirectional)==2709&&static_cast<int>(Message::TargetAsUTF8)==2447&&static_cast<int>(Message::EncodedFromUTF8)==2449&&static_cast<int>(Technology::Default)==0&&static_cast<int>(Technology::DirectWrite)==1&&static_cast<int>(Technology::DirectWriteRetain)==2&&static_cast<int>(Technology::DirectWriteDC)==3&&static_cast<int>(Technology::DirectWrite1)==4&&static_cast<int>(Bidirectional::Disabled)==0&&static_cast<int>(Bidirectional::R2L)==2);
sptr_t ScintillaWin::SciMessage(Message iMessage,uptr_t wParam,sptr_t lParam){
 struct Context{ScintillaWin &d;uptr_t wParam;sptr_t lParam;std::exception_ptr failure;};Context context{*this,wParam,lParam,{}};
 const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
   case 0:*reply=reinterpret_cast<sptr_t>(DirectFunction);break;case 1:*reply=reinterpret_cast<sptr_t>(DirectStatusFunction);break;case 2:*reply=reinterpret_cast<sptr_t>(&d);break;
   case 3:
#ifdef SCI_OWNREGEX
    *reply=1;
#endif
    break;
#ifdef SCI_OWNREGEX
   case 4:*reply=g_exceptionMessage.length();break;
   case 5:{char *pointer=CharPtrFromSPtr(c.lParam);strncpy(pointer,g_exceptionMessage.c_str(),static_cast<size_t>(a));pointer[a]='\0';break;}
#endif
   case 6: ::SetFocus(d.MainHWND());break;case 7:*reply=static_cast<int>(d.technology);break;
   case 8:
#if defined(USE_D2D)
    *reply=LoadD2D();
#endif
    break;
   case 9:
#if defined(USE_D2D)
    d.UpdateRenderingParams(true);
#endif
    break;
   case 10:d.bidirectional=Bidirectional::Disabled;break;case 11:d.DropRenderTarget();break;
   case 12:d.technology=static_cast<Technology>(a);break;case 13:d.view.bufferedDraw=a!=0;break;case 14:d.InvalidateStyleRedraw();break;
   case 15:d.SetAppearance(d.bidirectional,static_cast<Bidirectional>(a));break;
   case 16:*reply=d.TargetAsUTF8(CharPtrFromSPtr(c.lParam));break;case 17:*reply=d.EncodedFromUTF8(ConstCharPtrFromUPtr(c.wParam),CharPtrFromSPtr(c.lParam));break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const auto result=notex_windows_message_sci(&context,native,static_cast<unsigned int>(iMessage),wParam,lParam);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
