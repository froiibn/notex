struct Context{ListBoxX&box;std::exception_ptr failure;}context{const_cast<ListBoxX&>(*this),{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexListGeometryFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.box;try{switch(op){
case 0:{const auto r=e.GetPosition();f->rect={r.left,r.top,r.right,r.bottom};break;}
case 1:{POINT p{};GetCursorPos(&p);f->point={static_cast<double>(p.x),static_cast<double>(p.y)};break;}
case 3:*out=e.lineHeight;break;
case 4:*out=e.images.GetHeight();break;
case 5:*out=e.aveCharWidth;break;
case 6:*out=e.images.GetWidth();break;
case 8:*out=SystemMetricsForDpi(SM_CXVSCROLL,e.dpi);break;
case 9:*out=e.maxCharWidth;break;
case 10:*out=e.maxItemCharacters;break;
case 11:*out=e.lti.Count();break;
case 12:{PRectangle r(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom);e.AdjustWindowRect(&r,e.dpi);f->rect={r.left,r.top,r.right,r.bottom};break;}
case 13:{const auto p=e.MinTrackSize();f->point={static_cast<double>(p.x),static_cast<double>(p.y)};break;}
case 14:{const auto p=e.MaxTrackSize();f->point={static_cast<double>(p.x),static_cast<double>(p.y)};break;}
case 15:{const auto r=e.rcPreSize;f->rect={r.left,r.top,r.right,r.bottom};break;}
case 16:if(b)e.resizeHit=static_cast<WPARAM>(a);else*out=e.resizeHit;break;
case 17:f->point={e.dragOffset.x,e.dragOffset.y};break;
case 18:e.SetPosition(PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom));break;
case 19:SetCapture(e.GetHWND());break;
case 20:e.rcPreSize=PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom);break;
case 21:e.dragOffset=Point(f->point.x,f->point.y);break;
case 22:*out=DefWindowProc(e.GetHWND(),WM_NCHITTEST,static_cast<WPARAM>(a),static_cast<LPARAM>(b));break;
case 23:*out=SystemMetricsForDpi(SM_CYMINTRACK,e.dpi);break;
case 24:f->point={e.location.x,e.location.y};break;
case 25:{const auto p=e.GetClientExtent();f->point={static_cast<double>(p.x),static_cast<double>(p.y)};break;}
case 26:*out=e.Length();break;
case 27:*out=ListBox_GetTopIndex(e.lb);break;
case 28:ListBox_SetTopIndex(e.lb,a);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
NotexListGeometryFrame frame{};
