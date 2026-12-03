 struct Context{SurfaceGDI&surface;const NotexGDIDrawRequest&request;Surface*other;const SurfaceGDI*pattern=nullptr;HBRUSH brush{};std::vector<POINT>outline;std::exception_ptr failure;}context{*this,request,notexOther};
 const auto callback=+[](void*opaque,unsigned operation,NotexGDIDrawValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&surface=state.surface;auto&v=*value;
  try{switch(operation){
   case 0:PLATFORM_ASSERT(state.request.count>1);break;
   case 1:surface.PenColour(ColourRGBA(static_cast<int>(v.a)),v.x);break;case 2:surface.BrushColour(ColourRGBA(static_cast<int>(v.a)));break;
   case 3:state.outline.push_back(POINT{static_cast<LONG>(v.a),static_cast<LONG>(v.b)});break;case 4: ::Polyline(surface.hdc,state.outline.data(),static_cast<int>(state.request.count));break;case 5: ::Polygon(surface.hdc,state.outline.data(),static_cast<int>(state.request.count));break;
   case 6:surface.RectangleFrame(v.rect,Stroke(ColourRGBA(static_cast<int>(v.a)),v.x));break;case 7:surface.FillRectangle(v.rect,Fill(ColourRGBA(static_cast<int>(v.a))));break;
   case 8:{const RECT rect=RectFromPRectangle(v.rect);::FrameRect(surface.hdc,&rect,surface.brush);break;}
   case 9: ::SetBkColor(surface.hdc,static_cast<COLORREF>(v.a));break;case 10:{const RECT rect=RectFromPRectangle(v.rect);::ExtTextOut(surface.hdc,rect.left,rect.top,ETO_OPAQUE,&rect,TEXT(""),0,nullptr);break;}
   case 11:surface.AlphaRectangle(v.rect,0,FillStroke(ColourRGBA(static_cast<int>(v.a))));break;case 12:v.rect=PixelAlign(v.rect,1);break;
   case 13:state.pattern=dynamic_cast<SurfaceGDI*>(state.other);v.a=state.pattern!=nullptr;break;case 14:v.a=state.pattern->bitmap!=nullptr;break;case 15:state.brush=::CreatePatternBrush(state.pattern->bitmap);break;case 16:state.brush=::CreateSolidBrush(static_cast<COLORREF>(v.a));break;
   case 17:{const RECT rect=RectFromPRectangle(v.rect);::FillRect(surface.hdc,&rect,state.brush);break;}case 18: ::DeleteObject(state.brush);break;
   case 19: ::RoundRect(surface.hdc,static_cast<int>(v.rect.left),static_cast<int>(v.rect.top),static_cast<int>(v.rect.right),static_cast<int>(v.rect.bottom),static_cast<int>(v.a),static_cast<int>(v.b));break;
   case 20: ::Ellipse(surface.hdc,static_cast<int>(v.rect.left),static_cast<int>(v.rect.top),static_cast<int>(v.rect.right),static_cast<int>(v.rect.bottom));break;
   case 21: ::BitBlt(surface.hdc,static_cast<int>(v.rect.left),static_cast<int>(v.rect.top),static_cast<int>(v.a),static_cast<int>(v.b),dynamic_cast<SurfaceGDI&>(*state.other).hdc,static_cast<int>(v.x),static_cast<int>(v.y),SRCCOPY);break;
   case 22: ::MoveToEx(surface.hdc,std::lround(std::floor(v.x)),std::lround(std::floor(v.y)),nullptr);break;case 23: ::LineTo(surface.hdc,std::lround(std::floor(v.x)),std::lround(std::floor(v.y)));break;
   case 24:surface.RectangleDraw(state.request.rect,FillStroke(ColourRGBA(static_cast<int>(state.request.fill)),ColourRGBA(static_cast<int>(state.request.stroke)),state.request.width));break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

