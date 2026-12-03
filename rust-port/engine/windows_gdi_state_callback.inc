 struct Context{SurfaceGDI&surface;HDC compatible;WindowID window;SurfaceID sid;SurfaceMode mode;const Font*font;const FontGDI*typed=nullptr;std::exception_ptr failure;}context{*this,notexCompatible,notexWindow,notexSID,notexMode,notexFont,nullptr,{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexGDIStateValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&surface=state.surface;auto&v=*value;
  const auto old=[&](ptrdiff_t kind)->HGDIOBJ{switch(kind){case 0:return surface.penOld;case 1:return surface.brushOld;case 2:return surface.fontOld;default:return surface.bitmapOld;}};
  try{switch(operation){
   case 0:v.a=reinterpret_cast<ptrdiff_t>(old(v.a));break;case 1: ::SelectObject(surface.hdc,old(v.a));break;
   case 2:switch(v.a){case 0: ::DeleteObject(surface.pen);break;case 1: ::DeleteObject(surface.brush);break;case 3: ::DeleteObject(surface.bitmap);break;}break;
   case 3:switch(v.a){case 0:surface.penOld={};break;case 1:surface.brushOld={};break;case 2:surface.fontOld={};break;case 3:surface.bitmapOld={};break;}break;
   case 4:switch(v.a){case 0:surface.pen={};break;case 1:surface.brush={};break;case 3:surface.bitmap={};break;}break;
   case 5:v.a=surface.hdcOwned;break;case 6: ::DeleteDC(surface.hdc);break;case 7:surface.hdc={};break;case 8:surface.hdcOwned=false;break;
   case 9:v.a=reinterpret_cast<ptrdiff_t>(surface.pen);break;case 10: ::SelectObject(surface.hdc,surface.penOld);break;case 11: ::DeleteObject(surface.pen);break;case 12:surface.pen={};surface.penOld={};break;
   case 13:v.a=static_cast<DWORD>(std::lround(v.x));break;
   case 14:{const LOGBRUSH brush{BS_SOLID,static_cast<COLORREF>(v.b),0};surface.pen=::ExtCreatePen(PS_GEOMETRIC|PS_ENDCAP_ROUND|PS_JOIN_MITER,static_cast<DWORD>(v.a),&brush,0,nullptr);break;}
   case 15:surface.pen=::CreatePen(PS_INSIDEFRAME,static_cast<int>(v.a),static_cast<COLORREF>(v.b));break;case 16:surface.penOld=SelectPen(surface.hdc,surface.pen);break;
   case 17:v.a=reinterpret_cast<ptrdiff_t>(surface.brush);break;case 18: ::SelectObject(surface.hdc,surface.brushOld);break;case 19: ::DeleteObject(surface.brush);break;case 20:surface.brush={};surface.brushOld={};break;
   case 21:surface.brush=::CreateSolidBrush(static_cast<COLORREF>(v.a));break;case 22:surface.brushOld=SelectBrush(surface.hdc,surface.brush);break;
   case 23:state.typed=dynamic_cast<const FontGDI*>(state.font);v.a=state.typed!=nullptr;break;case 24:PLATFORM_ASSERT(state.typed);throw std::runtime_error("SurfaceGDI::SetFont: wrong Font type.");
   case 25:v.a=reinterpret_cast<ptrdiff_t>(surface.fontOld);break;case 26:SelectFont(surface.hdc,state.typed->hfont);break;case 27:surface.fontOld=SelectFont(surface.hdc,state.typed->hfont);break;
   case 28:surface.Release();break;case 29:surface.hdc=::CreateCompatibleDC(state.compatible);break;case 30:surface.hdcOwned=true;break;
   case 31:surface.bitmap=::CreateCompatibleBitmap(state.compatible,static_cast<int>(v.a),static_cast<int>(v.b));break;case 32:surface.bitmapOld=SelectBitmap(surface.hdc,surface.bitmap);break;case 33: ::SetTextAlign(surface.hdc,TA_BASELINE);break;
   case 34:surface.mode=state.mode;break;case 35:surface.logPixelsY=static_cast<int>(v.a);break;case 36:surface.hdc=::CreateCompatibleDC({});break;case 37:surface.hdc=static_cast<HDC>(state.sid);break;
   case 38:v.a=::GetDeviceCaps(surface.hdc,TECHNOLOGY);break;case 39:v.a=::GetDeviceCaps(surface.hdc,LOGPIXELSY);break;case 40:v.a=DpiForWindow(state.window);break;case 41:v.a=reinterpret_cast<ptrdiff_t>(surface.hdc);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

