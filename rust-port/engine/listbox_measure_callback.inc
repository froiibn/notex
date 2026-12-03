struct Context{ListBoxX&box;std::exception_ptr failure;std::unique_ptr<Surface>surface;}context{*this,{},{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexListMeasureFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.box;try{switch(op){
case 0:{const auto r=e.GetPosition();f->rect={r.left,r.top,r.right,r.bottom};break;}
case 1:*out=e.Length();break;
case 2:*out=e.desiredVisibleRows;break;
case 3:*out=e.ItemHeight();break;
case 4:*out=e.MinClientWidth();break;
case 5:c.surface=Surface::Allocate(e.technology);break;
case 6:c.surface->Init(e.GetID());break;
case 7:c.surface->SetMode(SurfaceMode(e.codePage,false));break;
case 8:*out=e.lti.Count();break;
case 9:f->text=e.lti.Get(static_cast<size_t>(a)).text;break;
case 10:f->value=c.surface->WidthText(e.fontWin.get(),f->text);break;
case 11:f->value=c.surface->WidthText(e.fontWin.get(),"W");break;
case 12:e.maxCharWidth=static_cast<unsigned int>(a);break;
case 13:f->value=c.surface->AverageCharWidth(e.fontWin.get());break;
case 14:*out=e.maxItemCharacters;break;
case 15:*out=e.TextOffset();break;
case 16:*out=SystemMetricsForDpi(SM_CXVSCROLL,e.dpi);break;
case 17:{PRectangle r(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom);e.AdjustWindowRect(&r,e.dpi);f->rect={r.left,r.top,r.right,r.bottom};break;}
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
NotexListMeasureFrame frame{};
