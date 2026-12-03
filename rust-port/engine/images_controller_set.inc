struct Context{RGBAImageSet&set;int identifier;std::unique_ptr<RGBAImage>*image;ImageMap::iterator iterator;std::exception_ptr failure;}context{const_cast<RGBAImageSet&>(*this),notexIdentifier,notexImage,{}, {}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexImageFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.set;try{switch(op){
case 50:e.images.clear();break;
case 52:e.images[c.identifier]=std::move(*c.image);break;
case 53:c.iterator=e.images.find(c.identifier);*out=c.iterator!=e.images.end();break;
case 54:*out=reinterpret_cast<ptrdiff_t>(c.iterator->second.get());break;
case 60:*out=e.height;break;
case 61:*out=e.width;break;
case 62:c.iterator=e.images.begin();break;
case 63:*out=c.iterator!=e.images.end();break;
case 64:*out=c.iterator->second->GetHeight();break;
case 65:*out=c.iterator->second->GetWidth();break;
case 66:++c.iterator;break;
case 67:e.height=static_cast<int>(a);break;
case 68:e.width=static_cast<int>(a);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
