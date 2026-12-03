 struct Context{SurfaceD2D*surface;const NotexD2DDrawRequest&request;Geometry geometry;std::optional<GeometrySink>sink;StrokeStyle style;std::exception_ptr failure;}context{notexSurface,request};
 const auto callback=+[](void*opaque,unsigned operation,NotexD2DDrawValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto*surface=state.surface;auto&v=*value;
  try{switch(operation){
   case 0:surface->D2DPenColourAlpha(ColourRGBA(static_cast<int>(v.a)));break;
   case 1:{D2D1_STROKE_STYLE_PROPERTIES props{};props.startCap=static_cast<D2D1_CAP_STYLE>(v.a);props.endCap=static_cast<D2D1_CAP_STYLE>(v.a);props.miterLimit=static_cast<float>(v.x);state.style=StrokeStyleCreate(props);v.a=static_cast<bool>(state.style);break;}
   case 2:surface->pRenderTarget->DrawLine(DPointFromPoint(Point(v.rect.left,v.rect.top)),DPointFromPoint(Point(v.rect.right,v.rect.bottom)),surface->pBrush.Get(),static_cast<float>(v.x),state.style.Get());break;
   case 3:PLATFORM_ASSERT(surface->pRenderTarget&&state.request.count>1);break;case 4:v.a=static_cast<bool>(surface->pRenderTarget);break;case 5:state.geometry=SurfaceD2D::GeometricFigure(state.request.points,state.request.count,static_cast<D2D1_FIGURE_BEGIN>(v.a));v.a=static_cast<bool>(state.geometry);break;case 6:PLATFORM_ASSERT(state.geometry);break;
   case 7:surface->pRenderTarget->DrawGeometry(state.geometry.Get(),surface->pBrush.Get(),static_cast<float>(v.x),state.style.Get());break;case 8:PLATFORM_ASSERT(surface->pRenderTarget&&state.request.count>2);break;case 9:surface->pRenderTarget->FillGeometry(state.geometry.Get(),surface->pBrush.Get());break;
   case 10:state.geometry=GeometryCreate();v.a=static_cast<bool>(state.geometry);break;case 11:state.sink.emplace(GeometrySinkCreate(state.geometry.Get()));v.a=static_cast<bool>(*state.sink);break;case 12:(*state.sink)->BeginFigure(DPointFromPoint(Point(v.x,v.y)),static_cast<D2D1_FIGURE_BEGIN>(v.a));break;case 13:(*state.sink)->AddLine(DPointFromPoint(Point(v.x,v.y)));break;case 14:(*state.sink)->EndFigure(static_cast<D2D1_FIGURE_END>(v.a));break;case 15:(*state.sink)->Close();break;case 16:state.sink.reset();break;
   case 17:surface->pRenderTarget->DrawGeometry(state.geometry.Get(),surface->pBrush.Get(),static_cast<float>(v.x));break;
   case 18:surface->pRenderTarget->FillRectangle(RectangleFromPRectangle(v.rect),surface->pBrush.Get());break;case 19:surface->pRenderTarget->DrawRectangle(RectangleFromPRectangle(v.rect),surface->pBrush.Get(),static_cast<float>(v.x));break;
   case 20:{const D2D1_ROUNDED_RECT rounded{RectangleFromPRectangle(v.rect),static_cast<float>(v.y),static_cast<float>(v.y)};surface->pRenderTarget->FillRoundedRectangle(rounded,surface->pBrush.Get());break;}
   case 21:{const D2D1_ROUNDED_RECT rounded{RectangleFromPRectangle(v.rect),static_cast<float>(v.y),static_cast<float>(v.y)};surface->pRenderTarget->DrawRoundedRectangle(rounded,surface->pBrush.Get(),static_cast<float>(v.x));break;}
   case 22:v.a=surface->PixelDivisions();break;case 23:v.rect=PixelAlign(v.rect,static_cast<int>(v.a));break;case 24:surface->FillRectangle(v.rect,Fill(ColourRGBA(static_cast<int>(v.a))));break;
   case 25:{const D2D1_ELLIPSE ellipse{DPointFromPoint(Point(v.rect.left,v.rect.top)),static_cast<float>(v.y),static_cast<float>(v.y)};surface->pRenderTarget->FillEllipse(ellipse,surface->pBrush.Get());break;}
   case 26:{const D2D1_ELLIPSE ellipse{DPointFromPoint(Point(v.rect.left,v.rect.top)),static_cast<float>(v.y),static_cast<float>(v.y)};surface->pRenderTarget->DrawEllipse(ellipse,surface->pBrush.Get(),static_cast<float>(v.x));break;}
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
