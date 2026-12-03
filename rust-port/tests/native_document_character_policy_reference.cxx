#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;}
namespace {
using namespace NotexReferenceScintilla::Internal;
constexpr int CpUtf8=65001;
enum class CharacterClass:unsigned char {space,newLine,word,punctuation};
enum class EncodingFamily {eightBit,unicode,dbcs};
using CharBytes=std::array<unsigned char,4>;
struct CharacterExtracted {unsigned int character,widthBytes;CharacterExtracted(unsigned int c,unsigned int w):character(c),widthBytes(w){}CharacterExtracted(const unsigned char *bytes,size_t size){const int status=UTF8Classify(bytes,size);character=(status&UTF8MaskInvalid)?0xfffd:UnicodeFromUTF8(bytes);widthBytes=(status&UTF8MaskInvalid)?1:status&UTF8MaskWidth;}};
constexpr bool IsWordEdge(CharacterClass a,CharacterClass b){return a!=b&&(a==CharacterClass::word||a==CharacterClass::punctuation);}
struct Buffer {std::vector<unsigned char> bytes;mutable std::vector<Sci::Position> reads;unsigned char UCharAt(Sci::Position p)const noexcept{reads.push_back(p);return p>=0&&static_cast<size_t>(p)<bytes.size()?bytes[static_cast<size_t>(p)]:0;}char CharAt(Sci::Position p)const noexcept{return static_cast<char>(UCharAt(p));}};
struct Base {int dbcsCodePage=0;Buffer cb;mutable std::vector<std::pair<int,Sci::Position>> reads;Sci::Position LengthNoExcept()const noexcept{return cb.bytes.size();}
	CharacterExtracted CharacterAfter(Sci::Position p)const noexcept{reads.emplace_back(0,p);return {p>=0&&static_cast<size_t>(p)<cb.bytes.size()?cb.bytes[static_cast<size_t>(p)]:0u,1};}
	CharacterExtracted CharacterBefore(Sci::Position p)const noexcept{reads.emplace_back(1,p);return {p>0&&static_cast<size_t>(p)<=cb.bytes.size()?cb.bytes[static_cast<size_t>(p-1)]:0u,1};}
	CharacterClass WordCharacterClass(unsigned int c)const noexcept{return static_cast<CharacterClass>(c%4);}Sci::Position NextPosition(Sci::Position p,int dir)const noexcept{return p+dir>=0&&p+dir<=LengthNoExcept()?p+dir:p;}
};
#define DECLARE_DOCUMENT struct Document:Base {bool IsDBCSLeadByteNoExcept(char)const noexcept;bool IsDBCSTrailByteNoExcept(char)const noexcept;unsigned char DBCSMinTrailByte()const noexcept;int DBCSDrawBytes(std::string_view)const noexcept;EncodingFamily CodePageFamily()const noexcept;bool NextCharacter(Sci::Position &,int)const noexcept;bool IsWordStartAt(Sci::Position)const;bool IsWordEndAt(Sci::Position)const;CharacterExtracted ExtractCharacter(Sci::Position)const noexcept;bool IsDBCSDualByteAt(Sci::Position)const noexcept;bool IsCrLf(Sci::Position)const noexcept;};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_character_policy.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_character_policy_adapter.inc"
}
bool SameReads(const Base &a,const Base &b){return a.reads==b.reads&&a.cb.reads==b.cb.reads;}
}
extern "C" bool notex_compare_document_character_policy_reference(){size_t cases=0;
	for(int page:{0,932,936,949,950,1361,65001,1252,-1}){Original::Document a;Port::Document b;a.dbcsCodePage=b.dbcsCodePage=page;if(a.CodePageFamily()!=b.CodePageFamily()||a.DBCSMinTrailByte()!=b.DBCSMinTrailByte())return false;
	 for(int first=0;first<256;++first){if(a.IsDBCSLeadByteNoExcept(static_cast<char>(first))!=b.IsDBCSLeadByteNoExcept(static_cast<char>(first))||a.IsDBCSTrailByteNoExcept(static_cast<char>(first))!=b.IsDBCSTrailByteNoExcept(static_cast<char>(first)))return false;
	  for(int second=0;second<256;++second){const char pair[]={static_cast<char>(first),static_cast<char>(second)};if(a.DBCSDrawBytes({pair,2})!=b.DBCSDrawBytes({pair,2}))return false;a.cb.bytes={static_cast<unsigned char>(first),static_cast<unsigned char>(second)};b.cb.bytes=a.cb.bytes;a.cb.reads.clear();b.cb.reads.clear();if(a.IsDBCSDualByteAt(0)!=b.IsDBCSDualByteAt(0)||!SameReads(a,b))return false;++cases;}
	 }
	 for(int first=0;first<256;++first)for(Sci::Position p=-2;p<=5;++p){a.cb.bytes={static_cast<unsigned char>(first),2,3,13,10};b.cb.bytes=a.cb.bytes;a.reads.clear();b.reads.clear();a.cb.reads.clear();b.cb.reads.clear();if(a.IsWordStartAt(p)!=b.IsWordStartAt(p)||a.IsWordEndAt(p)!=b.IsWordEndAt(p)||a.IsCrLf(p)!=b.IsCrLf(p)||!SameReads(a,b))return false;Sci::Position x=p,y=p;if(a.NextCharacter(x,1)!=b.NextCharacter(y,1)||x!=y)return false;++cases;}
	}
	Original::Document a;Port::Document b;uint32_t random=7;
	for(size_t size=0;size<=4;++size)for(int test=0;test<70000;++test){a.cb.bytes.resize(size);for(auto &byte:a.cb.bytes){random=random*1664525+1013904223;byte=static_cast<unsigned char>(random>>24);}b.cb.bytes=a.cb.bytes;a.cb.reads.clear();b.cb.reads.clear();const auto x=a.ExtractCharacter(0),y=b.ExtractCharacter(0);if(x.character!=y.character||x.widthBytes!=y.widthBytes||!SameReads(a,b)){std::fprintf(stderr,"character extract mismatch size=%zu test=%d\n",size,test);return false;}++cases;}
	std::printf("Document DBCS/word/extract original differential passed: %zu cases\n",cases);return true;
}
