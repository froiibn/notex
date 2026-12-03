
struct Context{Editor&editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::optional<AutoSurface>surface;std::shared_ptr<LineLayout>layout;std::string_view eol;}context{*this,{},std::nullopt,std::nullopt,{}, {}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorLegacyFrame*frame,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);auto&editor=context.editor;
try{switch(op){
case 0:context.undo.emplace(editor.pdoc);break;
case 4:*output=editor.pdoc->SciLineFromPosition(a);break;
case 5:*output=editor.pdoc->LineStart(a);break;
case 30:context.eol=editor.pdoc->EOLString();break;
case 31:frame->second=reinterpret_cast<const unsigned char*>(context.eol.data());frame->secondLength=context.eol.size();break;
case 50:*output=editor.RangeContainsProtected(editor.targetRange.start.Position(),editor.targetRange.end.Position());break;
case 51:*output=static_cast<int>(editor.GetTextRectangle().Width());break;
case 52:*output=editor.targetRange.start.Position();break;
case 53:*output=editor.targetRange.end.Position();break;
case 54:context.surface.emplace(&editor);break;
case 55:context.layout=editor.view.RetrieveLineLayout(a,editor);break;
case 56:*output=static_cast<bool>(*context.surface);break;
case 57:*output=static_cast<bool>(context.layout);break;
case 58:editor.view.LayoutLine(editor,*context.surface,editor.vs,context.layout.get(),static_cast<int>(a));break;
case 59:*output=context.layout->lines;break;
case 60:*output=context.layout->LineStart(static_cast<int>(a));break;
case 61:editor.targetRange.end.Add(a);break;
case 62:context.layout.reset();context.surface.reset();break;
default:return false;}return true;}catch(...){context.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);try{*output=context.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){context.failure=std::current_exception();return false;}};
