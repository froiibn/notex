struct Context{XPM&image;Surface*surface;const PRectangle*rectangle;const char*text;std::vector<const char*>lines;std::exception_ptr failure;}context{const_cast<XPM&>(*this),notexSurface,notexRectangle,notexText,{},{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexImageFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.image;try{switch(op){
case 0:e.width=f->header.width;e.height=f->header.height;e.nColours=f->header.colours;break;
case 1:e.pixels.clear();break;
case 2:e.codeTransparent=static_cast<char>(a);break;
case 3:static_assert(sizeof(ColourRGBA)==sizeof(uint32_t));static_assert(std::is_trivially_copyable_v<ColourRGBA>);std::memcpy(e.colourCodeTable,f->palette,256*sizeof(uint32_t));break;
case 4:e.width=f->header.width;e.height=f->header.height;e.nColours=f->header.colours;break;
case 5:e.pixels.resize(static_cast<size_t>(a));f->pixels=e.pixels.data();break;
case 10:c.lines=LinesFormFromTextForm(c.text);break;
case 11:*out=c.lines.size();break;
case 12:e.Init(c.lines.data());break;
case 13:e.Init(reinterpret_cast<const char*const*>(c.text));break;
case 20:*out=e.pixels.empty();break;
case 21:f->rect={c.rectangle->left,c.rectangle->top,c.rectangle->right,c.rectangle->bottom};break;
case 22:f->header.width=e.width;f->header.height=e.height;break;
case 23:f->pixels=e.pixels.data();f->size=e.pixels.size();f->header.width=e.width;f->header.height=e.height;f->value=static_cast<unsigned int>(e.codeTransparent);break;
case 24:*out=e.codeTransparent;break;
case 25:c.surface->FillRectangle(PRectangle(f->rect.left,f->rect.top,f->rect.right,f->rect.bottom),e.ColourFromCode(static_cast<int>(a)));break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
