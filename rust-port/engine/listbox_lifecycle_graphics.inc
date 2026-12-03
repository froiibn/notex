struct Context{LBGraphics&graphics;}context{*this};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,NotexListLifecycleFrame*,ptrdiff_t*)noexcept{auto&g=static_cast<Context*>(opaque)->graphics;switch(op){case 80:g.pixmapLine.reset();break;case 81:
#if defined(USE_D2D)
g.pBMDCTarget=nullptr;
#endif
break;case 82:g.bm.Release();break;default:return false;}return true;};
NotexListLifecycleFrame frame{};notex_listbox_lifecycle(&context,6,0,callback,&frame);
