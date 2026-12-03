#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <map>
#include <memory>
#include <new>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Debugging.h"
#ifdef NOTEX_REPRESENTATION_STORAGE_ALLOCATION_TEST
static int failRepresentationAllocation=-1;
void *operator new(size_t length){if(failRepresentationAllocation==0){failRepresentationAllocation=-1;throw std::bad_alloc();}if(failRepresentationAllocation>0)--failRepresentationAllocation;if(void *value=std::malloc(length?length:1))return value;throw std::bad_alloc();}
void operator delete(void *value)noexcept{std::free(value);}
void operator delete(void *value,size_t)noexcept{std::free(value);}
#endif
namespace OriginalRepresentationStorage {
using Scintilla::RepresentationAppearance;using Scintilla::Internal::ColourRGBA;
#define private public
#include "notex_representation_storage_classes.inc"
#undef private
#include "notex_reference_representation_key.inc"
#include "notex_reference_representation_storage.inc"
}
namespace PortRepresentationStorage {
using Scintilla::RepresentationAppearance;using Scintilla::Internal::ColourRGBA;
#define private public
#include "notex_representation_storage_classes.inc"
#undef private
extern "C" unsigned int notex_representation_key(const unsigned char *,size_t) noexcept;
unsigned int KeyFromString(std::string_view bytes)noexcept{return notex_representation_key(reinterpret_cast<const unsigned char *>(bytes.data()),bytes.size());}
#include "notex_representation_storage_adapter.inc"
}
static bool SameRepresentation(const OriginalRepresentationStorage::Representation *first,const PortRepresentationStorage::Representation *second){return !!first==!!second&&(!first||(first->stringRep==second->stringRep&&first->appearance==second->appearance&&first->colour==second->colour));}
extern "C" bool notex_compare_representation_storage_reference(){
	using Original=OriginalRepresentationStorage::SpecialRepresentations;using Port=PortRepresentationStorage::SpecialRepresentations;
	static_assert(sizeof(Original)==sizeof(Port));
	std::vector<std::string> keys{"","a","\r\n",std::string("\0a",2),std::string("\0\0a",3),std::string("\0\0\0a",4),std::string("\0",1),std::string("\0\0",2),std::string("\xFF",1),"abcde"};
	for(unsigned int index=0;index<128;++index){std::string key(index%4+1,'a');for(auto &ch:key){ch=static_cast<char>(index);index=(index*3+17)&255;}keys.push_back(key);if(keys.size()>140)break;}
	Original original;Port port;uint32_t random=0x6AB3FF;
	for(int step=0;step<24000;++step){
		random=random*1664525u+1013904223u;const auto &key=keys[(random>>8)%keys.size()];const std::string value((random>>15)%205,static_cast<char>(random));
		switch(random%8){
		case 0:case 1:case 2:original.SetRepresentation(key,value);port.SetRepresentation(key,value);break;
		case 3:original.SetRepresentationAppearance(key,static_cast<Scintilla::RepresentationAppearance>((random>>21)%20));port.SetRepresentationAppearance(key,static_cast<Scintilla::RepresentationAppearance>((random>>21)%20));break;
		case 4:original.SetRepresentationColour(key,Scintilla::Internal::ColourRGBA(random));port.SetRepresentationColour(key,Scintilla::Internal::ColourRGBA(random));break;
		case 5:case 6:original.ClearRepresentation(key);port.ClearRepresentation(key);break;
		case 7:if(step%101==0){original.Clear();port.Clear();}break;
		}
		if(original.ContainsCrLf()!=port.ContainsCrLf())return false;
		for(unsigned int byte=0;byte<256;++byte)if(original.MayContain(static_cast<unsigned char>(byte))!=port.MayContain(static_cast<unsigned char>(byte)))return false;
		for(const auto &probe:keys)if(!SameRepresentation(original.GetRepresentation(probe),port.GetRepresentation(probe))||!SameRepresentation(original.RepresentationFromCharacter(probe),port.RepresentationFromCharacter(probe))){std::fprintf(stderr,"Representation storage mismatch step=%d probe length=%zu\n",step,probe.size());return false;}
	}
#ifdef NOTEX_REPRESENTATION_STORAGE_ALLOCATION_TEST
	for(int failure=0;failure<8;++failure){Original first;Port second;std::string large(200,'x');bool a=false,b=false;failRepresentationAllocation=failure;try{first.SetRepresentation("\r\n",large);}catch(const std::bad_alloc&){a=true;}failRepresentationAllocation=failure;try{second.SetRepresentation("\r\n",large);}catch(const std::bad_alloc&){b=true;}failRepresentationAllocation=-1;if(a!=b||first.ContainsCrLf()!=second.ContainsCrLf()||!SameRepresentation(first.GetRepresentation("\r\n"),second.GetRepresentation("\r\n")))return false;}
#endif
	std::puts("PASS original representation storage 24000 mixed maps, leading-zero aliases, byte counts, CRLF, style/colour and allocation state");return true;
}
