namespace {
using NotexRepresentationCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_representation_storage(void *,NotexRepresentationCallback,unsigned int,const unsigned char *,size_t,size_t) noexcept;
template<class Map,class Counts,class Maximum,class Flag,class Getter>
ptrdiff_t RunNotexRepresentationStorage(Map &map,Counts &counts,Maximum &maximum,Flag &crlf,Getter &get,std::string_view bytes,unsigned int kind,std::string_view value={},RepresentationAppearance appearance=RepresentationAppearance::Plain,ColourRGBA colour=ColourRGBA()){
	static_assert(std::extent_v<Counts> == 256&&sizeof(counts[0])==2&&Representation::maxLength==200);
	using Iterator=decltype(map.begin());
	struct Context{Map &map;Counts &counts;Maximum &maximum;Flag &crlf;Getter &get;std::string_view bytes,value;RepresentationAppearance appearance;ColourRGBA colour;Iterator found;std::exception_ptr error;}context{map,counts,maximum,crlf,get,bytes,value,appearance,colour,map.end(),{}};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t first,ptrdiff_t second,ptrdiff_t *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &map=context.map;
		try{
			switch(op){
			case 0:*result=KeyFromString(context.bytes);return true;
			case 2:*result=context.counts[first];return true;
			case 4:*result=context.maximum;return true;
			case 7:context.found=map.find(static_cast<unsigned int>(first));*result=context.found!=map.end();return true;
			case 9:*result=static_cast<int>(context.found->second.appearance);return true;
			case 13:*result=map.empty();return true;
			case 14:*result=map.crbegin()->first;return true;
			case 15:*result=reinterpret_cast<ptrdiff_t>(&context.found->second);return true;
			case 18:*result=reinterpret_cast<ptrdiff_t>(context.get());return true;
			}
			if constexpr(!std::is_const_v<Map>){
				switch(op){
				case 1:*result=map.insert_or_assign(static_cast<unsigned int>(first),Representation(context.value)).second;return true;
				case 3:context.counts[first]=static_cast<unsigned short>(second);break;
				case 5:context.maximum=static_cast<unsigned int>(first);break;
				case 6:context.crlf=first!=0;break;
				case 8:context.found->second.appearance=context.appearance;break;
				case 10:context.found->second.appearance=static_cast<RepresentationAppearance>(first);break;
				case 11:context.found->second.colour=context.colour;break;
				case 12:map.erase(context.found);break;
				case 16:map.clear();break;
				case 17:*result=reinterpret_cast<ptrdiff_t>(context.counts);return true;
				default:return false;
				}*result=0;return true;
			}return false;
		}catch(...){context.error=std::current_exception();return false;}
	};
	const auto result=notex_representation_storage(&context,callback,kind,reinterpret_cast<const unsigned char *>(bytes.data()),bytes.size(),value.size());
	if(context.error)std::rethrow_exception(context.error);return result;
}
}
void SpecialRepresentations::SetRepresentation(std::string_view bytes,std::string_view value){auto get=[]()->const Representation *{return nullptr;};RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,0,value);}
void SpecialRepresentations::SetRepresentationAppearance(std::string_view bytes,RepresentationAppearance appearance){auto get=[]()->const Representation *{return nullptr;};RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,1,{},appearance);}
void SpecialRepresentations::SetRepresentationColour(std::string_view bytes,ColourRGBA colour){static_assert(static_cast<int>(RepresentationAppearance::Colour)==0x10);auto get=[]()->const Representation *{return nullptr;};RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,2,{},RepresentationAppearance::Plain,colour);}
void SpecialRepresentations::ClearRepresentation(std::string_view bytes){auto get=[]()->const Representation *{return nullptr;};RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,3);}
const Representation *SpecialRepresentations::GetRepresentation(std::string_view bytes)const{auto get=[]()->const Representation *{return nullptr;};return reinterpret_cast<const Representation *>(RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,4));}
const Representation *SpecialRepresentations::RepresentationFromCharacter(std::string_view bytes)const{auto get=[&](){return GetRepresentation(bytes);};return reinterpret_cast<const Representation *>(RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,bytes,5));}
void SpecialRepresentations::Clear(){auto get=[]()->const Representation *{return nullptr;};RunNotexRepresentationStorage(mapReprs,startByteHasReprs,maxKey,crlf,get,{},6);}
