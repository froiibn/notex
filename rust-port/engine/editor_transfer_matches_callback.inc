struct Context{Editor&editor;std::exception_ptr failure;std::string text;std::vector<Range>ranges;}context{*this,{},{},{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorTransferFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 20:*out=e.SelectionEmpty();break;
case 21:*out=e.multipleSelection;break;
case 22:*out=e.sel.MainCaret();break;
case 23:*out=e.pdoc->ExtendWordSelect(a,static_cast<int>(b),true);break;
case 24:e.TrimAndSetSelection(a,b);break;
case 25:*out=e.pdoc->HasCaseFolder();break;
case 26:e.pdoc->SetCaseFolder(e.CaseFolderForEncoding());break;
case 27:{const auto&r=e.sel.RangeMain();f->range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};break;}
case 8:c.text=e.RangeText(a,b);break;
case 9:f->text=reinterpret_cast<const unsigned char*>(c.text.data());f->length=c.text.size();break;
case 28:f->range.caret.position=e.targetRange.start.Position();f->range.anchor.position=e.targetRange.end.Position();break;
case 29:c.ranges.emplace_back(a,b);break;
case 30:f->range.caret.position=c.ranges[a].start;f->range.anchor.position=c.ranges[a].end;break;
case 31:{Sci::Position length=f->range.anchor.position;*out=e.pdoc->FindText(a,b,c.text.c_str(),e.searchFlags,&length);f->range.anchor.position=length;break;}
case 32:e.sel.AddSelection(SelectionRange(a,b));break;
case 33:e.ContainerNeedsUpdate(Update::Selection);break;
case 34:e.ScrollRange(e.sel.RangeMain());break;
case 35:e.Redraw();break;
case 36:*out=c.ranges.size();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{*out=c.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){c.failure=std::current_exception();return false;}};
