#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;}
using Sci_Position=ptrdiff_t;
#define SCI_METHOD
namespace {
using namespace NotexReferenceScintilla::Internal;
constexpr int CpUtf8=65001;using CharBytes=std::array<unsigned char,4>;
struct CharacterExtracted {unsigned int character,widthBytes;CharacterExtracted(unsigned int c,unsigned int w):character(c),widthBytes(w){}CharacterExtracted(const unsigned char *bytes,size_t size){const int status=UTF8Classify(bytes,size);character=(status&UTF8MaskInvalid)?0xfffd:UnicodeFromUTF8(bytes);widthBytes=(status&UTF8MaskInvalid)?1:status&UTF8MaskWidth;}static CharacterExtracted DBCS(unsigned char a,unsigned char b){return {(static_cast<unsigned int>(a)<<8)|b,2};}};
const CharacterExtracted characterEmpty(0xfffd,0);
struct Buffer {std::vector<unsigned char> bytes;mutable std::vector<Sci::Position> reads;unsigned char UCharAt(Sci::Position p)const noexcept{reads.push_back(p);return p>=0&&static_cast<size_t>(p)<bytes.size()?bytes[static_cast<size_t>(p)]:0;}char CharAt(Sci::Position p)const noexcept{return static_cast<char>(UCharAt(p));}};
struct Base {int dbcsCodePage=0;Buffer cb;Sci::Position LengthNoExcept()const noexcept{return cb.bytes.size();}bool IsCrLf(Sci::Position p)const noexcept{return p>=0&&p<LengthNoExcept()-1&&cb.CharAt(p)==13&&cb.CharAt(p+1)==10;}};
#define DECLARE_DOCUMENT struct Document:Base {int LenChar(Sci::Position)const noexcept;CharacterExtracted CharacterAfter(Sci::Position)const noexcept;int GetCharacterAndWidth(Sci_Position,Sci_Position *)const;bool IsDBCSLeadByteNoExcept(char)const noexcept;bool IsDBCSTrailByteNoExcept(char)const noexcept;};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_decode_policy.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_decode_policy_adapter.inc"
}
}
extern "C" bool notex_compare_document_decode_policy_reference(){size_t cases=0;uint32_t random=19;
	for(int page:{0,932,936,949,950,1361,65001,1252,-1}){Original::Document a;Port::Document b;a.dbcsCodePage=b.dbcsCodePage=page;
	 for(size_t size=0;size<=4;++size)for(int test=0;test<(size==2?65536:3000);++test){a.cb.bytes.resize(size);if(size==2){a.cb.bytes[0]=static_cast<unsigned char>(test/256);a.cb.bytes[1]=static_cast<unsigned char>(test%256);}else for(auto &byte:a.cb.bytes){random=random*1664525+1013904223;byte=static_cast<unsigned char>(random>>24);}b.cb.bytes=a.cb.bytes;
	  for(Sci::Position p:{Sci::Position(-1),Sci::Position(0),Sci::Position(1),static_cast<Sci::Position>(size),static_cast<Sci::Position>(size+1)})for(int mode=0;mode<3;++mode){a.cb.reads.clear();b.cb.reads.clear();bool same=true;switch(mode){case 0:same=a.LenChar(p)==b.LenChar(p);break;case 1:{const auto x=a.CharacterAfter(p),y=b.CharacterAfter(p);same=x.character==y.character&&x.widthBytes==y.widthBytes;break;}case 2:{Sci_Position x=-77,y=-77;same=a.GetCharacterAndWidth(p,&x)==b.GetCharacterAndWidth(p,&y)&&x==y;if(same)same=a.GetCharacterAndWidth(p,nullptr)==b.GetCharacterAndWidth(p,nullptr);break;}}if(!same||a.cb.reads!=b.cb.reads){std::fprintf(stderr,"decoder policy mismatch page=%d size=%zu test=%d position=%lld mode=%d\n",page,size,test,(long long)p,mode);return false;}++cases;}
	 }
	}
	std::printf("Document full decoder original differential passed: %zu cases\n",cases);return true;
}
