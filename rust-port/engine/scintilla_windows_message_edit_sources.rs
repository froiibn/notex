use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature =
        "sptr_t ScintillaWin::EditMessage(unsigned int iMessage, uptr_t wParam, sptr_t lParam)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_message_edit.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(
        output.join("notex_windows_message_edit_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
}
const REPLACEMENT: &str = r#"
using NotexWindowsMessageEditCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_message_edit(void *,NotexWindowsMessageEditCall,unsigned int,uintptr_t,ptrdiff_t)noexcept;
static_assert(EM_LINEFROMCHAR==0xc9&&EM_EXLINEFROMCHAR==0x436&&EM_GETSEL==0xb0&&EM_EXGETSEL==0x434&&EM_SETSEL==0xb1&&EM_EXSETSEL==0x437&&sizeof(CHARRANGE)==8&&offsetof(CHARRANGE,cpMax)==4);
sptr_t ScintillaWin::EditMessage(unsigned int iMessage,uptr_t wParam,sptr_t lParam){
 struct Context{ScintillaWin &d;std::exception_ptr failure;};Context context{*this,{}};
 const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
   case 0:*reply=d.SelectionStart().Position();break;case 1:*reply=d.SelectionEnd().Position();break;case 2:*reply=d.pdoc->Length();break;
   case 3:*reply=d.pdoc->LineFromPosition(a);break;case 4:d.SetSelection(a,b);break;case 5:d.EnsureCaretVisible();break;case 6:d.sel.selType=Selection::SelTypes::stream;break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const auto result=notex_windows_message_edit(&context,native,iMessage,wParam,lParam);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
