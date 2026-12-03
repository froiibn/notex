 struct Context{SurfaceD2D&surface;ID2D1RenderTarget*compatible;WindowID window;SurfaceID sid;SurfaceMode mode;ID2D1RenderTarget const*scale;D2D1_PIXEL_FORMAT format{};std::exception_ptr failure;}context{*this,notexCompatible,notexWindow,notexSID,notexMode,notexScale};
 const auto callback=+[](void*opaque,unsigned operation,NotexD2DStateValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&surface=state.surface;auto&v=*value;
  try{switch(operation){
   case 0:
#ifdef __MINGW32__
    state.format.format=DXGI_FORMAT_UNKNOWN;
#else
    state.format=state.compatible->GetPixelFormat();
#endif
    break;
   case 1:{state.format.alphaMode=static_cast<D2D1_ALPHA_MODE>(v.a);const D2D1_SIZE_F size=D2D1::SizeF(static_cast<float>(v.x),static_cast<float>(v.y));v.a=state.compatible->CreateCompatibleRenderTarget(&size,nullptr,&state.format,D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,surface.pBitmapRenderTarget.GetAddressOf());break;}
   case 2:surface.pRenderTarget=surface.pBitmapRenderTarget;break;case 3:surface.SetDeviceScaleFactor(surface.pRenderTarget.Get());break;case 4:surface.pRenderTarget->BeginDraw();break;case 5:surface.mode=state.mode;break;case 6:surface.logPixelsY=static_cast<int>(v.a);break;
   case 7:surface.pBrush=nullptr;break;case 8:v.a=static_cast<bool>(surface.pRenderTarget);break;case 9:v.a=surface.clipsActive;break;case 10:surface.pRenderTarget->PopAxisAlignedClip();break;case 11:surface.clipsActive--;break;case 12:v.a=static_cast<bool>(surface.pBitmapRenderTarget);break;case 13:surface.pRenderTarget->EndDraw();break;case 14:surface.pRenderTarget=nullptr;break;case 15:surface.pBitmapRenderTarget=nullptr;break;
   case 16:surface.fontQuality=static_cast<FontQuality>(v.a);break;case 17:v.a=DpiForWindow(state.window);break;case 18:surface.Release();break;case 19:surface.SetScale(state.window);break;case 20:surface.pRenderTarget=static_cast<ID2D1RenderTarget*>(state.sid);break;
   case 21:v.a=static_cast<bool>(surface.pBrush);break;case 22:surface.pBrush->SetColor(ColorFromColourAlpha(ColourRGBA(static_cast<int>(v.a))));break;case 23:v.a=surface.pRenderTarget->CreateSolidColorBrush(ColorFromColourAlpha(ColourRGBA(static_cast<int>(v.a))),&surface.pBrush);break;
   case 24:v.a=static_cast<int>(surface.fontQuality);break;case 25:v.a=static_cast<bool>(surface.renderingParams);break;case 26:v.a=static_cast<bool>(surface.renderingParams->customRenderingParams);break;case 27:surface.pRenderTarget->SetTextRenderingParams(surface.renderingParams->customRenderingParams.Get());break;case 28:v.a=static_cast<bool>(surface.renderingParams->defaultRenderingParams);break;case 29:surface.pRenderTarget->SetTextRenderingParams(surface.renderingParams->defaultRenderingParams.Get());break;case 30:surface.pRenderTarget->SetTextAntialiasMode(static_cast<D2D1_TEXT_ANTIALIAS_MODE>(v.a));break;
   case 31:{FLOAT x=0,y=0;state.scale->GetDpi(&x,&y);v.x=x;v.y=y;break;}case 32:surface.deviceScaleFactor=static_cast<int>(v.a);break;case 33:v.a=surface.deviceScaleFactor;break;case 34:v.a=surface.LogPixelsY();break;case 35:v.a=::MulDiv(static_cast<int>(v.a),static_cast<int>(v.b),static_cast<int>(v.c));break;
   case 36:surface.pRenderTarget->PushAxisAlignedClip(RectangleFromPRectangle(v.rect),D2D1_ANTIALIAS_MODE_ALIASED);break;case 37:surface.clipsActive++;break;case 38:PLATFORM_ASSERT(surface.clipsActive>0);break;case 39:surface.pRenderTarget->Flush();break;case 40:surface.clipsActive=static_cast<int>(v.a);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
