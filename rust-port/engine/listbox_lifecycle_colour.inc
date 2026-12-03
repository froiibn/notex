struct Context{std::optional<ColourRGBA>&colour;}context{colour};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexListLifecycleFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);switch(op){case 100:*out=c.colour.has_value();break;case 101:*out=c.colour->AsInteger();break;case 102:*out=ColourFromSys(static_cast<int>(a)).AsInteger();break;default:return false;}return true;};
NotexListLifecycleFrame frame{};return ColourRGBA(static_cast<unsigned int>(notex_listbox_lifecycle(&context,8,nIndex,callback,&frame)));
