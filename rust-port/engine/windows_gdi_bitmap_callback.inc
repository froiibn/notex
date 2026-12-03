 struct Context{SurfaceGDI&surface;const std::vector<ColourStop>*stops;std::exception_ptr failure;std::optional<DIBSection>section;}context{*this,notexStops,{},{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexGDIDrawValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&surface=state.surface;auto&v=*value;
  try{switch(operation){
   case 30:state.section.emplace(surface.hdc,SIZE{static_cast<LONG>(v.a),static_cast<LONG>(v.b)});break;case 31:v.a=static_cast<bool>(*state.section);break;case 32:v.a=reinterpret_cast<ptrdiff_t>(state.section->Pixels());break;
   case 33: ::GdiAlphaBlend(surface.hdc,static_cast<int>(v.rect.left),static_cast<int>(v.rect.top),static_cast<int>(v.a),static_cast<int>(v.b),state.section->DC(),0,0,static_cast<int>(v.c),static_cast<int>(v.d),mergeAlpha);break;
   case 34:v.a=GradientValue(*state.stops,v.x).AsInteger();break;case 35:surface.BrushColour(ColourRGBA(static_cast<int>(v.a)));break;
   case 36:{const RECT rect=RectFromPRectangle(v.rect);::FrameRect(surface.hdc,&rect,surface.brush);break;}
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

