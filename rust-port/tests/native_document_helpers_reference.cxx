#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace NotexDocumentHelpersFixture {
using namespace NotexReferenceScintilla::Internal;
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
enum class EndOfLine{CrLf,Cr,Lf};
struct Buffer {int AllView()const{return 0;}};
struct Base {Buffer cb;ptrdiff_t leading=0,start=0,end=0,length=10;mutable std::vector<int> calls;
 ptrdiff_t SciLineFromPosition(ptrdiff_t)const{calls.push_back(0);return 5;}ptrdiff_t LineStart(ptrdiff_t)const{calls.push_back(1);return start;}ptrdiff_t LineEnd(ptrdiff_t)const{calls.push_back(2);return end;}ptrdiff_t LengthNoExcept()const{calls.push_back(3);return length;}ptrdiff_t LineStartPosition(ptrdiff_t)const{calls.push_back(4);return start;}ptrdiff_t LineEndPosition(ptrdiff_t)const{calls.push_back(5);return end;}
};
ptrdiff_t leading=0;
ptrdiff_t ParagraphLeadingEnd(int,std::pair<ptrdiff_t,ptrdiff_t>){return leading;}
#define DECLARE_HELPERS struct CharacterExtracted{unsigned int character,widthBytes;CharacterExtracted(const unsigned char *,size_t)noexcept;};struct Document:Base{ptrdiff_t VCHomePosition(ptrdiff_t)const;ptrdiff_t ClampPositionIntoDocument(ptrdiff_t)const noexcept;bool IsLineStartPosition(ptrdiff_t)const noexcept;bool IsLineEndPosition(ptrdiff_t)const noexcept;bool IsPositionInLineEnd(ptrdiff_t)const noexcept;};
namespace Original {DECLARE_HELPERS
#include "notex_reference_document_helpers.inc"
}
namespace Port {DECLARE_HELPERS
#include "notex_document_helpers_adapter.inc"
}
extern "C" bool notex_compare_document_helpers_reference(){size_t cases=0;std::array<unsigned char,4> bytes{};uint32_t random=41;
 for(size_t n=0;n<=4;++n)for(size_t test=0;test<(n==2?65536:100000);++test){for(auto &b:bytes){random=random*1664525+1013904223;b=static_cast<unsigned char>(random>>24);}if(n==2){bytes[0]=static_cast<unsigned char>(test>>8);bytes[1]=static_cast<unsigned char>(test);}Original::CharacterExtracted a(bytes.data(),n);Port::CharacterExtracted b(bytes.data(),n);if(a.character!=b.character||a.widthBytes!=b.widthBytes){std::fprintf(stderr,"extracted n=%zu test=%zu bytes=%u,%u,%u,%u a=%u/%u b=%u/%u\n",n,test,bytes[0],bytes[1],bytes[2],bytes[3],a.character,a.widthBytes,b.character,b.widthBytes);return false;}++cases;}
 for(ptrdiff_t position=-10000;position<10000;++position)for(ptrdiff_t size=1;size<65;++size){if(Original::NextTab(position,size)!=Port::NextTab(position,size)||Original::PreviousTab(position,size)!=Port::PreviousTab(position,size))return false;++cases;}
 for(ptrdiff_t position=-3;position<20;++position)for(ptrdiff_t start=-2;start<10;++start)for(ptrdiff_t end=start;end<13;++end)for(ptrdiff_t len:{ptrdiff_t(0),ptrdiff_t(10),ptrdiff_t(50)})for(int mode=0;mode<5;++mode){Original::Document a;Port::Document b;a.start=b.start=start;a.end=b.end=end;a.length=b.length=len;leading=(start+end)/2;ptrdiff_t x=0,y=0;switch(mode){case 0:x=a.VCHomePosition(position);y=b.VCHomePosition(position);break;case 1:x=a.ClampPositionIntoDocument(position);y=b.ClampPositionIntoDocument(position);break;case 2:x=a.IsLineStartPosition(position);y=b.IsLineStartPosition(position);break;case 3:x=a.IsLineEndPosition(position);y=b.IsLineEndPosition(position);break;case 4:x=a.IsPositionInLineEnd(position);y=b.IsPositionInLineEnd(position);break;}if(x!=y||a.calls!=b.calls){std::fprintf(stderr,"guard mismatch mode=%d pos=%lld start=%lld end=%lld len=%lld x=%lld y=%lld\n",mode,(long long)position,(long long)start,(long long)end,(long long)len,(long long)x,(long long)y);return false;}++cases;}
 std::printf("Document constructor/tab/navigation helper differential passed: %zu cases\n",cases);return true;}
}


