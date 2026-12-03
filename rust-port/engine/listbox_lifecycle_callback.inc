struct Context{ListBoxX&box;const Font*font;Window*parent;int control;Point location;int height;bool unicode;Technology technology;const FontWin*fontWin;HWND hwndParent;HINSTANCE instance;std::exception_ptr failure;}context{const_cast<ListBoxX&>(*this),notexFont,notexParent,notexControl,notexLocation,notexHeight,notexUnicode,notexTechnology,nullptr,nullptr,nullptr,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexListLifecycleFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.box;try{switch(op){
case 10:c.fontWin=dynamic_cast<const FontWin*>(c.font);*out=c.fontWin!=nullptr;break;
case 11:*out=e.fontCopy!=nullptr;break;
case 12:DeleteObject(e.fontCopy);break;
case 13:e.fontCopy={};break;
case 14:e.fontCopy=c.fontWin->HFont();break;
case 15:SetWindowFont(e.lb,e.fontCopy,0);break;
case 16:e.fontWin=c.fontWin->Duplicate();break;
case 17:*out=e.unicodeMode;break;
case 18:*out=CodePageFromCharSet(e.fontWin->GetCharacterSet(),codePageWindowsLatin);break;
case 19:e.codePage=static_cast<int>(a);break;
case 20:e.graphics.Release();break;
case 40:e.parent=c.parent;e.ctrlID=c.control;e.location=c.location;e.lineHeight=c.height;e.unicodeMode=c.unicode;e.technology=c.technology;break;
case 41:c.hwndParent=HwndFromWindow(*e.parent);break;
case 42:c.instance=GetWindowInstance(c.hwndParent);break;
case 43:e.wid=CreateWindowEx(WS_EX_WINDOWEDGE,ListBoxX_ClassName,TEXT(""),WS_POPUP|e.frameStyle,100,100,sizeList.cx,sizeList.cy,c.hwndParent,{},c.instance,&e);break;
case 44:e.dpi=DpiForWindow(c.hwndParent);break;
case 45:*out=static_cast<int>(e.technology);break;
case 46:e.deviceScaleFactor=Internal::GetDeviceScaleFactorWhenGdiScalingActive(c.hwndParent);break;
case 47:f->point={e.location.x,e.location.y};break;
case 48:{POINT p{static_cast<LONG>(f->point.x),static_cast<LONG>(f->point.y)};MapWindowPoints(c.hwndParent,{},&p,1);f->point={static_cast<double>(p.x),static_cast<double>(p.y)};break;}
case 49:e.location=Point(f->point.x,f->point.y);break;
case 60:*out=e.delegate!=nullptr;break;
case 61:{ListBoxEvent event(static_cast<ListBoxEvent::EventType>(a));e.delegate->ListNotify(&event);break;}
case 70:SendMessage(e.lb,WM_SETREDRAW,static_cast<WPARAM>(a),0);break;
case 71:RedrawWindow(e.lb,{},{},RDW_ERASE|RDW_FRAME|RDW_INVALIDATE|RDW_ALLCHILDREN);break;
case 90:{RECT r{};GetWindowRect(HwndFromWindowID(e.wid),&r);f->rect={static_cast<double>(r.left),static_cast<double>(r.top),static_cast<double>(r.right),static_cast<double>(r.bottom)};break;}
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
NotexListLifecycleFrame frame{};
