 struct Context{SurfaceGDI&surface;const Font*font;PRectangle rect;double baseline;std::string_view text;std::exception_ptr failure;SIZE size{};int fit=0;std::optional<TextWide>wide;std::optional<VarBuffer<int,stackBufferLength>>positions;}context{*this,notexFont,notexRect,notexBaseline,notexText,{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexGDITextValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&surface=state.surface;auto&v=*value;
  try{switch(operation){
   case 0:surface.SetFont(state.font);break;case 1:v.a=surface.mode.codePage;break;case 2:state.wide.emplace(state.text,static_cast<int>(v.a));break;case 3:v.a=state.wide->tlen;break;
   case 4:state.positions.emplace(static_cast<size_t>(v.a));break;
   case 5:v.a=::GetTextExtentExPointW(surface.hdc,state.wide->buffer,state.wide->tlen,SurfaceGDI::maxWidthMeasure,&state.fit,state.positions->buffer,&state.size);break;
   case 6:v.a=::GetTextExtentExPointA(surface.hdc,state.text.data(),static_cast<int>(v.a),SurfaceGDI::maxWidthMeasure,&state.fit,state.positions->buffer,&state.size);break;
   case 7:v.a=state.fit;break;case 8:v.a=state.positions->buffer[v.a];break;
   case 9: ::GetTextExtentPoint32W(surface.hdc,state.wide->buffer,state.wide->tlen,&state.size);break;
   case 10: ::GetTextExtentPoint32A(surface.hdc,state.text.data(),static_cast<int>(v.a),&state.size);break;
   case 11:{const RECT rect=RectFromPRectangle(state.rect);::ExtTextOutW(surface.hdc,static_cast<int>(state.rect.left),static_cast<int>(state.baseline),static_cast<UINT>(v.a),&rect,state.wide->buffer,state.wide->tlen,nullptr);break;}
   case 12:{const RECT rect=RectFromPRectangle(state.rect);::ExtTextOutA(surface.hdc,static_cast<int>(state.rect.left),static_cast<int>(state.baseline),static_cast<UINT>(v.a),&rect,state.text.data(),static_cast<UINT>(state.text.length()),nullptr);break;}
   case 13: ::SetTextColor(surface.hdc,static_cast<COLORREF>(v.a));break;case 14: ::SetBkColor(surface.hdc,static_cast<COLORREF>(v.a));break;case 15: ::SetBkMode(surface.hdc,static_cast<int>(v.a));break;
   case 16:surface.DrawTextCommon(state.rect,state.font,state.baseline,state.text,static_cast<UINT>(v.a));break;case 17:surface.DrawTextCommonUTF8(state.rect,state.font,state.baseline,state.text,static_cast<UINT>(v.a));break;
   case 18:{TEXTMETRIC metrics;::GetTextMetrics(surface.hdc,&metrics);v.a=metrics.tmAscent;v.b=metrics.tmDescent;v.c=metrics.tmInternalLeading;v.d=metrics.tmHeight;v.x=metrics.tmAveCharWidth;break;}
   case 19: ::SaveDC(surface.hdc);break;case 20: ::IntersectClipRect(surface.hdc,static_cast<int>(state.rect.left),static_cast<int>(state.rect.top),static_cast<int>(state.rect.right),static_cast<int>(state.rect.bottom));break;
   case 21: ::RestoreDC(surface.hdc,-1);break;case 22:surface.pen={};surface.brush={};break;case 23:v.a=::MulDiv(static_cast<int>(v.a),surface.LogPixelsY(),pointsPerInch);break;
   case 24:state.positions.reset();state.wide.reset();break;case 25:v.a=state.size.cx;break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

