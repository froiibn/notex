struct Context{ListBoxX&box;std::exception_ptr failure;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexListItemsFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.box;try{switch(op){
case 0:e.SetRedraw(a!=0);break;
case 3:f->words=e.lti.SetWords(f->text);break;
case 4:e.lti.AllocItem(f->text,f->image);break;
case 5:*out=e.maxItemCharacters;break;
case 6:e.maxItemCharacters=static_cast<int>(a);break;
case 7:*out=e.lti.Count();break;
case 8: ::SendMessage(e.lb,LB_INITSTORAGE,a,0);break;
case 9:ListBox_AddItemData(e.lb,a);break;
case 10:ListBox_ResetContent(e.lb);break;
case 11:e.lti.Clear();break;
case 12:e.CentreItem(static_cast<int>(a));break;
case 13:ListBox_SetCurSel(e.lb,a);break;
case 14:e.OnSelChange();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
