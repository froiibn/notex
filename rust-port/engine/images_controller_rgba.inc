struct Context{RGBAImage&image;const XPM*source;const unsigned char*pixels;std::exception_ptr failure;}context{*this,notexXpm,notexPixels,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexImageFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.image;try{switch(op){
case 40:*out=e.CountBytes();break;
case 41:e.pixelBytes.assign(c.pixels,c.pixels+a);break;
case 42:e.pixelBytes.resize(static_cast<size_t>(a));break;
case 44:*out=e.height;break;
case 45:*out=e.width;break;
case 46:f->value=static_cast<unsigned int>(c.source->PixelAt(static_cast<int>(a),static_cast<int>(b)).AsInteger());break;
case 47:e.SetPixel(static_cast<int>(a),static_cast<int>(b),ColourRGBA(f->value));break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
