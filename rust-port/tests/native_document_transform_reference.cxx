#include <cstddef>
#include <cstdio>
#include <exception>
#include <string>
#include <string_view>
#include "ScintillaTypes.h"
extern "C" void notex_document_transform_line_ends(void*,const unsigned char*,size_t,const unsigned char*,size_t,bool(*)(void*,bool,const unsigned char*,size_t)noexcept)noexcept;
namespace NotexDocumentTransformReference{
namespace Original{
using Scintilla::EndOfLine;
#include "notex_reference_document_transform_eol.inc"
struct Document{static std::string TransformLineEnds(std::string_view,EndOfLine);};
#include "notex_reference_document_transform.inc"
}
namespace Owned{
using Scintilla::EndOfLine;
#include "notex_document_transform_eol.inc"
struct Document{static std::string TransformLineEnds(std::string_view,EndOfLine);};
std::string Document::TransformLineEnds(std::string_view s,EndOfLine eolModeWanted){
#include "notex_document_transform_body.inc"
}
}
bool Compare(){size_t cases=0;for(size_t length=0;length<=8;++length){size_t count=1;for(size_t i=0;i<length;++i)count*=4;for(size_t encoded=0;encoded<count;++encoded){std::string input;size_t bits=encoded;for(size_t i=0;i<length;++i){constexpr char alphabet[]={0,'\r','\n',static_cast<char>(0xe3)};input+=alphabet[bits%4];bits/=4;}for(int mode:{-1,0,1,2,3}){const auto value=static_cast<Scintilla::EndOfLine>(mode);if(Original::EOLForMode(value)!=Owned::EOLForMode(value)||Original::Document::TransformLineEnds(input,value)!=Owned::Document::TransformLineEnds(input,value)){std::fprintf(stderr,"document transform mismatch length=%zu encoded=%zu mode=%d\n",length,encoded,mode);return false;}++cases;}}}std::printf("PASS document EOL mode/transform: %zu exhaustive CR/LF/NUL/high-byte cases\n",cases);return true;}
}
extern "C" bool notex_compare_document_transform_reference(){return NotexDocumentTransformReference::Compare();}
