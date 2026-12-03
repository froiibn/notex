#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <climits>
#include <string_view>
#include <vector>
namespace NotexEditorResultsFixture{
namespace Scintilla{using sptr_t=intptr_t;}
using sptr_t=intptr_t;using uptr_t=uintptr_t;constexpr int CpUtf8=65001;enum class CursorShape{Normal=-1};
struct Window{enum class Cursor:int{};int selected=-17;void SetCursor(Cursor c){selected=static_cast<int>(c);}};
struct Base{Window wMain;CursorShape cursorMode=CursorShape::Normal;struct Doc{int dbcsCodePage=0;}document;Doc *pdoc=nullptr;struct{std::vector<int> ms;}vs;static char *CharPtrFromSPtr(sptr_t p){return reinterpret_cast<char *>(p);}};
#define DECLARE_RESULTS struct Editor:Base{static sptr_t StringResult(sptr_t,const char *)noexcept;static sptr_t BytesResult(sptr_t,const unsigned char *,size_t)noexcept;static sptr_t BytesResult(sptr_t,std::string_view)noexcept;bool ValidMargin(uptr_t)const noexcept;void DisplayCursor(Window::Cursor);bool IsUnicodeMode()const noexcept;int CodePage()const noexcept;};
namespace Original{DECLARE_RESULTS
#include "notex_reference_editor_results.inc"
}
namespace Port{DECLARE_RESULTS
#include "notex_editor_results_adapter.inc"
}
extern "C" bool notex_compare_editor_results_reference(){size_t cases=0;uint32_t random=71;std::array<unsigned char,33> source{};
 for(int sample=0;sample<128;++sample){for(auto &byte:source){random=random*1664525+1013904223;byte=static_cast<unsigned char>(random>>24);}source[sample%32]=0;source.back()=0;
 for(int kind=0;kind<3;++kind)for(size_t length=0;length<=source.size();++length)for(int flags=0;flags<4;++flags){std::array<unsigned char,64>a,b;a.fill(0xa7);b=a;const auto *input=flags&1?source.data():nullptr;const auto ap=flags&2?reinterpret_cast<sptr_t>(a.data()):0,bp=flags&2?reinterpret_cast<sptr_t>(b.data()):0;sptr_t x=0,y=0;switch(kind){case 0:x=Original::Editor::StringResult(ap,reinterpret_cast<const char *>(input));y=Port::Editor::StringResult(bp,reinterpret_cast<const char *>(input));break;case 1:x=Original::Editor::BytesResult(ap,input,length);y=Port::Editor::BytesResult(bp,input,length);break;case 2:{const std::string_view view=input?std::string_view(reinterpret_cast<const char *>(input),length):std::string_view{};x=Original::Editor::BytesResult(ap,view);y=Port::Editor::BytesResult(bp,view);break;}}if(x!=y||a!=b)return false;++cases;}}
 Original::Editor a;Port::Editor b;for(int mode=-10;mode<32;++mode)for(int cursor=-10;cursor<32;++cursor){a.cursorMode=b.cursorMode=static_cast<CursorShape>(mode);a.DisplayCursor(static_cast<Window::Cursor>(cursor));b.DisplayCursor(static_cast<Window::Cursor>(cursor));if(a.wMain.selected!=b.wMain.selected)return false;++cases;}
 for(bool present:{false,true})for(int page:{INT_MIN,-1,0,932,1252,65001,INT_MAX}){a.pdoc=present?&a.document:nullptr;b.pdoc=present?&b.document:nullptr;a.document.dbcsCodePage=b.document.dbcsCodePage=page;if(a.CodePage()!=b.CodePage()||a.IsUnicodeMode()!=b.IsUnicodeMode())return false;++cases;}
 for(size_t count=0;count<100;++count){a.vs.ms.resize(count);b.vs.ms.resize(count);for(uptr_t margin:{uptr_t(0),uptr_t(1),uptr_t(count),uptr_t(count+1),uptr_t(-1),uptr_t(1)<<35}){if(a.ValidMargin(margin)!=b.ValidMargin(margin))return false;++cases;}}
 std::printf("Editor string/byte/scalar result original differential passed: %zu cases\n",cases);return true;}
}
