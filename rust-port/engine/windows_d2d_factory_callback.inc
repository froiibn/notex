 struct Context{ID2D1RenderTarget*target;COLORREF colour;ID2D1PathGeometry*path;const D2D1_STROKE_STYLE_PROPERTIES*stroke;std::wstring_view text;IDWriteTextFormat*format;FLOAT width,height;const FontParameters*descriptor;BrushSolid brush;Geometry geometry;GeometrySink sink;StrokeStyle style;TextLayout layout;std::shared_ptr<Font>font;std::unique_ptr<Surface>surface;std::exception_ptr failure;}context{notexTarget,notexColour,notexPath,notexStroke,notexText,notexFormat,notexWidth,notexHeight,notexDescriptor};
 const auto callback=+[](void*opaque,unsigned operation,NotexD2DGlobalValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&v=*value;
  try{switch(operation){
   case 50:v.a=state.target->CreateSolidColorBrush(ColorFromColourAlpha(ColourRGBA::FromRGB(state.colour)),state.brush.GetAddressOf());break;case 51:state.brush=nullptr;break;case 52:v.a=pD2DFactory->CreatePathGeometry(state.geometry.GetAddressOf());break;case 53:state.geometry=nullptr;break;case 54:v.a=state.path->Open(state.sink.GetAddressOf());break;case 55:state.sink=nullptr;break;
   case 56:v.a=pD2DFactory->CreateStrokeStyle(*state.stroke,nullptr,0,state.style.GetAddressOf());break;case 57:state.style=nullptr;break;case 58:v.a=pIDWriteFactory->CreateTextLayout(state.text.data(),static_cast<UINT32>(state.text.length()),state.format,state.width,state.height,state.layout.GetAddressOf());break;case 59:state.layout=nullptr;break;
   case 60:state.font=FontGDI_Allocate(*state.descriptor);break;case 61:state.font=std::make_shared<FontDirectWrite>(*state.descriptor);break;case 62:state.surface=SurfaceGDI_Allocate();break;case 63:state.surface=std::make_unique<SurfaceD2D>();break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
