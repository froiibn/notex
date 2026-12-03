struct Context{ListBoxX&box;DRAWITEMSTRUCT*draw;std::exception_ptr failure;const RGBAImage*image;}context{*this,notexDrawItem,{},nullptr};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexListDrawFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.box;try{switch(op){
case 0:*out=c.draw->itemAction;break;
case 1:*out=static_cast<bool>(e.graphics.pixmapLine);break;
case 2:e.AllocateBitMap();break;
case 3:e.graphics.Release();break;
case 4:
#if defined(USE_D2D)
*out=static_cast<bool>(e.graphics.pBMDCTarget);
#else
*out=0;
#endif
break;
case 5:
#if defined(USE_D2D)
e.graphics.pBMDCTarget->BeginDraw();
#endif
break;
case 6:{const auto r=PRectangleFromRECT(c.draw->rcItem);f->rect={r.left,r.top,r.right,r.bottom};break;}
case 7:*out=e.GetFirstIntegralMultipleDeviceScaleFactor();break;
case 8:*out=e.TextOffset();break;
case 9:*out=c.draw->itemState&ODS_SELECTED;break;
case 10:switch(a){case 0:*out=ColourElement(e.options.back,COLOR_WINDOW).AsInteger();break;case 1:*out=ColourElement(e.options.backSelected,COLOR_HIGHLIGHT).AsInteger();break;case 2:*out=ColourElement(e.options.fore,COLOR_WINDOWTEXT).AsInteger();break;case 3:*out=ColourElement(e.options.foreSelected,COLOR_HIGHLIGHTTEXT).AsInteger();break;}break;
case 11:e.graphics.pixmapLine->FillRectangle(PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom),ColourRGBA(f->back));break;
case 12:{const auto item=e.lti.Get(c.draw->itemID);f->text=item.text;f->image=item.pixId;break;}
case 13:f->value=e.graphics.pixmapLine->Ascent(e.fontWin.get());break;
case 14:e.graphics.pixmapLine->DrawTextClipped(PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom),e.fontWin.get(),f->value,f->text,ColourRGBA(f->fore),ColourRGBA(f->back));break;
case 15:c.image=e.images.Get(static_cast<int>(a));*out=c.image!=nullptr;break;
case 16:*out=e.images.GetWidth();break;
case 17:e.graphics.pixmapLine->DrawRGBAImage(PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom),c.image->GetWidth(),c.image->GetHeight(),c.image->Pixels());break;
case 18:
#if defined(USE_D2D)
*out=static_cast<int>(e.graphics.pBMDCTarget->EndDraw());
#endif
break;
case 19:BitBlt(c.draw->hDC,static_cast<int>(f->rect.left),static_cast<int>(f->rect.top),static_cast<int>(f->rect.right-f->rect.left),static_cast<int>(f->rect.bottom-f->rect.top),e.graphics.bm.DC(),0,0,SRCCOPY);break;
case 20:StretchBlt(c.draw->hDC,static_cast<int>(f->rect.left),static_cast<int>(f->rect.top),static_cast<int>(f->rect.right-f->rect.left),static_cast<int>(f->rect.bottom-f->rect.top),e.graphics.bm.DC(),0,0,f->width,f->height,SRCCOPY);break;
case 30:*out=e.GetFirstIntegralMultipleDeviceScaleFactor();break;
case 31:*out=e.GetClientExtent().x;break;
case 32:*out=e.ItemHeight();break;
case 33:e.graphics.bm.Create({},f->width,-f->height,nullptr);break;
case 34:*out=static_cast<bool>(e.graphics.bm);break;
case 35:e.graphics.pixmapLine=Surface::Allocate(e.technology);break;
case 36:e.graphics.pixmapLine->SetMode(SurfaceMode(e.codePage,false));break;
case 37:*out=static_cast<int>(e.technology);break;
case 38:
#if defined(USE_D2D)
*out=LoadD2D();
#else
*out=0;
#endif
break;
case 39:
#if defined(USE_D2D)
{const FLOAT dpiTarget=dpiDefault*static_cast<float>(a);const auto properties=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,{DXGI_FORMAT_B8G8R8A8_UNORM,D2D1_ALPHA_MODE_PREMULTIPLIED},dpiTarget,dpiTarget);*out=static_cast<int>(CreateDCRenderTarget(&properties,e.graphics.pBMDCTarget));}
#endif
break;
case 40:
#if defined(USE_D2D)
*out=static_cast<bool>(e.graphics.pBMDCTarget);
#endif
break;
case 41:
#if defined(USE_D2D)
{const RECT extent{0,0,f->width,f->height};*out=static_cast<int>(e.graphics.pBMDCTarget->BindDC(e.graphics.bm.DC(),&extent));}
#endif
break;
case 42:
#if defined(USE_D2D)
e.graphics.pixmapLine->Init(e.graphics.pBMDCTarget.Get(),e.GetID());
#endif
break;
case 43:e.graphics.pixmapLine->Init(e.graphics.bm.DC(),e.GetID());break;
case 44:
#if defined(USE_D2D)
*out=1;
#else
*out=0;
#endif
break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
NotexListDrawFrame frame{};
