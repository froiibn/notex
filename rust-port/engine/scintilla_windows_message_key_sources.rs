use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature =
        "sptr_t ScintillaWin::KeyMessage(unsigned int iMessage, uptr_t wParam, sptr_t lParam)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_message_key.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(
        output.join("notex_windows_message_key_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
}
const REPLACEMENT: &str = r#"
using NotexWindowsMessageKeyCall=bool (*)(void *,int,size_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_message_key(void *,NotexWindowsMessageKeyCall,unsigned int,uintptr_t)noexcept;
static_assert(WM_SYSKEYDOWN==0x104&&WM_KEYDOWN==0x100&&WM_KEYUP==0x101&&WM_CHAR==0x102&&WM_UNICHAR==0x109&&UNICODE_NOCHAR==0xffff&&sizeof(wchar_t)==2);
sptr_t ScintillaWin::KeyMessage(unsigned int iMessage,uptr_t wParam,sptr_t lParam){
 struct Context{ScintillaWin &d;unsigned int message;uptr_t wParam;sptr_t lParam;std::wstring text;std::exception_ptr failure;};Context context{*this,iMessage,wParam,lParam,{},{}};
 const auto native=+[](void *opaque,int op,size_t a,ptrdiff_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
   case 0:d.lastKeyDownConsumed=false;break;case 1:*reply=KeyboardIsKeyDown(VK_MENU);break;
   case 2:*reply=KeyboardIsNumericKeypadFunction(c.wParam,c.lParam);break;
   case 3:*reply=d.KeyDownWithModifiers(KeyTranslate(c.wParam),ModifierFlags(KeyboardIsKeyDown(VK_SHIFT),KeyboardIsKeyDown(VK_CONTROL),a!=0),&d.lastKeyDownConsumed);break;
   case 4:*reply=d.lastKeyDownConsumed;break;case 5:*reply=::DefWindowProc(d.MainHWND(),c.message,c.wParam,c.lParam);break;
   case 6:d.HideCursorIfPreferred();break;case 7:*reply=IsVisualCharacter(static_cast<wchar_t>(a));break;
   case 8:d.lastHighSurrogateChar=static_cast<wchar_t>(a);break;
   case 9:{std::wstring initialized({static_cast<wchar_t>(a)});c.text=std::move(initialized);break;}
   case 10:*reply=d.lastHighSurrogateChar;break;case 11:c.text.insert(c.text.begin(),static_cast<wchar_t>(a));break;
   case 12:d.AddWString(c.text,CharacterSource::DirectInput);break;case 13:d.lastHighSurrogateChar=0;break;
   case 14:{wchar_t text[3]={};const size_t length=UTF16FromUTF32Character(static_cast<unsigned int>(c.wParam),text);d.AddWString(std::wstring_view(text,length),CharacterSource::DirectInput);break;}
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const auto result=notex_windows_message_key(&context,native,iMessage,wParam);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
